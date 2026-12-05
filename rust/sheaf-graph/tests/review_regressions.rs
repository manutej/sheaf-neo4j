//! Regression tests for every reproduced finding of neo4j/REVIEW.md (independent review, 4 Dec 2026), plus the laws the
//! review showed had no assertion (F5, L3, L4, L5, emitters, G2 with an independent oracle, G5 with two glued runs).
mod common;
use common::fixture;
use serde_json::{json, Value};
use sheaf_graph::coherence::audit;
use sheaf_graph::graph::{ingest, parse_lines, Graph};
use sheaf_graph::operad::{compose, Skill};
use sheaf_graph::schema::load;
use sheaf_graph::skillsheaf::{drift, load_skills, Run};
use std::collections::BTreeMap;

fn node(id: &str, labels: &[&str], p: Value) -> String { json!({"type":"node","id":id,"labels":labels,"properties":p}).to_string() }
fn rel(id: &str, t: &str, s: &str, e: &str) -> String { json!({"type":"relationship","id":id,"label":t,"start":{"id":s},"end":{"id":e},"properties":{}}).to_string() }
fn loan() -> (Graph, sheaf_graph::schema::Schema, String) { let st = fixture("schema.json"); (ingest(&fixture("graph.jsonl")).unwrap(), load(&st).unwrap(), st) }
fn one_coord(gains: &[(&str, f64, f64)]) -> (sheaf_graph::schema::Schema, String) {
    let mut rels = serde_json::Map::new();
    for (t, gu, gv) in gains { rels.insert(t.to_string(), json!({"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":gu,"gv":gv}]})); }
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":rels}).to_string();
    (load(&t).unwrap(), t)
}
fn skill(v: Value) -> Skill { serde_json::from_value(v).unwrap() }

// ---------------- P1 ----------------
#[test]
fn p1_1_check_never_panics_on_wires_into_unknown_boxes() {
    let s = skill(json!({"name":"s","inputs":[{"name":"a","ty":"A"}],"outputs":[],
        "steps":[{"id":"x","kind":"script","inputs":[],"outputs":[{"name":"y","ty":"A"}]}],
        "wires":[{"from":"x.y","to":"nostep.i"},{"from":"x.y","to":"$in.a"}]}));
    let v = s.check().join("\n");
    assert!(v.contains("nostep.i is not a step input") && v.contains("$in.a is not a step input"), "{v}");
}
#[test]
fn p1_2_drift_and_skill_cypher_refuse_unchecked_skills() {
    let sf = load_skills(&fixture("skills.json")).unwrap();
    let s = skill(json!({"name":"s","inputs":[],"outputs":[],"steps":[],"wires":[{"from":"nodot","to":"$out.o"}]}));
    let r = Run { format: String::new(), skill: "s".into(), run: "r".into(), values: BTreeMap::new() };
    assert!(drift(&s, &sf.types, &r, 1e-6).unwrap_err().contains("not well-typed"));
    assert!(sheaf_graph::cypher::skill(&s).is_err());
    let _ = sheaf_graph::skillsheaf::skill_sheaf(&s, &sf.types, ""); // total: no panic
}
#[test]
fn p1_3_gate_rejects_unreadable_values_in_the_delta() {
    let (g, s, st) = loan();
    let d = parse_lines(&[node("dec-8", &["Decision"], json!({"outcome":"approve","tier_used":"low","max_risk_used":"0.75"})),
                          rel("r-94", "INFORMED", "ra-1", "dec-8"), rel("r-95", "APPLIED_POLICY", "dec-8", "pol-1")].join("\n")).unwrap();
    let v = sheaf_graph::gate::gate(&g, &d, &s, &st).unwrap();
    assert_eq!(v.decision, "REJECT"); assert_eq!(v.illtyped.len(), 1); assert!(v.reasons[0].contains("never treated as absent"), "{:?}", v.reasons);
    let d2 = parse_lines(&[node("dec-9", &["Decision"], json!({"tier_used":"HIGH","max_risk_used":0.6})), rel("r-96", "INFORMED", "ra-1", "dec-9")].join("\n")).unwrap();
    assert_eq!(sheaf_graph::gate::gate(&g, &d2, &s, &st).unwrap().decision, "REJECT", "off-table ordinal");
    // audit: ill-typed alone is not coherent
    let (s1, t1) = one_coord(&[("T", 1.0, 1.0)]);
    let g1 = ingest(&[node("a", &["N"], json!({"x": 1})), node("b", &["N"], json!({"x": "1"})), rel("e", "T", "a", "b")].join("\n")).unwrap();
    let a = audit(&g1, &s1, &t1).unwrap(); assert_eq!(a.summary.verdict, "illtyped"); assert_eq!(a.illtyped[0].node, "b");
    // drift: an off-table recorded value is reported, the run is not "faithful"
    let sf = load_skills(&fixture("skills.json")).unwrap();
    let c: Skill = serde_json::from_str(&fixture("composite.json")).unwrap();
    let mut r: Run = serde_json::from_str(&fixture("run-faithful.json")).unwrap();
    r.values.insert("tgt:decide.tier".into(), json!("HIGH"));
    let d = drift(&c, &sf.types, &r, 1e-6).unwrap(); assert_ne!(d.verdict, "faithful"); assert_eq!(d.illtyped.len(), 1);
}
#[test]
fn p1_4_no_user_text_can_end_a_comment() {
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let w = sheaf_graph::cypher::writeback(&a, "r1\nMATCH (n) DETACH DELETE n;\u{2028}x");
    for l in w.lines() { if l.contains("DETACH") { assert!(l.trim_start().starts_with("//") || l.contains("\"r1\\nMATCH"), "statement escaped a comment: {l}"); } }
    let mut sk: Skill = serde_json::from_str(&fixture("composite.json")).unwrap();
    sk.name = "s\nMATCH (n) DETACH DELETE n;\n//".into();
    let out = sheaf_graph::cypher::skill(&sk).unwrap();
    for l in out.lines() { if l.contains("DETACH") { assert!(l.trim_start().starts_with("//") || l.contains("\"s\\nMATCH"), "statement escaped a comment: {l}"); } }
}
#[test]
fn p1_5_names_with_backslashes_or_controls_are_refused() {
    let g = ingest(&node("a", &["L\\u0060) DETACH DELETE n //"], json!({}))).unwrap();
    assert!(sheaf_graph::cypher::load(&g).is_err());
    let g = ingest(&node("a", &["L"], json!({"k\\u0060": 1}))).unwrap();
    assert!(sheaf_graph::cypher::load(&g).is_err());
    let t = json!({"format":"sheaf-schema/v1","labels":{"L\\x":{"x":{"prop":"p\n"}}},"relations":{}}).to_string();
    let e = load(&t).unwrap_err().join("\n"); assert!(e.contains("label") && e.contains("property name"), "{e}");
    assert!(sheaf_graph::cypher::checked_ident("ok`name").is_ok());
}
#[test]
fn p1_6_constraints_admit_the_fixtures_integers() {
    let (g, s, _) = loan();
    let c = sheaf_graph::cypher::constraints(&s);
    assert!(c.contains("REQUIRE n.`stated_revenue` IS :: INTEGER | FLOAT") && !c.contains("IS :: FLOAT;"), "{c}");
    // every fixture value under a numeric coordinate is an INTEGER or FLOAT; under an ordinal one a STRING
    for n in &g.nodes { if let Ok(st) = sheaf_graph::compile::stalk(&s, &n.labels) { for c in st.values() { if let Some(v) = n.props.get(&c.prop) {
        match c.encode { sheaf_graph::schema::Encode::Ordinal(_) => assert!(v.is_string()), _ => assert!(v.is_number(), "{} {}", n.id, c.prop) } } } } }
}

// ---------------- P2 ----------------
#[test]
fn p2_1_uniqueness_follows_holonomy_not_grounding() {
    let (s, t) = one_coord(&[("ID", 1.0, 1.0), ("DBL", 2.0, 1.0)]);
    let g = ingest(&[node("a", &["N"], json!({})), node("b", &["N"], json!({})), node("c", &["N"], json!({})),
        rel("e1", "ID", "a", "b"), rel("e2", "ID", "b", "c"), rel("e3", "DBL", "c", "a"),
        node("p", &["N"], json!({"x": 3})), node("q", &["N"], json!({})), rel("e4", "ID", "p", "q")].join("\n")).unwrap();
    let a = audit(&g, &s, &t).unwrap();
    let f: BTreeMap<&str, &sheaf_graph::coherence::Fill> = a.fills.iter().map(|f| (f.node.as_str(), f)).collect();
    for k in ["a", "b", "c"] { assert!(!f[k].grounded && f[k].unique, "{k}: gain product 2 forces 0"); }
    assert!(f["q"].grounded && f["q"].unique);
    assert_eq!(a.summary.h0_relative, Some(0), "core certificate agrees: nothing is free");
    // trivial holonomy (all ID): the unpinned triangle is free, the core counts one free section
    let (s2, t2) = one_coord(&[("ID", 1.0, 1.0), ("DBL", 1.0, 1.0)]);
    let a2 = audit(&g, &s2, &t2).unwrap();
    assert!(a2.fills.iter().filter(|f| ["a", "b", "c"].contains(&f.node.as_str())).all(|f| !f.unique));
    assert_eq!(a2.summary.h0_relative, Some(1));
}
#[test]
fn p2_3_and_p2_4_operad_names_and_holes() {
    let sf = load_skills(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/collide.json")).unwrap()).unwrap();
    assert!(sf.skills[0].check().iter().any(|e| e.contains("'$'")), "a step id h/$in is refused");
    let f = skill(json!({"name":"f","inputs":[{"name":"a","ty":"A"}],"outputs":[{"name":"o","ty":"A"}],
        "steps":[{"id":"calc","kind":"script","inputs":[{"name":"i0","ty":"A"}],"outputs":[{"name":"o0","ty":"A"}]}],
        "wires":[{"from":"$in.a","to":"calc.i0"},{"from":"calc.o0","to":"$out.o"}]}));
    let g = skill(json!({"name":"g","inputs":[{"name":"i0","ty":"A"}],"outputs":[{"name":"o0","ty":"A"}],"steps":[],"wires":[{"from":"$in.i0","to":"$out.o0"}]}));
    assert!(compose(&f, "calc", &g).unwrap_err().join(" ").contains("not a hole"));
}
#[test]
fn p2_6_a_repointed_relationship_is_judged_as_new() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let base = ingest(&[node("a", &["N"], json!({"x": 0})), node("b", &["N"], json!({"x": 1})), node("d", &["N"], json!({"x": 0.9})), rel("r", "T", "a", "b")].join("\n")).unwrap();
    let d = parse_lines(&rel("r", "T", "d", "a")).unwrap();
    let v = sheaf_graph::gate::gate(&base, &d, &s, &t).unwrap();
    assert_eq!(v.decision, "REJECT"); assert_eq!(v.witnesses[0].rel, "r");
}
#[test]
fn p2_7_contradictions_cannot_dilute_through_missing_values() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let n = 1200; let mut l = vec![];
    for i in 0..n { l.push(node(&format!("v{i:04}"), &["N"], if i == 0 { json!({"x": 0}) } else if i == n - 1 { json!({"x": 1}) } else { json!({}) })); }
    for i in 0..n - 1 { l.push(rel(&format!("e{i:04}"), "T", &format!("v{i:04}"), &format!("v{:04}", i + 1))); }
    let a = audit(&ingest(&l.join("\n")).unwrap(), &s, &t).unwrap();
    assert_eq!(a.summary.flags, 0, "per-row discord 1/1199² is below tau");
    assert_eq!(a.summary.component_conflicts, 1); assert_ne!(a.summary.verdict, "coherent");
    let rec: Vec<&str> = a.component_conflicts[0].recorded.iter().map(|p| p.node.as_str()).collect();
    assert_eq!(rec, ["v0000", "v1199"]);
    // gate: the energy-only REJECT now names a witness
    let base = ingest(&[node("a", &["N"], json!({"x": 0})), node("b", &["N"], json!({})), node("c", &["N"], json!({"x": 0})), rel("e1", "T", "a", "b"), rel("e2", "T", "b", "c")].join("\n")).unwrap();
    let v = sheaf_graph::gate::gate(&base, &parse_lines(&node("a", &["N"], json!({"x": 1}))).unwrap(), &s, &t).unwrap();
    assert_eq!(v.decision, "REJECT"); assert_eq!(v.component_witnesses.len(), 1);
}
#[test]
fn p2_8_drift_is_strict_about_its_inputs() {
    let sf = load_skills(&fixture("skills.json")).unwrap();
    let c: Skill = serde_json::from_str(&fixture("composite.json")).unwrap();
    let mut r: Run = serde_json::from_str(&fixture("run-faithful.json")).unwrap();
    assert!(drift(&c, &sf.types, &r, f64::NAN).is_err());
    let mut wrong = r.clone(); wrong.skill = "other".into(); assert!(drift(&c, &sf.types, &wrong, 1e-6).is_err());
    r.values = r.values.into_iter().map(|(k, v)| (k.replace("src:", "source:").replace("tgt:", "target:"), v)).collect();
    assert!(drift(&c, &sf.types, &r, 1e-6).unwrap_err().contains("name no port end"));
}
#[test]
fn p2_9_unknown_fields_are_refused() {
    let t = json!({"format":"sheaf-schema/v1","polcy":{"tau":0.5},"labels":{"N":{"x":{"prop":"x","encod":"bool"}}},"relations":{}}).to_string();
    assert!(load(&t).is_err());
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gain_v":2}]}}}).to_string();
    assert!(load(&t).is_err());
    assert!(load_skills(&json!({"types":{},"skills":[{"name":"s","inputz":[]}]}).to_string()).is_err());
    assert!(serde_json::from_value::<Run>(json!({"skill":"s","values":{},"extra":1})).is_err());
}
#[test]
fn p2_10_rerun_supersedes_its_earlier_obstructions() {
    let (g, s, st) = loan(); let w = sheaf_graph::cypher::writeback(&audit(&g, &s, &st).unwrap(), "run-1");
    let i = w.find("SET old.superseded = true").unwrap(); let j = w.find("o.superseded = false").unwrap();
    assert!(i < j, "supersede runs before the new obstructions are written");
}
#[test]
fn p2_12_huge_integers_are_not_emitted_as_cypher_integers() {
    assert_eq!(sheaf_graph::cypher::lit(&json!(18446744073709551615u64)), "1.8446744073709552e19");
    assert_eq!(sheaf_graph::cypher::lit(&json!(9223372036854775807i64)), "9223372036854775807");
}

// ---------------- laws without an assertion before the review ----------------
#[test]
fn f5_nothing_missing_means_no_fill_and_no_core_call() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let g = ingest(&[node("a", &["N"], json!({"x": 1})), node("b", &["N"], json!({"x": 2})), rel("e", "T", "a", "b")].join("\n")).unwrap();
    let a = audit(&g, &s, &t).unwrap();
    assert!(a.fills.is_empty()); assert_eq!(a.summary.h0_relative, Some(0)); assert_eq!(a.summary.fill_converged, None);
}
#[test]
fn l3_blame_sums_incident_discord() {
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let total: f64 = a.blame.iter().map(|b| b.incident_discord).sum();
    assert!((total - 2.0 * a.summary.energy).abs() < 1e-12, "each row's discord is counted at both endpoints");
    let b: BTreeMap<&str, f64> = a.blame.iter().map(|b| (b.node.as_str(), b.incident_discord)).collect();
    assert!((b["dec-5"] - 0.36).abs() < 1e-12 && (b["pol-1"] - 0.01).abs() < 1e-12);
}
#[test]
fn l4_l5_inferred_tagging_and_raw_values() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let g = ingest(&[node("a", &["N"], json!({"x": 0})), node("b", &["N"], json!({})), node("c", &["N"], json!({"x": 1})), rel("e1", "T", "a", "b"), rel("e2", "T", "b", "c")].join("\n")).unwrap();
    let a = audit(&g, &s, &t).unwrap();
    assert_eq!(a.flags.len(), 2); assert!(a.flags.iter().all(|f| f.kind == "inferred"));
    assert!((a.fills[0].value - 0.5).abs() < 1e-12);
    let (lg, ls, lst) = loan(); let la = audit(&lg, &ls, &lst).unwrap();
    let r10 = la.flags.iter().find(|f| f.rel == "r-10").unwrap();
    assert_eq!((r10.rows[0].u_raw.clone(), r10.rows[0].v_raw.clone()), (Some(json!(0.82)), Some(json!(0.41))));
}
#[test]
fn emitters_load_and_skill_shapes() {
    let (g, _, _) = loan();
    let l = sheaf_graph::cypher::load(&g).unwrap();
    assert_eq!(l.lines().filter(|x| x.starts_with("CREATE (")).count(), g.nodes.len());
    assert_eq!(l.lines().filter(|x| x.starts_with("MATCH (a")).count(), g.rels.len());
    let sk: Skill = serde_json::from_str(&fixture("composite.json")).unwrap();
    let s = sheaf_graph::cypher::skill(&sk).unwrap();
    assert!(s.contains("MERGE (s:SheafSkill") && s.contains("MERGE (x)-[w:WIRE"));
    for bad in ["DELETE", "REMOVE", "DROP"] { assert!(!l.contains(bad) && !s.contains(bad)); }
}

/// G2 with an oracle that shares no code with the product: reads the JSONL and the schema JSON as plain Values and
/// recomputes Σ (gv·enc(v) − gu·enc(u))² for every relationship whose endpoints carry readable values.
#[test]
fn g2_independent_oracle_on_loan() {
    let schema: Value = serde_json::from_str(&fixture("schema.json")).unwrap();
    let mut nodes: BTreeMap<String, (Vec<String>, Value)> = BTreeMap::new(); let mut rels = vec![];
    for line in fixture("graph.jsonl").lines() { let v: Value = serde_json::from_str(line).unwrap();
        if v["type"] == "node" { nodes.insert(v["id"].as_str().unwrap().into(), (v["labels"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect(), v["properties"].clone())); }
        else { rels.push((v["id"].as_str().unwrap().to_string(), v["label"].as_str().unwrap().to_string(), v["start"]["id"].as_str().unwrap().to_string(), v["end"]["id"].as_str().unwrap().to_string())); } }
    let enc = |label: &str, coord: &str, props: &Value| -> Option<f64> {
        let c = &schema["labels"][label][coord]; let raw = &props[c["prop"].as_str().unwrap()];
        if raw.is_null() { return None; }
        match &c["encode"] { Value::String(s) if s == "number" => raw.as_f64(),
            Value::Object(o) if o.contains_key("affine") => { let a = &o["affine"]; Some((raw.as_f64()? - a[0].as_f64().unwrap()) / (a[1].as_f64().unwrap() - a[0].as_f64().unwrap())) }
            Value::Object(o) if o.contains_key("ordinal") => o["ordinal"][raw.as_str()?].as_f64(), _ => panic!("oracle: unknown encoder") } };
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let mut checked = 0;
    for (id, ty, u, v) in &rels { let Some(rule) = schema["relations"].get(ty) else { continue };
        let (from, to) = (rule["from"].as_str().unwrap(), rule["to"].as_str().unwrap());
        if !nodes[u].0.iter().any(|l| l == from) || !nodes[v].0.iter().any(|l| l == to) { continue; }
        let mut d = 0.0; let mut ok = true;
        for ag in rule["agree"].as_array().unwrap() {
            let (gu, gv) = (ag.get("gu").and_then(|x| x.as_f64()).unwrap_or(1.0), ag.get("gv").and_then(|x| x.as_f64()).unwrap_or(1.0));
            match (enc(from, ag["u"].as_str().unwrap(), &nodes[u].1), enc(to, ag["v"].as_str().unwrap(), &nodes[v].1)) { (Some(x), Some(y)) => d += (gv * y - gu * x).powi(2), _ => ok = false } }
        if !ok { continue; }
        assert!((a.discord_by_rel[id] - d).abs() <= 1e-9, "{id}: product {} vs oracle {d}", a.discord_by_rel[id]);
        assert_eq!(a.flags.iter().any(|f| &f.rel == id), d > s.policy.tau, "{id}");
        checked += 1;
    }
    assert_eq!(checked, 23, "26 relationships with rules minus the 3 touching a missing value (org-2 revenue, ra-4 tier, app-6/ra-6 risk)");
}

/// G5 with two runs glued: a faithful run of the outer skill and a faithful run of the inner skill that agree on the
/// hole's interface glue to a faithful run of the composite.
#[test]
fn g5_glued_faithful_runs_are_faithful() {
    let sf = load_skills(&fixture("skills.json")).unwrap();
    let get = |n: &str| sf.skills.iter().find(|s| s.name == n).unwrap().clone();
    let (f, g) = (get("loan_approval"), get("risk_pipeline"));
    let c = compose(&f, "risk_model", &g).unwrap();
    let rf: BTreeMap<String, Value> = [("src:$in.credit", json!(0.7)), ("tgt:policy_check.credit", json!(0.7)), ("src:policy_check.eligible", json!(true)),
        ("tgt:decide.eligible", json!(true)), ("src:risk_model.tier", json!("high")), ("tgt:decide.tier", json!("high")), ("src:decide.decision", json!("deny")),
        ("tgt:report.decision", json!("deny")), ("tgt:$out.decision", json!("deny"))].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let rg: BTreeMap<String, Value> = [("src:score.score", json!(0.82)), ("tgt:tierize.score", json!(0.82)), ("src:tierize.tier", json!("high")), ("tgt:$out.tier", json!("high"))]
        .into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let run = |skill: &Skill, values: BTreeMap<String, Value>| Run { format: String::new(), skill: skill.name.clone(), run: "g5".into(), values };
    assert_eq!(drift(&f, &sf.types, &run(&f, rf.clone()), 1e-6).unwrap().verdict, "faithful");
    assert_eq!(drift(&g, &sf.types, &run(&g, rg.clone()), 1e-6).unwrap().verdict, "faithful");
    assert_eq!(rf["src:risk_model.tier"], rg["tgt:$out.tier"], "the two runs agree on the interface");
    // glue: drop the hole's and the inner interface's port ends (identified away by composition), prefix the inner run
    let mut glued: BTreeMap<String, Value> = rf.into_iter().filter(|(k, _)| !k.contains("risk_model.")).collect();
    for (k, v) in rg { if k.contains("$in.") || k.contains("$out.") { continue; } let (role, rest) = k.split_once(':').unwrap(); glued.insert(format!("{role}:risk_model/{rest}"), v); }
    let d = drift(&c, &sf.types, &run(&c, glued), 1e-6).unwrap();
    assert_eq!(d.verdict, "faithful", "{:?}", d.drift); assert!(d.warnings.is_empty(), "{:?}", d.warnings);
}

// ---------------- re-check findings (REVIEW "Re-check (after fixes)") ----------------
#[test]
fn n1_illtyped_value_cannot_enter_over_two_writes() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let base = ingest(&node("a", &["N"], json!({"x": 0}))).unwrap();
    let step1 = parse_lines(&node("z", &["N"], json!({"x": "5.0"}))).unwrap();
    assert_eq!(sheaf_graph::gate::gate(&base, &step1, &s, &t).unwrap().decision, "REJECT", "unlinked node with an unreadable schema coordinate");
    let mid = base.merge(&step1).unwrap(); // suppose it got in some other way
    let v = sheaf_graph::gate::gate(&mid, &parse_lines(&rel("e", "T", "a", "z")).unwrap(), &s, &t).unwrap();
    assert_eq!(v.decision, "REJECT", "linking pulls the unreadable value into the complex"); assert_eq!(v.illtyped[0].node, "z");
}
#[test]
fn n2_coordinate_names_and_nested_maps_are_refused() {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x` IF NOT EXISTS\nMATCH (m) DETACH DELETE m //":{"prop":"x"}}},"relations":{}}).to_string();
    assert!(load(&t).is_err());
    let g = ingest(&node("a", &["N"], json!({"m": {"k`": 1}}))).unwrap(); assert!(sheaf_graph::cypher::load(&g).is_err());
    let g = ingest(&node("a", &["N"], json!({"sg_id": "mine"}))).unwrap(); assert!(sheaf_graph::cypher::load(&g).unwrap_err().contains("reserved"));
}
#[test]
fn n3_holonomy_is_exact_on_long_gain_chains() {
    for (len, gu, gv) in [(1100usize, 2.0, 1.0), (1200, 1.0, 2.0), (20_000, 3.0, 1.0)] { // unpinned paths: trees always carry a free section
        let (s, _) = one_coord(&[("T", gu, gv)]);
        let mut l = vec![]; for i in 0..=len { l.push(node(&format!("v{i}"), &["N"], json!({}))); }
        for i in 0..len { l.push(rel(&format!("e{i}"), "T", &format!("v{i}"), &format!("v{}", i + 1))); }
        let cs = sheaf_graph::compile::compile(&ingest(&l.join("\n")).unwrap(), &s).unwrap(); let comp = cs.components();
        assert!(sheaf_graph::coherence::has_free_section(&cs, &comp, comp[0]), "path len {len}");
    }
    // a gain-½ path feeding a holonomy-2 triangle never carries a free section, however long the path
    let (s, _) = one_coord(&[("H", 0.5, 1.0), ("ID", 1.0, 1.0), ("DBL", 2.0, 1.0)]);
    let mut l = vec![]; let len = 1200;
    for i in 0..=len { l.push(node(&format!("p{i}"), &["N"], json!({}))); }
    for i in 0..len { l.push(rel(&format!("h{i}"), "H", &format!("p{i}"), &format!("p{}", i + 1))); }
    for n in ["a", "b"] { l.push(node(n, &["N"], json!({}))); }
    l.push(rel("t1", "ID", &format!("p{len}"), "a")); l.push(rel("t2", "ID", "a", "b")); l.push(rel("t3", "DBL", "b", &format!("p{len}")));
    let cs = sheaf_graph::compile::compile(&ingest(&l.join("\n")).unwrap(), &s).unwrap(); let comp = cs.components();
    assert!(!sheaf_graph::coherence::has_free_section(&cs, &comp, comp[0]));
}
#[test]
fn n4_touching_an_old_contradiction_is_not_blamed() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let base = ingest(&[node("a", &["N"], json!({"x": 0})), node("b", &["N"], json!({})), node("c", &["N"], json!({"x": 1})), rel("e1", "T", "a", "b"), rel("e2", "T", "b", "c")].join("\n")).unwrap();
    let d = parse_lines(&[node("d", &["N"], json!({"x": 0.5})), rel("e3", "T", "d", "b")].join("\n")).unwrap();
    let v = sheaf_graph::gate::gate(&base, &d, &s, &t).unwrap();
    assert_eq!(v.decision, "ADMIT", "{:?}", v.reasons); assert!(v.energy_delta.abs() < 1e-12);
}
#[test]
fn n5_every_reject_names_something() {
    let (s, t) = one_coord(&[("T", 1.0, 1.0)]);
    let base = ingest(&[node("a", &["N"], json!({"x": 0})), node("b", &["N"], json!({"x": 0})), rel("e", "T", "a", "b")].join("\n")).unwrap();
    let v = sheaf_graph::gate::gate(&base, &parse_lines(&node("a", &["N"], json!({"x": 0.0005}))).unwrap(), &s, &t).unwrap();
    assert_eq!(v.decision, "REJECT"); assert!(v.witnesses.is_empty(), "the rise 2.5e-7 is below tau");
    assert!(v.reasons.iter().any(|r| r.contains("e (+")), "{:?}", v.reasons);
}
#[test]
fn drift_refuses_half_misspelt_runs_and_lists_opaque_ends() {
    let sf = load_skills(&fixture("skills.json")).unwrap();
    let c: Skill = serde_json::from_str(&fixture("composite.json")).unwrap();
    let mut r: Run = serde_json::from_str(&fixture("run-drift.json")).unwrap();
    let v = r.values.remove("tgt:decide.tier").unwrap(); r.values.insert("tgt:decide.teir".into(), v);
    assert!(drift(&c, &sf.types, &r, 1e-6).unwrap_err().contains("decide.teir"));
    let mut ok: Run = serde_json::from_str(&fixture("run-faithful.json")).unwrap();
    ok.values.insert("src:risk_model/featurize.features".into(), json!("…"));
    let d = drift(&c, &sf.types, &ok, 1e-6).unwrap(); assert_eq!(d.verdict, "faithful");
    assert!(d.warnings.iter().any(|w| w.contains("opaque port end")));
}
#[test]
fn encoded_magnitude_is_bounded_too() {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x","encode":{"affine":[0, 1e-10]}}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x"}]}}}).to_string();
    let s = load(&t).unwrap();
    let g = ingest(&[node("a", &["N"], json!({"x": 1e70})), node("b", &["N"], json!({"x": 0})), rel("e", "T", "a", "b")].join("\n")).unwrap();
    let a = audit(&g, &s, &t).unwrap(); assert_eq!(a.illtyped[0].node, "a"); assert_eq!(a.summary.verdict, "illtyped");
}
