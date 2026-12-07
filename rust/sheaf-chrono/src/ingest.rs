//! ingest: tables and extracted triples into attributed fact deltas (sheaf-mapping/v1, sheaf-triple/v1). Lane B owns this
//! module (neo4j/v2/lanes/LANES.md, contract F1–F6).
//!
//! Laws (tests/lane_b_ingest.rs): every emitted fact's `source` (F2) dereferences to the cell or span that produced it;
//! rows are conserved (`rows_in == rows_emitted + rows_rejected`, a row is emitted whole or rejected whole); the output
//! is a deterministic function of the inputs and only names labels/relations the schema closes over (or flags
//! `unmodelled`). This module produces deltas only: the log is changed by the gate's committer, never from here.
use crate::fact::{self, Fact, FOREVER};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sheaf_graph::schema::{encode, Enc, Schema};
use std::collections::{BTreeMap, BTreeSet};

pub const MAPPING_FORMAT: &str = "sheaf-mapping/v1";

// ---------------------------------------------------------------- F4: sheaf-mapping/v1

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub format: String,
    #[serde(default)]
    pub tables: Vec<Table>,
    #[serde(default)]
    pub predicates: BTreeMap<String, Predicate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    /// basename of the data file this table maps
    pub file: String,
    pub label: String,
    /// the id column (entity resolution is the mapping's id column, nothing more)
    pub id: String,
    #[serde(default)]
    pub props: BTreeMap<String, PropMap>,
    #[serde(default)]
    pub rels: Vec<RelMap>,
    /// the label is deliberately outside the schema (no coordinates are checked for it)
    #[serde(default)]
    pub unmodelled: bool,
    /// schema coordinate props of this label that the table deliberately does not carry
    #[serde(default)]
    pub absent: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropMap {
    pub col: String,
    #[serde(rename = "type")]
    pub ty: Ty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ty {
    Num,
    Str,
    Bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelMap {
    #[serde(rename = "type")]
    pub ty: String,
    pub end_label: String,
    pub end_id: String,
}

/// A triple predicate maps to a property or to a relation type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Predicate {
    Prop(String),
    Rel(String),
}

/// Schema coordinate props of a label (the property names the schema encodes).
fn coord_props(s: &Schema, label: &str) -> BTreeSet<String> {
    s.labels
        .get(label)
        .map(|m| m.values().map(|c| c.prop.clone()).collect())
        .unwrap_or_default()
}

fn rel_closed(s: &Schema, ty: &str, from: &str, to: &str) -> bool {
    s.relations
        .get(ty)
        .is_some_and(|r| r.list().iter().any(|x| x.from == from && x.to == to))
}

/// Mapping-time schema check: every violation named; empty = the mapping is closed over the schema.
pub fn check_mapping(m: &Mapping, s: &Schema) -> Vec<String> {
    let mut v = vec![];
    if m.format != MAPPING_FORMAT {
        v.push(format!(
            "format is {:?}, expected {MAPPING_FORMAT:?}",
            m.format
        ));
    }
    let mut files = BTreeSet::new();
    for t in &m.tables {
        if !files.insert(t.file.as_str()) {
            v.push(format!("table file {:?} is mapped twice", t.file));
        }
        if t.id.is_empty() {
            v.push(format!("table {:?}: id column is empty", t.file));
        }
        let modelled = s.labels.contains_key(&t.label);
        if !modelled && !t.unmodelled {
            v.push(format!(
                "table {:?}: label {:?} is not in the schema (flag \"unmodelled\": true to keep it outside)",
                t.file, t.label
            ));
        }
        if modelled && t.unmodelled {
            v.push(format!(
                "table {:?}: label {:?} is in the schema but flagged unmodelled",
                t.file, t.label
            ));
        }
        if modelled {
            for p in coord_props(s, &t.label) {
                if !t.props.contains_key(&p) && !t.absent.contains(&p) {
                    v.push(format!(
                        "table {:?}: coordinate prop {p:?} of {:?} is neither mapped nor listed in \"absent\"",
                        t.file, t.label
                    ));
                }
            }
        }
        for r in &t.rels {
            if !t.unmodelled && !rel_closed(s, &r.ty, &t.label, &r.end_label) {
                v.push(format!(
                    "table {:?}: relation {} ({})->({}) is not in the schema",
                    t.file, r.ty, t.label, r.end_label
                ));
            }
        }
    }
    for (p, pred) in &m.predicates {
        if let Predicate::Rel(ty) = pred {
            if !s.relations.contains_key(ty) {
                v.push(format!(
                    "predicate {p:?}: relation {ty:?} is not in the schema"
                ));
            }
        }
    }
    v
}

// ---------------------------------------------------------------- readers

/// RFC 4180 CSV: quoted fields, `""` escapes, CRLF or LF records, newlines inside quotes. Blank records are skipped.
pub fn read_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let (mut rows, mut row, mut field) = (vec![], vec![], String::new());
    let (mut in_q, mut quoted, mut line) = (false, false, 1usize);
    let mut it = text.chars().peekable();
    let end_row = |row: &mut Vec<String>, rows: &mut Vec<Vec<String>>| {
        let r = std::mem::take(row);
        if !(r.len() == 1 && r[0].is_empty()) {
            rows.push(r);
        }
    };
    while let Some(c) = it.next() {
        if in_q {
            match c {
                '"' if it.peek() == Some(&'"') => {
                    it.next();
                    field.push('"');
                }
                '"' => in_q = false,
                _ => {
                    if c == '\n' {
                        line += 1;
                    }
                    field.push(c);
                }
            }
            continue;
        }
        match c {
            '"' if field.is_empty() && !quoted => (in_q, quoted) = (true, true),
            '"' => return Err(format!("line {line}: a quote inside an unquoted field")),
            ',' => {
                row.push(std::mem::take(&mut field));
                quoted = false;
            }
            '\r' | '\n' => {
                if c == '\r' && it.peek() == Some(&'\n') {
                    it.next();
                }
                row.push(std::mem::take(&mut field));
                quoted = false;
                end_row(&mut row, &mut rows);
                line += 1;
            }
            _ if quoted => return Err(format!("line {line}: text after a closing quote")),
            _ => field.push(c),
        }
    }
    if in_q {
        return Err(format!("line {line}: unterminated quoted field"));
    }
    if !field.is_empty() || !row.is_empty() || quoted {
        row.push(field);
        end_row(&mut row, &mut rows);
    }
    Ok(rows)
}

/// One input row: its 1-based number, its cells, and how to cite a cell (F2).
#[derive(Debug, Clone)]
pub struct Row {
    pub n: usize,
    pub cells: BTreeMap<String, Value>,
    /// a field-count error found while reading (the row is rejected with it)
    pub defect: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Csv,
    Json,
}

/// JSON pointer token escaping (RFC 6901).
fn ptr_tok(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

/// F2 source of one cell.
pub fn cell_source(kind: Kind, path: &str, row: usize, col: &str) -> String {
    match kind {
        Kind::Csv => format!("csv:{path}#row={row};col={col}"),
        Kind::Json => format!("json:{path}#/{}/{}", row - 1, ptr_tok(col)),
    }
}

/// Rows of a CSV (header + records) or a JSON array of objects / JSONL (the pointer indexes the line array).
pub fn read_rows(path: &str, text: &str) -> Result<(Kind, Vec<Row>), String> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".csv") {
        let mut recs = read_csv(text)?.into_iter();
        let header = recs.next().ok_or("CSV has no header row")?;
        let uniq: BTreeSet<&String> = header.iter().collect();
        if uniq.len() != header.len() || header.iter().any(|h| h.is_empty()) {
            return Err("CSV header has an empty or repeated column name".into());
        }
        let rows = recs
            .enumerate()
            .map(|(i, r)| Row {
                n: i + 1,
                defect: (r.len() != header.len())
                    .then(|| format!("has {} fields, the header has {}", r.len(), header.len())),
                cells: header
                    .iter()
                    .cloned()
                    .zip(r.into_iter().map(Value::String))
                    .collect(),
            })
            .collect();
        return Ok((Kind::Csv, rows));
    }
    let vals: Vec<Value> = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(a)) => a,
        Ok(_) => return Err("JSON input must be an array of objects or JSONL".into()),
        Err(_) => text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| serde_json::from_str(l).map_err(|e| format!("line {}: {e}", i + 1)))
            .collect::<Result<_, _>>()?,
    };
    let rows = vals
        .into_iter()
        .enumerate()
        .map(|(i, v)| match v {
            Value::Object(o) => Row {
                n: i + 1,
                cells: o.into_iter().collect(),
                defect: None,
            },
            _ => Row {
                n: i + 1,
                cells: BTreeMap::new(),
                defect: Some("is not a JSON object".into()),
            },
        })
        .collect();
    Ok((Kind::Json, rows))
}

// ---------------------------------------------------------------- shared output

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reject {
    pub row: usize,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extractor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub rows_in: usize,
    pub rows_emitted: usize,
    pub facts_out: usize,
    pub rejected: usize,
    pub labels: Vec<String>,
    pub unmodelled: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extractors: Vec<Extractor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extractor {
    pub name: String,
    pub triples: usize,
    pub min_confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ingest {
    pub facts: Vec<Fact>,
    pub rejects: Vec<Reject>,
    pub report: Report,
}

/// Sort by (subject, attr, source), then content id; dedupe by content id.
fn canon(mut facts: Vec<Fact>) -> Vec<Fact> {
    let mut keyed: Vec<(String, Fact)> = facts.drain(..).map(|f| (f.content_id(), f)).collect();
    keyed.sort_by(|a, b| {
        (&a.1.subject, &a.1.attr, &a.1.source, &a.0).cmp(&(
            &b.1.subject,
            &b.1.attr,
            &b.1.source,
            &b.0,
        ))
    });
    keyed.dedup_by(|a, b| a.0 == b.0);
    keyed.into_iter().map(|(_, f)| f).collect()
}

/// F1 delta line: a `Fact` without `id`/`tx`.
pub fn delta_line(f: &Fact) -> String {
    let mut v = serde_json::to_value(f).unwrap_or(Value::Null);
    if let Value::Object(o) = &mut v {
        o.remove("id");
        o.remove("tx");
    }
    v.to_string()
}

fn located(mut f: Fact, source: String) -> Fact {
    f.source = source;
    f
}

/// Encode-dry-run a value against the schema coordinate that names `prop` on `label`, if any.
fn dry_run(s: &Schema, label: &str, prop: &str, value: &Value) -> Result<(), String> {
    if let Some(c) = s
        .labels
        .get(label)
        .and_then(|m| m.values().find(|c| c.prop == prop))
    {
        if let Enc::Bad(r) = encode(&c.encode, Some(value)) {
            return Err(format!("{prop}: {r}"));
        }
    }
    Ok(())
}

fn coerce(ty: Ty, v: &Value) -> Result<Option<Value>, String> {
    let text = match v {
        Value::Null => return Ok(None),
        Value::String(s) if s.trim().is_empty() => return Ok(None),
        Value::String(s) => s.trim().to_string(),
        other => other.to_string(),
    };
    match ty {
        Ty::Str => Ok(Some(match v {
            Value::String(s) => Value::String(s.clone()),
            _ => Value::String(text),
        })),
        Ty::Num => {
            let x: f64 = text
                .parse()
                .map_err(|_| format!("{text:?} is not a number"))?;
            if !x.is_finite() {
                return Err(format!("{text:?} is not a finite number"));
            }
            if x.fract() == 0.0 && x.abs() < 9.0e15 {
                Ok(Some(Value::from(x as i64)))
            } else {
                Ok(Some(Value::from(x)))
            }
        }
        Ty::Bool => match text.to_ascii_lowercase().as_str() {
            "true" => Ok(Some(Value::Bool(true))),
            "false" => Ok(Some(Value::Bool(false))),
            _ => Err(format!("{text:?} is not a boolean")),
        },
    }
}

fn cell_text(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

// ---------------------------------------------------------------- table

pub fn basename(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

/// Rows → facts. A row emits all its facts or none (then one reject with the reason).
pub fn table(
    data_path: &str,
    data_text: &str,
    m: &Mapping,
    s: &Schema,
    agent: &str,
    vf: i64,
) -> Result<Ingest, String> {
    let t = m
        .tables
        .iter()
        .find(|t| t.file == basename(data_path))
        .ok_or_else(|| format!("no table in the mapping has file {:?}", basename(data_path)))?;
    let (kind, rows) = read_rows(data_path, data_text)?;
    let (mut facts, mut rejects, mut emitted) = (vec![], vec![], 0usize);
    for r in &rows {
        match table_row(kind, data_path, t, s, r, agent, vf) {
            Ok(fs) => {
                emitted += 1;
                facts.extend(fs);
            }
            Err(reason) => rejects.push(Reject {
                row: r.n,
                reason,
                extractor: None,
                confidence: None,
            }),
        }
    }
    let facts = canon(facts);
    let report = Report {
        rows_in: rows.len(),
        rows_emitted: emitted,
        facts_out: facts.len(),
        rejected: rejects.len(),
        labels: if emitted > 0 {
            vec![t.label.clone()]
        } else {
            vec![]
        },
        unmodelled: if t.unmodelled {
            vec![t.label.clone()]
        } else {
            vec![]
        },
        extractors: vec![],
    };
    Ok(Ingest {
        facts,
        rejects,
        report,
    })
}

fn table_row(
    kind: Kind,
    path: &str,
    t: &Table,
    s: &Schema,
    r: &Row,
    agent: &str,
    vf: i64,
) -> Result<Vec<Fact>, String> {
    if let Some(d) = &r.defect {
        return Err(format!("row {}", d));
    }
    let src = |col: &str| cell_source(kind, path, r.n, col);
    let id =
        cell_text(r.cells.get(&t.id)).ok_or_else(|| format!("id column {:?} is empty", t.id))?;
    let mut out = vec![located(
        fact::node(&id, &[t.label.as_str()], vf, agent),
        src(&t.id),
    )];
    for (prop, pm) in &t.props {
        let raw = r.cells.get(&pm.col).unwrap_or(&Value::Null);
        let Some(val) = coerce(pm.ty, raw).map_err(|e| format!("column {:?}: {e}", pm.col))? else {
            continue;
        };
        if !t.unmodelled {
            dry_run(s, &t.label, prop, &val)?;
        }
        out.push(fact::assert(
            &id,
            prop,
            val,
            vf,
            FOREVER,
            agent,
            &src(&pm.col),
        ));
    }
    for rm in &t.rels {
        let Some(end) = cell_text(r.cells.get(&rm.end_id)) else {
            continue;
        };
        let rid = format!("{id}-{}-{end}", rm.ty);
        out.push(located(
            fact::rel(&rid, &rm.ty, &id, &end, vf, agent),
            src(&rm.end_id),
        ));
    }
    if let Some(bad) = out.iter().find_map(|f| f.check().into_iter().next()) {
        return Err(bad);
    }
    Ok(out)
}

// ---------------------------------------------------------------- triples (F3)

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub doc: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Triple {
    pub s: String,
    pub s_label: String,
    pub p: String,
    pub o: Value,
    #[serde(default)]
    pub o_label: Option<String>,
    pub span: Span,
    pub quote: String,
    pub extractor: String,
    pub confidence: f64,
}

/// The chars `[start, end)` of `doc`, if in range.
pub fn char_span(doc: &str, start: usize, end: usize) -> Option<String> {
    if start > end {
        return None;
    }
    let s: String = doc.chars().skip(start).take(end - start).collect();
    (s.chars().count() == end - start).then_some(s)
}

pub fn span_sha(quote: &str) -> String {
    sheaf_graph::sha256_hex(quote.as_bytes())[..12].to_string()
}

pub fn text_source(doc_path: &str, start: usize, end: usize, quote: &str) -> String {
    format!("text:{doc_path}#char={start}-{end};sha={}", span_sha(quote))
}

/// Triples → facts. A triple is rejected unless its quote is exactly the cited span of `doc` and its predicate is mapped.
pub fn triples(
    lines: &str,
    doc_path: &str,
    doc: &str,
    m: &Mapping,
    s: &Schema,
    agent: &str,
    vf: i64,
) -> Ingest {
    let (mut facts, mut rejects, mut rows_in, mut emitted) = (vec![], vec![], 0usize, 0usize);
    let mut labels = BTreeSet::new();
    let mut ex: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for (i, line) in lines.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        rows_in += 1;
        let t = match serde_json::from_str::<Triple>(line) {
            Ok(t) => t,
            Err(e) => {
                rejects.push(Reject {
                    row: i + 1,
                    reason: format!("not a sheaf-triple/v1 line: {e}"),
                    extractor: None,
                    confidence: None,
                });
                continue;
            }
        };
        let e = ex.entry(t.extractor.clone()).or_insert((0, f64::INFINITY));
        e.0 += 1;
        e.1 = e.1.min(t.confidence);
        match triple_facts(&t, doc_path, doc, m, s, agent, vf) {
            Ok(fs) => {
                emitted += 1;
                labels.insert(t.s_label.clone());
                if let Some(l) = &t.o_label {
                    labels.insert(l.clone());
                }
                facts.extend(fs);
            }
            Err(reason) => rejects.push(Reject {
                row: i + 1,
                reason,
                extractor: Some(t.extractor.clone()),
                confidence: Some(t.confidence),
            }),
        }
    }
    let facts = canon(facts);
    let unmodelled = labels
        .iter()
        .filter(|l| !s.labels.contains_key(*l))
        .cloned()
        .collect();
    let report = Report {
        rows_in,
        rows_emitted: emitted,
        facts_out: facts.len(),
        rejected: rejects.len(),
        labels: labels.into_iter().collect(),
        unmodelled,
        extractors: ex
            .into_iter()
            .map(|(name, (n, c))| Extractor {
                name,
                triples: n,
                min_confidence: c,
            })
            .collect(),
    };
    Ingest {
        facts,
        rejects,
        report,
    }
}

fn triple_facts(
    t: &Triple,
    doc_path: &str,
    doc: &str,
    m: &Mapping,
    s: &Schema,
    agent: &str,
    vf: i64,
) -> Result<Vec<Fact>, String> {
    if t.span.doc != doc_path && basename(&t.span.doc) != basename(doc_path) {
        return Err(format!(
            "span cites doc {:?}, not {:?}",
            t.span.doc, doc_path
        ));
    }
    match char_span(doc, t.span.start, t.span.end) {
        Some(q) if q == t.quote => {}
        Some(q) => {
            return Err(format!(
                "span mismatch: doc[{}..{}] is {q:?}, quote is {:?}",
                t.span.start, t.span.end, t.quote
            ))
        }
        None => {
            return Err(format!(
                "span {}..{} is outside the doc",
                t.span.start, t.span.end
            ))
        }
    }
    let pred = m
        .predicates
        .get(&t.p)
        .ok_or_else(|| format!("predicate {:?} is not in mapping.predicates", t.p))?;
    let src = text_source(doc_path, t.span.start, t.span.end, &t.quote);
    let mut out = vec![located(
        fact::node(&t.s, &[t.s_label.as_str()], vf, agent),
        src.clone(),
    )];
    match (pred, &t.o_label) {
        (Predicate::Prop(prop), None) => {
            dry_run(s, &t.s_label, prop, &t.o)?;
            out.push(fact::assert(
                &t.s,
                prop,
                t.o.clone(),
                vf,
                FOREVER,
                agent,
                &src,
            ));
        }
        (Predicate::Rel(ty), Some(ol)) => {
            let end =
                t.o.as_str()
                    .ok_or("a relation triple's o must be a node id string")?;
            if s.labels.contains_key(&t.s_label) && !rel_closed(s, ty, &t.s_label, ol) {
                return Err(format!(
                    "relation {ty} ({})->({ol}) is not in the schema",
                    t.s_label
                ));
            }
            out.push(located(
                fact::node(end, &[ol.as_str()], vf, agent),
                src.clone(),
            ));
            let rid = format!("{}-{ty}-{end}", t.s);
            out.push(located(fact::rel(&rid, ty, &t.s, end, vf, agent), src));
        }
        (Predicate::Prop(_), Some(_)) => {
            return Err(format!(
                "{:?} maps to a property but the triple has o_label",
                t.p
            ))
        }
        (Predicate::Rel(_), None) => {
            return Err(format!(
                "{:?} maps to a relation but the triple has no o_label",
                t.p
            ))
        }
    }
    if let Some(bad) = out.iter().find_map(|f| f.check().into_iter().next()) {
        return Err(bad);
    }
    Ok(out)
}

// ---------------------------------------------------------------- CLI

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = vec![];
    let mut i = 0;
    while i < args.len() {
        if args[i].starts_with("--") {
            i += 2;
        } else {
            out.push(args[i].clone());
            i += 1;
        }
    }
    out
}

fn read(p: &str) -> Result<String, (i32, String)> {
    std::fs::read_to_string(p).map_err(|e| (3, format!("{p}: {e}")))
}

const USAGE_TABLE: &str = "ingest table <data.csv|data.json> <mapping.json> <schema.json> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]";
const USAGE_TRIPLES: &str = "ingest triples <triples.jsonl> <mapping.json> <schema.json> --doc <text> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]";

/// CLI entry: `Ok((exit code, stdout))` or `Err((exit code, stderr))`. `args` are the words after `ingest`.
pub fn cli(args: &[String]) -> Result<(i32, String), (i32, String)> {
    let usage = || (1, format!("usage:\n  {USAGE_TABLE}\n  {USAGE_TRIPLES}"));
    let verb = args.first().ok_or_else(usage)?.as_str();
    let rest = &args[1..];
    let p = positional(rest);
    if p.len() != 3 || !matches!(verb, "table" | "triples") {
        return Err(usage());
    }
    let agent = flag(rest, "--agent")
        .filter(|a| !a.is_empty())
        .ok_or_else(usage)?;
    let vf: i64 = flag(rest, "--vf")
        .ok_or_else(usage)?
        .parse()
        .map_err(|_| (1, "--vf must be an integer".to_string()))?;
    let out = flag(rest, "--out").ok_or_else(usage)?;
    let mapping: Mapping =
        serde_json::from_str(&read(&p[1])?).map_err(|e| (3, format!("{}: {e}", p[1])))?;
    let schema = sheaf_graph::schema::load(&read(&p[2])?).map_err(|e| (3, e.join("\n")))?;
    let bad = check_mapping(&mapping, &schema);
    if !bad.is_empty() {
        return Err((3, format!("mapping refused:\n  - {}", bad.join("\n  - "))));
    }
    let ing = if verb == "table" {
        table(&p[0], &read(&p[0])?, &mapping, &schema, &agent, vf).map_err(|e| (3, e))?
    } else {
        let doc_path = flag(rest, "--doc").ok_or_else(usage)?;
        triples(
            &read(&p[0])?,
            &doc_path,
            &read(&doc_path)?,
            &mapping,
            &schema,
            &agent,
            vf,
        )
    };
    let body: String = ing.facts.iter().map(|f| delta_line(f) + "\n").collect();
    std::fs::write(&out, body).map_err(|e| (3, format!("{out}: {e}")))?;
    if let Some(rp) = flag(rest, "--rejects") {
        let rb: String = ing
            .rejects
            .iter()
            .map(|r| serde_json::to_string(r).unwrap_or_default() + "\n")
            .collect();
        std::fs::write(&rp, rb).map_err(|e| (3, format!("{rp}: {e}")))?;
    }
    let report = serde_json::to_string_pretty(&ing.report).map_err(|e| (3, e.to_string()))?;
    Ok((0, report + "\n"))
}
