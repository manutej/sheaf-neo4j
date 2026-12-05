//! 1.11 emit : reports → Cypher 25 text. E1 no injection (keys backtick-quoted with backticks doubled; strings
//! JSON-escaped double-quoted literals; numbers in shortest round-trip form; user text never spliced into clauses) ·
//! E2 idempotent (MATCH … SET / MERGE only) · E3 never deletes or detaches.
//! Element ids are `coalesce(x.sg_id, elementId(x))`, exactly as `neo4j/cypher/export.cypher` produces them: a stable
//! `sg_id` property when the graph has one, the database's elementId otherwise.
use crate::coherence::AuditReport;
use crate::operad::{split, Skill, IN, OUT};
use crate::schema::{Encode, Schema};
use serde_json::Value;
use std::fmt::Write;

/// A Cypher string literal (JSON escapes are a subset of Cypher's: \" \\ \b \f \n \r \t \uXXXX).
pub fn lit_str(s: &str) -> String { serde_json::to_string(s).unwrap() }
/// A backtick-quoted identifier. Callers pass only names that satisfy `schema::safe_name` (no backslash — Cypher
/// interprets \uXXXX inside backticks — no control characters, non-empty); `checked_ident` enforces it.
pub fn ident(s: &str) -> String { debug_assert!(crate::schema::safe_name(s), "unchecked identifier {s:?}"); format!("`{}`", s.replace('`', "``")) }
pub fn checked_ident(s: &str) -> Result<String, String> {
    if crate::schema::safe_name(s) { Ok(ident(s)) } else { Err(format!("name {s:?} cannot be emitted safely (empty, a backslash, or a control character)")) }
}
/// Text that may appear in a `//` comment: anything outside printable ASCII is replaced, so no newline (or Unicode
/// line separator) can end the comment and start a statement (E1, P1-4).
pub fn comment_safe(s: &str) -> String { s.chars().map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect() }
pub fn lit_num(x: f64) -> String { if x.is_finite() { let s = format!("{x:?}"); s } else { "null".into() } }
/// Any JSON value as a Cypher literal (maps with quoted keys, lists, strings, numbers, booleans, null).
pub fn lit(v: &Value) -> String {
    match v {
        Value::Null => "null".into(), Value::Bool(b) => b.to_string(),
        // integers stay integers (Neo4j INTEGER), floats keep a decimal point or exponent (FLOAT)
        Value::Number(n) => if n.is_i64() { n.to_string() } else { n.as_f64().map(lit_num).unwrap_or_else(|| "null".into()) }, // u64 > i64::MAX is not a Cypher INTEGER: emitted as FLOAT
        Value::String(s) => lit_str(s),
        Value::Array(a) => format!("[{}]", a.iter().map(lit).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", ident(k), lit(v))).collect::<Vec<_>>().join(", ")),
    }
}

/// Write-back of one audit: per-relationship discord, per-node blame and fills (as a JSON string property, so no
/// dynamic property keys are needed), obstruction nodes linked to both endpoints, and one run node.
pub fn writeback(a: &AuditReport, run_id: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "// sheaf-graph writeback . run {} . graph sha256 {} . schema sha256 {}\n// Idempotent (MATCH/MERGE/SET only). Never deletes. Generated - do not hand-edit.\n", comment_safe(run_id), a.graph_sha256, a.schema_sha256);
    let s = &a.summary;
    let run = serde_json::json!({"run": run_id, "verdict": s.verdict, "h0": s.h0, "h1": s.h1, "energy": s.energy, "flags": s.flags,
        "flags_observed": s.flags_observed, "fills": s.fills, "tau": s.tau, "graph_sha256": a.graph_sha256, "schema_sha256": a.schema_sha256,
        "component_conflicts": s.component_conflicts, "illtyped": s.illtyped,
        "component_conflicts_detail": serde_json::to_string(&a.component_conflicts).unwrap(), "illtyped_detail": serde_json::to_string(&a.illtyped).unwrap()});
    let _ = writeln!(out, "MERGE (run:SheafRun {{run: {}}}) SET run += {};\n", lit_str(run_id), lit(&run));
    // a re-run under the same id first marks this run's earlier obstructions superseded (SET only; P2-10)
    let _ = writeln!(out, "MATCH (:SheafRun {{run: {}}})-[:FOUND]->(old:SheafObstruction) SET old.superseded = true;\n", lit_str(run_id));
    if !a.discord_by_rel.is_empty() {
        let rows: Vec<Value> = a.discord_by_rel.iter().map(|(rel, d)| {
            let f = a.flags.iter().find(|f| &f.rel == rel);
            serde_json::json!({"id": rel, "discord": d, "flagged": f.is_some(), "kind": f.map(|f| f.kind).unwrap_or("none")}) }).collect();
        let _ = writeln!(out, "UNWIND {} AS row\nMATCH ()-[r]->() WHERE coalesce(r.sg_id, elementId(r)) = row.id\nSET r.sheaf_discord = row.discord, r.sheaf_flagged = row.flagged, r.sheaf_kind = row.kind, r.sheaf_run = {};\n", lit(&Value::Array(rows)), lit_str(run_id));
    }
    if !a.blame.is_empty() {
        let rows: Vec<Value> = a.blame.iter().map(|b| serde_json::json!({"id": b.node, "blame": b.incident_discord})).collect();
        let _ = writeln!(out, "UNWIND {} AS row\nMATCH (n) WHERE coalesce(n.sg_id, elementId(n)) = row.id\nSET n.sheaf_blame = row.blame, n.sheaf_run = {};\n", lit(&Value::Array(rows)), lit_str(run_id));
    }
    if !a.fills.is_empty() {
        let mut by_node: std::collections::BTreeMap<&str, serde_json::Map<String, Value>> = Default::default();
        for f in &a.fills { by_node.entry(&f.node).or_default().insert(f.prop.clone(), serde_json::json!({"value": f.value, "grounded": f.grounded})); }
        let rows: Vec<Value> = by_node.into_iter().map(|(n, m)| serde_json::json!({"id": n, "fill": Value::Object(m).to_string()})).collect();
        let _ = writeln!(out, "// fills are encoded values (schema encoders), stored as JSON text; original properties are untouched\nUNWIND {} AS row\nMATCH (n) WHERE coalesce(n.sg_id, elementId(n)) = row.id\nSET n.sheaf_fill = row.fill, n.sheaf_run = {};\n", lit(&Value::Array(rows)), lit_str(run_id));
    }
    if !a.flags.is_empty() {
        let rows: Vec<Value> = a.flags.iter().map(|f| serde_json::json!({"rel": f.rel, "type": f.ty, "u": f.start, "v": f.end, "discord": f.discord, "kind": f.kind,
            "detail": serde_json::to_string(&f.rows).unwrap()})).collect();
        let _ = writeln!(out, "UNWIND {} AS row\nMERGE (o:SheafObstruction {{run: {}, rel: row.rel}})\nSET o.type = row.type, o.discord = row.discord, o.kind = row.kind, o.detail = row.detail, o.superseded = false\nWITH o, row\nMATCH (a) WHERE coalesce(a.sg_id, elementId(a)) = row.u\nMATCH (b) WHERE coalesce(b.sg_id, elementId(b)) = row.v\nMATCH (run:SheafRun {{run: {}}})\nMERGE (o)-[:WITNESS {{side: \"start\"}}]->(a)\nMERGE (o)-[:WITNESS {{side: \"end\"}}]->(b)\nMERGE (run)-[:FOUND]->(o);\n",
            lit(&Value::Array(rows)), lit_str(run_id), lit_str(run_id));
    }
    out
}

/// Property-type constraints implied by the schema's encoders (Enterprise / Aura feature; IF NOT EXISTS keeps it idempotent).
pub fn constraints(s: &Schema) -> String { // names were checked by schema::check (T4 safe names)
    let mut out = String::from("// sheaf-graph: property-type constraints implied by sheaf-schema encoders.\n// Property type constraints need Enterprise Edition or Aura. Generated — do not hand-edit.\n");
    for (label, coords) in &s.labels { for (name, c) in coords {
        // the encoders accept any JSON number, and the loader keeps integers INTEGER: so numeric coordinates allow both (P1-6)
        let ty = match &c.encode { Encode::Number | Encode::Affine(_) => "INTEGER | FLOAT", Encode::Bool => "BOOLEAN", Encode::Ordinal(_) => "STRING" };
        // label and coordinate joined with "__" and every other character kept: names stay distinct (P3-8)
        let cname = format!("sheaf__{label}__{name}");
        let _ = writeln!(out, "CREATE CONSTRAINT {} IF NOT EXISTS FOR (n:{}) REQUIRE n.{} IS :: {};", ident(&cname), ident(label), ident(&c.prop), ty);
    } }
    out
}

/// Persist a skill as a graph (procedural graph): (:SheafSkill)-[:HAS_STEP]->(:SheafStep), wires as [:WIRE] between
/// steps, with the outer interface as two pseudo-steps "$in" / "$out".
pub fn skill(sk: &Skill) -> Result<String, String> {
    let v = sk.check(); if !v.is_empty() { return Err(format!("skill {} is not well-typed: {}", sk.name, v.join("; "))); }
    let mut out = String::new();
    let _ = writeln!(out, "// sheaf-graph skill {} - idempotent MERGE. Generated - do not hand-edit.", comment_safe(&sk.name));
    let _ = writeln!(out, "MERGE (s:SheafSkill {{name: {}}}) SET s.inputs = {}, s.outputs = {};", lit_str(&sk.name),
        lit_str(&serde_json::to_string(&sk.inputs).unwrap()), lit_str(&serde_json::to_string(&sk.outputs).unwrap()));
    let mut steps: Vec<Value> = vec![serde_json::json!({"id": IN, "kind": "interface", "ports": "[]"}), serde_json::json!({"id": OUT, "kind": "interface", "ports": "[]"})];
    for st in &sk.steps { steps.push(serde_json::json!({"id": st.id, "kind": format!("{:?}", st.kind).to_lowercase(),
        "ports": serde_json::to_string(&serde_json::json!({"inputs": st.inputs, "outputs": st.outputs})).unwrap()})); }
    let _ = writeln!(out, "UNWIND {} AS row\nMATCH (s:SheafSkill {{name: {}}})\nMERGE (s)-[:HAS_STEP]->(t:SheafStep {{skill: {}, id: row.id}})\nSET t.kind = row.kind, t.ports = row.ports;",
        lit(&Value::Array(steps)), lit_str(&sk.name), lit_str(&sk.name));
    let wires: Vec<Value> = sk.wires.iter().filter_map(|w| { let (a, p) = split(&w.from)?; let (b, q) = split(&w.to)?;
        Some(serde_json::json!({"a": a, "p": p, "b": b, "q": q, "ty": sk.source_ty(&w.from).unwrap_or("?")})) }).collect();
    let _ = writeln!(out, "UNWIND {} AS row\nMATCH (x:SheafStep {{skill: {}, id: row.a}}), (y:SheafStep {{skill: {}, id: row.b}})\nMERGE (x)-[w:WIRE {{from_port: row.p, to_port: row.q}}]->(y)\nSET w.type = row.ty;",
        lit(&Value::Array(wires)), lit_str(&sk.name), lit_str(&sk.name));
    Ok(out)
}

/// Load a JSONL graph into an empty database (demo / test). Every element keeps its id in `sg_id`. CREATE only.
pub fn load(g: &crate::graph::Graph) -> Result<String, String> {
    // Neo4j properties are scalars or lists of scalars: a map (whose keys would need quoting too) is refused, and so is
    // a user property named sg_id, which the loader owns (REVIEW N2, P3-7)
    let storable = |owner: &str, k: &str, v: &Value| -> Result<(), String> {
        checked_ident(k)?;
        if k == "sg_id" { return Err(format!("{owner}: property sg_id is reserved by the loader")); }
        let scalar = |x: &Value| !(x.is_object() || x.is_array());
        match v { Value::Object(_) => Err(format!("{owner}.{k}: a map is not a storable property")),
                  Value::Array(a) if !a.iter().all(|x| scalar(x) && !x.is_null()) => Err(format!("{owner}.{k}: a list must hold non-null scalars")),
                  _ => Ok(()) } };
    for n in &g.nodes { for l in &n.labels { checked_ident(l)?; } for (k, v) in &n.props { storable(&n.id, k, v)?; } }
    for r in &g.rels { checked_ident(&r.ty)?; for (k, v) in &r.props { storable(&r.id, k, v)?; } }
    let mut out = String::from("// sheaf-graph fixture loader: run on an EMPTY database. CREATE only. Generated — do not hand-edit.\n");
    let mut labels: std::collections::BTreeSet<&str> = Default::default();
    for n in &g.nodes { for l in &n.labels { labels.insert(l); } }
    for l in &labels { let _ = writeln!(out, "CREATE INDEX {} IF NOT EXISTS FOR (n:{}) ON (n.sg_id);", ident(&format!("sg_id_{l}").chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect::<String>()), ident(l)); }
    for n in &g.nodes {
        let mut p: serde_json::Map<String, Value> = n.props.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        p.insert("sg_id".into(), Value::String(n.id.clone()));
        let ls: String = n.labels.iter().map(|l| format!(":{}", ident(l))).collect();
        let _ = writeln!(out, "CREATE ({ls} {});", lit(&Value::Object(p)));
    }
    for r in &g.rels {
        let mut p: serde_json::Map<String, Value> = r.props.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        p.insert("sg_id".into(), Value::String(r.id.clone()));
        let la = g.node(&r.start).and_then(|n| n.labels.first()).map(|l| format!(":{}", ident(l))).unwrap_or_default();
        let lb = g.node(&r.end).and_then(|n| n.labels.first()).map(|l| format!(":{}", ident(l))).unwrap_or_default();
        let _ = writeln!(out, "MATCH (a{la} {{sg_id: {}}}), (b{lb} {{sg_id: {}}}) CREATE (a)-[:{} {}]->(b);", lit_str(&r.start), lit_str(&r.end), ident(&r.ty), lit(&Value::Object(p)));
    }
    Ok(out)
}
