//! Lane B laws (neo4j/v2/lanes/LANES.md §2 Lane B): ingestion produces attributed deltas only, every source
//! dereferences, rows are conserved, output is deterministic and closed over the schema.
mod common;
use serde_json::Value;
use sheaf_chrono::engine::Cache;
use sheaf_chrono::fact::Fact;
use sheaf_chrono::gate::{gate, Verdict};
use sheaf_chrono::ingest::{self, cli, read_csv, span_sha};
use std::path::{Path, PathBuf};

fn fx(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../neo4j/fixtures/ingest")
        .join(name)
        .to_string_lossy()
        .into_owned()
}
fn schema_path() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../neo4j/fixtures/loan/schema.json")
        .to_string_lossy()
        .into_owned()
}
fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lane-b-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

struct Run {
    code: i32,
    out: String,
    delta: String,
    rejects: String,
}

fn run_table(data: &str, mapping: &str, tag: &str) -> Result<Run, (i32, String)> {
    let d = tmp(tag);
    let (o, r) = (d.join("delta.jsonl"), d.join("rejects.jsonl"));
    let args = s(&[
        "table",
        &fx(data),
        &fx(mapping),
        &schema_path(),
        "--agent",
        "crm",
        "--vf",
        "100",
        "--out",
        o.to_str().unwrap(),
        "--rejects",
        r.to_str().unwrap(),
    ]);
    let (code, out) = cli(&args)?;
    Ok(Run {
        code,
        out,
        delta: std::fs::read_to_string(&o).unwrap(),
        rejects: std::fs::read_to_string(&r).unwrap(),
    })
}

fn run_triples(triples: &str, tag: &str) -> Run {
    let d = tmp(tag);
    let (o, r) = (d.join("delta.jsonl"), d.join("rejects.jsonl"));
    let args = s(&[
        "triples",
        &fx(triples),
        &fx("mapping.json"),
        &schema_path(),
        "--doc",
        &fx("memo.txt"),
        "--agent",
        "extractor-run",
        "--vf",
        "100",
        "--out",
        o.to_str().unwrap(),
        "--rejects",
        r.to_str().unwrap(),
    ]);
    let (code, out) = cli(&args).unwrap();
    Run {
        code,
        out,
        delta: std::fs::read_to_string(&o).unwrap(),
        rejects: std::fs::read_to_string(&r).unwrap(),
    }
}

fn facts(delta: &str) -> Vec<Fact> {
    delta
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
fn report(out: &str) -> Value {
    serde_json::from_str(out).unwrap()
}

/// The value a cell or span yields for this fact must be the fact's own (subject, rel end, or value).
fn same(cell: &Value, f: &Fact) -> bool {
    let want = match f.attr.as_str() {
        "@labels" => Value::String(f.subject.clone()),
        "@rel" => f.value["end"].clone(),
        _ => f.value.clone(),
    };
    let as_text = |v: &Value| match v {
        Value::String(x) => x.trim().to_string(),
        o => o.to_string(),
    };
    match (
        cell.as_f64().or_else(|| as_text(cell).parse().ok()),
        want.as_f64(),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => as_text(cell) == as_text(&want),
    }
}

/// Parse an F2 source and dereference it; Err names what failed.
fn resolve(f: &Fact) -> Result<(), String> {
    let src = &f.source;
    if let Some(rest) = src.strip_prefix("csv:") {
        let (path, loc) = rest.split_once("#row=").ok_or("csv: no #row=")?;
        let (row, col) = loc.split_once(";col=").ok_or("csv: no ;col=")?;
        let row: usize = row.parse().map_err(|_| "csv: row not a number")?;
        let recs = read_csv(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)?;
        let ci = recs[0]
            .iter()
            .position(|h| h == col)
            .ok_or("csv: no such column")?;
        let cell = recs
            .get(row)
            .and_then(|r| r.get(ci))
            .ok_or("csv: no such cell")?;
        return same(&Value::String(cell.clone()), f)
            .then_some(())
            .ok_or(format!("{src}: cell {cell:?} did not produce {f:?}"));
    }
    if let Some(rest) = src.strip_prefix("json:") {
        let (path, ptr) = rest.split_once('#').ok_or("json: no #pointer")?;
        let doc: Value =
            serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        let cell = doc.pointer(ptr).ok_or("json: pointer does not resolve")?;
        return same(cell, f)
            .then_some(())
            .ok_or(format!("{src}: {cell} did not produce {f:?}"));
    }
    if let Some(rest) = src.strip_prefix("text:") {
        let (path, loc) = rest.split_once("#char=").ok_or("text: no #char=")?;
        let (range, sha) = loc.split_once(";sha=").ok_or("text: no ;sha=")?;
        let (a, b) = range.split_once('-').ok_or("text: no range")?;
        let (a, b): (usize, usize) = (a.parse().map_err(|_| "a")?, b.parse().map_err(|_| "b")?);
        let doc = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let quote = ingest::char_span(&doc, a, b).ok_or("text: span outside doc")?;
        if span_sha(&quote) != sha || sha.len() != 12 {
            return Err(format!("{src}: sha does not match the span"));
        }
        let shown = match f.attr.as_str() {
            "@labels" => return Ok(()), // the span is the sentence naming the triple; its subject may be anaphoric
            "@rel" => f.value["end"].as_str().unwrap_or_default().to_string(),
            _ => match &f.value {
                Value::String(x) => x.clone(),
                o => o.to_string(),
            },
        };
        return quote
            .contains(&shown)
            .then_some(())
            .ok_or(format!("{src}: span {quote:?} does not contain {shown:?}"));
    }
    Err(format!("{src}: not an F2 source"))
}

#[test]
fn law_b_source_resolves() {
    let mut n = 0;
    for (data, tag) in [
        ("orgs.csv", "sr1"),
        ("orgs-contradict.csv", "sr2"),
        ("orgs-rejects.csv", "sr3"),
        ("applications.json", "sr4"),
    ] {
        let r = run_table(data, "mapping.json", tag).unwrap();
        for f in facts(&r.delta) {
            assert!(f.check().is_empty(), "{f:?}");
            assert_eq!(f.agent, "crm");
            resolve(&f).unwrap_or_else(|e| panic!("{e}"));
            n += 1;
        }
    }
    let t = run_triples("triples.jsonl", "sr5");
    assert_eq!(report(&t.out)["rejected"], 0, "{}", t.rejects);
    for f in facts(&t.delta) {
        assert!(f.source.starts_with("text:"), "{}", f.source);
        resolve(&f).unwrap_or_else(|e| panic!("{e}"));
        n += 1;
    }
    assert!(n >= 30, "only {n} facts checked");
    // the RFC 4180 corners survive into the cited cell: escaped quotes + CRLF inside a quoted field
    let r = run_table("orgs.csv", "mapping.json", "sr6").unwrap();
    let name = facts(&r.delta)
        .into_iter()
        .find(|f| f.subject == "org-10" && f.attr == "name")
        .unwrap();
    assert_eq!(name.value, Value::String("The \"Quiet\"\r\nCorner".into()));
    // a span that does not match its quote is refused, with a reason, and emits nothing
    let bad = run_triples("triples-bad.jsonl", "sr7");
    let rep = report(&bad.out);
    assert_eq!(
        (rep["rows_in"].as_u64(), rep["facts_out"].as_u64()),
        (Some(3), Some(0))
    );
    let reasons: Vec<Value> = bad
        .rejects
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(reasons.len(), 3);
    assert!(reasons[0]["reason"]
        .as_str()
        .unwrap()
        .contains("span mismatch"));
    assert!(reasons[1]["reason"]
        .as_str()
        .unwrap()
        .contains("span mismatch"));
    assert!(reasons[2]["reason"]
        .as_str()
        .unwrap()
        .contains("not in mapping.predicates"));
    assert!(reasons
        .iter()
        .all(|r| r["extractor"].is_string() && r["confidence"].is_number()));
}

#[test]
fn law_b_rows_conserved() {
    for (data, tag, rejected) in [
        ("orgs.csv", "rc1", 0),
        ("orgs-rejects.csv", "rc2", 2),
        ("applications.json", "rc3", 1),
    ] {
        let r = run_table(data, "mapping.json", tag).unwrap();
        assert_eq!(r.code, 0);
        let rep = report(&r.out);
        let (rin, emitted, rej) = (
            rep["rows_in"].as_u64().unwrap(),
            rep["rows_emitted"].as_u64().unwrap(),
            rep["rejected"].as_u64().unwrap(),
        );
        assert_eq!(rin, emitted + rej, "{data}");
        assert_eq!(rej, rejected, "{data}: {}", r.rejects);
        let rejects: Vec<Value> = r
            .rejects
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(rejects.len() as u64, rej);
        let fs = facts(&r.delta);
        assert_eq!(rep["facts_out"].as_u64().unwrap(), fs.len() as u64);
        // rows that emitted, read back from the sources; no rejected row contributes a fact
        let rows_of = |f: &Fact| -> usize {
            let s = &f.source;
            if let Some((_, r)) = s.split_once("#row=") {
                r.split(';').next().unwrap().parse().unwrap()
            } else {
                let p = s.split_once("#/").unwrap().1;
                p.split('/').next().unwrap().parse::<usize>().unwrap() + 1
            }
        };
        let emitting: std::collections::BTreeSet<usize> = fs.iter().map(rows_of).collect();
        assert_eq!(emitting.len() as u64, emitted, "{data}");
        for j in &rejects {
            assert!(!j["reason"].as_str().unwrap().is_empty());
            let row = j["row"].as_u64().unwrap() as usize;
            assert!(
                !emitting.contains(&row),
                "{data}: row {row} both emitted and rejected"
            );
        }
    }
}

#[test]
fn law_b_deterministic_schema_closed() {
    for data in ["orgs.csv", "applications.json"] {
        let a = run_table(data, "mapping.json", "det1").unwrap();
        let b = run_table(data, "mapping.json", "det2").unwrap();
        assert_eq!(a.delta, b.delta, "{data}: delta not byte-identical");
        assert_eq!(a.out, b.out);
        // sorted by (subject, attr, source) and no duplicate content id
        let fs = facts(&a.delta);
        let keys: Vec<_> = fs
            .iter()
            .map(|f| (&f.subject, &f.attr, &f.source))
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted);
        let ids: std::collections::BTreeSet<_> = fs.iter().map(|f| f.content_id()).collect();
        assert_eq!(ids.len(), fs.len());
        // delta lines omit id and tx (F1)
        assert!(a
            .delta
            .lines()
            .all(|l| !l.contains("\"id\"") && !l.contains("\"tx\"")));
    }
    let t1 = run_triples("triples.jsonl", "det3");
    let t2 = run_triples("triples.jsonl", "det4");
    assert_eq!(t1.delta, t2.delta);

    // a label outside the schema (not flagged unmodelled) is refused with exit 3 and writes nothing
    let d = tmp("det5");
    let o = d.join("delta.jsonl");
    let _ = std::fs::remove_file(&o);
    let args = s(&[
        "table",
        &fx("orgs.csv"),
        &fx("mapping-open.json"),
        &schema_path(),
        "--agent",
        "crm",
        "--vf",
        "1",
        "--out",
        o.to_str().unwrap(),
    ]);
    let e = cli(&args).unwrap_err();
    assert_eq!(e.0, 3, "{}", e.1);
    assert!(e.1.contains("Vendor"));
    assert!(!o.exists(), "a refused mapping emitted a delta");

    // the same checks on the typed API: relation outside the schema, unmapped coordinate, unmodelled is accepted
    let schema =
        sheaf_graph::schema::load(&std::fs::read_to_string(schema_path()).unwrap()).unwrap();
    let m = |t: &str| -> ingest::Mapping {
        serde_json::from_str(&format!(
            r#"{{"format":"sheaf-mapping/v1","tables":[{t}]}}"#
        ))
        .unwrap()
    };
    let bad_rel = m(
        r#"{"file":"a.csv","label":"Organization","id":"id","absent":["annual_revenue"],
                        "rels":[{"type":"OWNS","end_label":"Application","end_id":"x"}]}"#,
    );
    assert!(ingest::check_mapping(&bad_rel, &schema)
        .iter()
        .any(|v| v.contains("OWNS")));
    let unmapped = m(r#"{"file":"a.csv","label":"Organization","id":"id"}"#);
    assert!(ingest::check_mapping(&unmapped, &schema)
        .iter()
        .any(|v| v.contains("annual_revenue")));
    let open = m(r#"{"file":"a.csv","label":"Vendor","id":"id","unmodelled":true}"#);
    assert!(ingest::check_mapping(&open, &schema).is_empty());
    // unknown mapping fields are refused at parse time
    assert!(serde_json::from_str::<ingest::Mapping>(
        r#"{"format":"sheaf-mapping/v1","tabels":[]}"#
    )
    .is_err());
}

#[test]
fn law_b_gate_only() {
    // the module never writes a log: no append/stage/commit call, no Log construction, no raw file opening
    let src = include_str!("../src/ingest.rs");
    for banned in [
        ".append(",
        ".stage(",
        "commit(",
        "Log::",
        "OpenOptions",
        "File::create",
        "File::open",
    ] {
        assert!(!src.contains(banned), "ingest.rs contains {banned:?}");
    }
    // a delta enters only through the gate: the contradicting row quarantines, clean rows admit
    let (log, schema, st) = common::loan();
    let verdict = |data: &str, tag: &str| {
        let r = run_table(data, "mapping.json", tag).unwrap();
        let c = gate(&log, &facts(&r.delta), &schema, &st, &Cache::new(), 10_000).unwrap();
        (c.verdict, c.reasons)
    };
    let (v, why) = verdict("orgs.csv", "g1");
    assert_ne!(v, Verdict::Quarantine, "{why:?}");
    let (v, _) = verdict("applications.json", "g2");
    assert_ne!(v, Verdict::Quarantine);
    let (v, why) = verdict("orgs-contradict.csv", "g3");
    assert_eq!(v, Verdict::Quarantine);
    assert!(
        why.iter().any(|w| w.contains("org-1")
            && w.contains("csv:")
            && w.contains("#row=2;col=annual_revenue")),
        "{why:?}"
    );
    // the clean row of the contradicting file admits on its own
    let r = run_table("orgs-contradict.csv", "mapping.json", "g4").unwrap();
    let clean: Vec<Fact> = facts(&r.delta)
        .into_iter()
        .filter(|f| f.subject != "org-1")
        .collect();
    assert!(!clean.is_empty());
    let c = gate(&log, &clean, &schema, &st, &Cache::new(), 10_000).unwrap();
    assert_ne!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
    // extracted triples also go through the gate (memo agrees with the log)
    let t = run_triples("triples.jsonl", "g5");
    let c = gate(&log, &facts(&t.delta), &schema, &st, &Cache::new(), 10_000).unwrap();
    assert_ne!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
}
