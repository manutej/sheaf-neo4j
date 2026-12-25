//! Tiers R / X / S for nodes 1.1–1.7, 1.10, 1.11 and the global laws G1–G5.
mod common;
use common::{fixture, Rng};
use serde_json::json;
use sheaf_graph::coherence::audit;
use sheaf_graph::compile::compile;
use sheaf_graph::graph::{ingest, parse_lines};
use sheaf_graph::schema::{decode, encode, load, Enc, Encode};
use std::collections::BTreeMap;

fn loan() -> (sheaf_graph::graph::Graph, sheaf_graph::schema::Schema, String) {
    let st = fixture("schema.json"); (ingest(&fixture("graph.jsonl")).unwrap(), load(&st).unwrap(), st)
}
fn node(id: &str, labels: &[&str], p: serde_json::Value) -> String { json!({"type":"node","id":id,"labels":labels,"properties":p}).to_string() }
fn rel(id: &str, t: &str, s: &str, e: &str) -> String { json!({"type":"relationship","id":id,"label":t,"start":{"id":s},"end":{"id":e},"properties":{}}).to_string() }

// ---------- 1.1 ingest ----------
#[test]
fn ingest_rejects_and_names_bad_lines() {
    let t = format!("{}\nnot json\n{{\"type\":\"widget\"}}\n{{\"type\":\"node\"}}\n", node("a", &["X"], json!({})));
    let e = ingest(&t).unwrap_err();
    let lines: Vec<usize> = e.iter().map(|x| x.line).collect();
    assert_eq!(lines, vec![2, 3, 4], "{e:?}");
}
#[test]
fn ingest_is_canonical() {
    let a = ingest(&[node("b", &["Y", "X", "X"], json!({})), node("a", &[], json!({})), rel("r2", "T", "a", "b"), rel("r1", "T", "b", "a")].join("\n")).unwrap();
    assert_eq!(a.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(a.nodes[1].labels, ["X", "Y"]);
    assert_eq!(a.rels.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["r1", "r2"]);
    assert!(ingest(&[node("a", &[], json!({})), node("a", &[], json!({}))].join("\n")).is_err(), "duplicate ids refused");
}
#[test]
fn ingest_rejects_dangling() {
    let e = ingest(&[node("a", &[], json!({})), rel("r", "T", "a", "zz")].join("\n")).unwrap_err();
    assert!(e[0].reason.contains("r points at a node that is not in the graph"));
    assert!(parse_lines(&rel("r", "T", "a", "zz")).is_ok(), "deltas may point into a base graph");
}

// ---------- 1.2 type / 1.3.3 encode ----------
#[test]
fn schema_rejects_unknown_coord() {
    let s = json!({"format":"sheaf-schema/v1","labels":{"A":{"x":{"prop":"x"}}},"relations":{"T":{"from":"A","to":"B","agree":[{"u":"x","v":"y"}]}}});
    let e = load(&s.to_string()).unwrap_err().join("\n");
    assert!(e.contains("label B has no stalk") && e.contains("y is not a coordinate of B"), "{e}");
}
#[test]
fn schema_rejects_bad_gain() {
    let s = json!({"format":"sheaf-schema/v1","labels":{"A":{"x":{"prop":"x","encode":{"affine":[1,1]}}}},"relations":{"T":{"from":"A","to":"A","agree":[{"u":"x","v":"x","gu":0}]}}});
    let e = load(&s.to_string()).unwrap_err().join("\n");
    assert!(e.contains("gain must be finite and non-zero") && e.contains("affine needs finite lo < hi"), "{e}");
}
#[test]
fn encode_laws() {
    let a = Encode::Affine([10.0, 20.0]);
    assert_eq!(encode(&a, Some(&json!(10))), Enc::Value(0.0)); assert_eq!(encode(&a, Some(&json!(20))), Enc::Value(1.0));
    let mut r = Rng(7); for _ in 0..200 { let (x, y) = (r.f() * 40.0, r.f() * 40.0);
        if let (Enc::Value(ex), Enc::Value(ey)) = (encode(&a, Some(&json!(x))), encode(&a, Some(&json!(y)))) { assert_eq!(x < y, ex < ey); } }
    let o = Encode::Ordinal(BTreeMap::from([("lo".to_string(), 0.0), ("hi".to_string(), 1.0)]));
    assert_eq!(encode(&o, Some(&json!("hi"))), Enc::Value(1.0));
    assert!(matches!(encode(&o, Some(&json!("??"))), Enc::Bad(_)), "unknown ordinal is never a silent 0");
    assert_eq!(encode(&o, None), Enc::Missing); assert_eq!(encode(&o, Some(&json!(null))), Enc::Missing);
    assert_eq!(decode(&a, 0.5), json!(15.0)); assert_eq!(decode(&o, 0.9), json!("hi"));
}

// ---------- 1.3 compile ----------
#[test]
fn compile_rows_match_hand_count() {
    let (g, s, _) = loan(); let cs = compile(&g, &s).unwrap();
    assert_eq!(cs.rows.len(), 6 * 4 + 2, "SUBMITTED, ASSESSED_BY, INFORMED, APPLIED_POLICY per application + 2 ABOUT; PRECEDENT_FOR has no rule");
    let mut labels: Vec<&str> = cs.rows.iter().map(|r| r.label.as_str()).collect(); labels.sort(); labels.dedup();
    assert_eq!(labels.len(), cs.rows.len(), "C4 labels injective");
    for r in &cs.rows { assert_eq!(sheaf_graph::compile::parse_row_label(&r.label), Some((r.rel.as_str(), r.k))); }
}
#[test]
fn multilabel_union_and_conflict() {
    let s = json!({"format":"sheaf-schema/v1","labels":{"A":{"x":{"prop":"x"}},"B":{"y":{"prop":"y"}},"C":{"x":{"prop":"other"}}},"relations":{}});
    let s = load(&s.to_string()).unwrap();
    let st = sheaf_graph::compile::stalk(&s, &["A".into(), "B".into()]).unwrap();
    assert_eq!(st.keys().copied().collect::<Vec<_>>(), ["x", "y"]);
    assert!(sheaf_graph::compile::stalk(&s, &["A".into(), "C".into()]).is_err());
}

/// C3, tier X: coordinate-split == node-grouped complex. Domain: 2–3 nodes, stalk dims {1,2}, 1–2 relationships
/// (multisets of ordered pairs u≠v), each one agree-pair (any coordinate on each side) with gv ∈ {1,2}, gu = 1.
/// Every case goes through the core twice. Grouped H0 = split H0 + #coordinates in no row; H1 and energy equal.
#[test]
fn grouping_invariance_exhaustive() {
    let mut cases = 0;
    for n in 2..=3usize { for dmask in 0..(1u32 << n) {
        let dims: Vec<usize> = (0..n).map(|i| 1 + ((dmask >> i) & 1) as usize).collect();
        let pairs: Vec<(usize, usize)> = (0..n).flat_map(|u| (0..n).filter(move |&v| v != u).map(move |v| (u, v))).collect();
        let mut rels: Vec<Vec<(usize, usize, usize, usize, f64)>> = vec![];
        let opts = |&(u, v): &(usize, usize)| -> Vec<(usize, usize, usize, usize, f64)> { let mut o = vec![]; for cu in 0..dims[u] { for cv in 0..dims[v] { for gv in [1.0, 2.0] { o.push((u, v, cu, cv, gv)); } } } o };
        for (i, p) in pairs.iter().enumerate() { for a in opts(p) { rels.push(vec![a]);
            for q in &pairs[i..] { for b in opts(q) { rels.push(vec![a, b]); } } } }
        for rs in rels {
            let mut r = Rng(0x9E37 + cases as u64);
            let x: Vec<Vec<f64>> = dims.iter().map(|&d| (0..d).map(|_| (r.f() * 8.0).round() / 4.0).collect()).collect();
            // grouped spec
            let gnodes: Vec<_> = (0..n).map(|i| json!({"id": format!("n{i}"), "dim": dims[i]})).collect();
            let sel = |d: usize, c: usize, g: f64| { let mut row = vec![0.0; d]; row[c] = g; json!([row]) };
            let gedges: Vec<_> = rs.iter().enumerate().map(|(j, &(u, v, cu, cv, gv))| json!({"u": u, "v": v, "Fu": sel(dims[u], cu, 1.0), "Fv": sel(dims[v], cv, gv), "label": format!("e{j}")})).collect();
            let gspec = json!({"format":"frontier-sheaf/v1","nodes":gnodes,"edges":gedges,"x":x,"options":{"k":6,"null_reps":0,"seed":1,"top":10}});
            // split spec via the product compiler
            let mut lines = vec![];
            for i in 0..n { let mut p = serde_json::Map::new(); for c in 0..dims[i] { p.insert(format!("p{c}"), json!(x[i][c])); }
                lines.push(json!({"type":"node","id":format!("n{i}"),"labels":[format!("D{}", dims[i])],"properties":p}).to_string()); }
            let mut relations = serde_json::Map::new();
            for (j, &(u, v, cu, cv, gv)) in rs.iter().enumerate() {
                let t = format!("T{j}");
                lines.push(json!({"type":"relationship","id":format!("r{j}"),"label":t,"start":{"id":format!("n{u}")},"end":{"id":format!("n{v}")}}).to_string());
                relations.insert(t, json!({"from": format!("D{}", dims[u]), "to": format!("D{}", dims[v]), "agree":[{"u":format!("c{cu}"),"v":format!("c{cv}"),"gu":1.0,"gv":gv}]}));
            }
            let schema = json!({"format":"sheaf-schema/v1","labels":{"D1":{"c0":{"prop":"p0"}},"D2":{"c0":{"prop":"p0"},"c1":{"prop":"p1"}}},"relations":relations});
            let s = load(&schema.to_string()).unwrap();
            let g = ingest(&lines.join("\n")).unwrap();
            let cs = compile(&g, &s).unwrap();
            let xs: Vec<f64> = cs.nodes.iter().map(|c| c.value.unwrap()).collect();
            let a = sheaf_graph::core_analyze(&gspec, None).unwrap();
            let b = sheaf_graph::core_analyze(&cs.spec(&xs, 1), None).unwrap();
            let total: usize = dims.iter().sum();
            assert_eq!(a.h0.dim, b.h0.dim + (total - cs.nodes.len()), "H0, case {cases}");
            assert_eq!(a.h1.dim, b.h1.dim, "H1, case {cases}");
            let (ea, eb) = (a.energy_xlx.unwrap(), b.energy_xlx.unwrap());
            assert!((ea - eb).abs() <= 1e-9 * ea.max(1.0), "energy {ea} vs {eb}, case {cases}");
            cases += 1;
        }
    } }
    eprintln!("C3: {cases} cases"); assert_eq!(cases, 4_512);
}

// ---------- 1.4 fill ----------
#[test]
fn fill_keeps_boundary_and_grounds_from_neighbours() {
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let f: BTreeMap<&str, &sheaf_graph::coherence::Fill> = a.fills.iter().map(|f| (f.coord.as_str(), f)).collect();
    assert_eq!(f["org-2.revenue"].decoded, json!(620000.0), "filled from the application's stated revenue");
    assert_eq!(f["ra-4.tier"].decoded, json!("medium"), "filled from the decision that used it");
    // boundary values unchanged: every observed coordinate's value in the analysed x equals its encoding
    let cs = compile(&g, &s).unwrap(); let fl = sheaf_graph::coherence::fill(&cs, 1).unwrap();
    for (i, c) in cs.nodes.iter().enumerate() { if let Some(v) = c.value { assert_eq!(fl.x[i], v, "{}", c.id); } }
}
#[test]
fn ungrounded_fill_is_marked_and_h0_relative_counts_unpinned_components() {
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let ung: Vec<&str> = a.fills.iter().filter(|f| !f.grounded).map(|f| f.coord.as_str()).collect();
    assert_eq!(ung, ["app-6.risk", "ra-6.risk"]);
    for f in a.fills.iter().filter(|f| !f.grounded) { assert_eq!(f.decoded, json!(null)); assert_eq!(f.value, 0.0); }
    // cross-check against the core's certificate: dim H0(X,B;F) = number of unpinned components that carry a free
    // section (trivial holonomy) — not simply the unpinned count (REVIEW P2-1; see p2_1_uniqueness_follows_holonomy_not_grounding)
    let cs = compile(&g, &s).unwrap(); let comp = cs.components();
    let mut pinned = std::collections::BTreeSet::new(); for (i, c) in cs.nodes.iter().enumerate() { if c.value.is_some() { pinned.insert(comp[i]); } }
    let free = comp.iter().copied().collect::<std::collections::BTreeSet<_>>().into_iter().filter(|c| !pinned.contains(c))
        .filter(|&c| sheaf_graph::coherence::has_free_section(&cs, &comp, c)).count();
    assert_eq!(a.summary.h0_relative, Some(free));
    assert!(a.fills.iter().filter(|f| !f.grounded).all(|f| !f.unique), "trivial holonomy: ungrounded values are free, not unique");
}
/// F4, tier S: equal gains ⇒ each grounded fill lies within [min, max] of its component's recorded values.
#[test]
fn fill_maximum_principle_sampled() {
    let mut r = Rng(0xF4);
    let schema = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":1.5,"gv":1.5}]}}});
    let s = load(&schema.to_string()).unwrap();
    for case in 0..256 {
        let n = 3 + r.below(8); let m = n + r.below(2 * n);
        let mut lines = vec![];
        for i in 0..n { let p = if r.below(3) == 0 { json!({}) } else { json!({"x": (r.f() * 100.0).round() / 10.0}) }; lines.push(node(&format!("v{i}"), &["N"], p)); }
        for j in 0..m { let (u, v) = (r.below(n), r.below(n)); if u != v { lines.push(rel(&format!("e{j}"), "T", &format!("v{u}"), &format!("v{v}"))); } }
        let g = ingest(&lines.join("\n")).unwrap(); let cs = compile(&g, &s).unwrap();
        if cs.nodes.is_empty() { continue; }
        let f = sheaf_graph::coherence::fill(&cs, 1).unwrap(); let comp = cs.components();
        for i in 0..cs.nodes.len() { if f.filled[i] && f.grounded[i] {
            let vals: Vec<f64> = (0..cs.nodes.len()).filter(|&j| comp[j] == comp[i]).filter_map(|j| cs.nodes[j].value).collect();
            let (lo, hi) = (vals.iter().cloned().fold(f64::INFINITY, f64::min), vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            assert!(f.x[i] >= lo - 1e-8 && f.x[i] <= hi + 1e-8, "case {case}: {} = {} outside [{lo}, {hi}]", cs.nodes[i].id, f.x[i]);
        } }
    }
}

// ---------- 1.5 / 1.6 localize, G2 / G3 ----------
fn direct_discord(g: &sheaf_graph::graph::Graph, s: &sheaf_graph::schema::Schema) -> BTreeMap<String, f64> {
    // no-core oracle: recompute (gv·xv − gu·xu)² per relationship from the product's compile + fill, without the core.
    // It checks the core path (L1, top law), NOT compile itself — g2_independent_oracle_on_loan shares no product code.
    let cs = compile(g, s).unwrap(); let f = sheaf_graph::coherence::fill(&cs, 1).unwrap();
    let mut d = BTreeMap::new();
    for r in &cs.rows { *d.entry(r.rel.clone()).or_insert(0.0) += (r.gv * f.x[r.v] - r.gu * f.x[r.u]).powi(2); }
    d
}
#[test]
fn soundness_matches_direct_oracle_on_loan() {
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let d = direct_discord(&g, &s);
    for (rel, v) in &d { assert!((a.discord_by_rel[rel] - v).abs() <= 1e-9, "{rel}: {} vs {v}", a.discord_by_rel[rel]); }
    let flagged: Vec<&str> = { let mut v: Vec<&str> = a.flags.iter().map(|f| f.rel.as_str()).collect(); v.sort(); v };
    let oracle: Vec<&str> = d.iter().filter(|(_, &v)| v > s.policy.tau).map(|(k, _)| k.as_str()).collect();
    assert_eq!(flagged, oracle);
    assert_eq!(flagged, ["r-08", "r-10", "r-19", "r-26"], "the four planted conflicts and nothing else");
    assert!(a.flags.iter().all(|f| f.kind == "observed"));
    assert!((a.summary.energy - 0.6677).abs() < 1e-9);
}
#[test]
fn top_covers_all_edges() {
    let (g, s, _) = loan(); let cs = compile(&g, &s).unwrap(); assert!(cs.rows.len() > 10);
    let x: Vec<f64> = (0..cs.nodes.len()).map(|i| i as f64).collect(); // every row has discord > 0 unless gains cancel
    let rep = sheaf_graph::core_analyze(&cs.spec(&x, 1), None).unwrap();
    let nonzero = cs.rows.iter().filter(|r| (r.gv * x[r.v] - r.gu * x[r.u]).abs() > 0.0).count();
    assert_eq!(rep.edges_by_discord.len(), nonzero);
}
#[test]
fn soundness_and_no_false_positives_sampled() {
    let mut r = Rng(0x62);
    for case in 0..256 {
        let consistent = case % 2 == 0;
        let n = 3 + r.below(7); let gain = [1.0, 2.0, 0.5][r.below(3)];
        let schema = json!({"format":"sheaf-schema/v1","policy":{"tau":1e-9},"labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":1.0,"gv":gain}]}}});
        let s = load(&schema.to_string()).unwrap();
        // consistent graphs: a path v0 → v1 → … with x_{i+1} = x_i / gain, so every row holds exactly (in binary floats for these gains)
        let mut lines = vec![]; let mut x = 1.0 + r.below(8) as f64;
        for i in 0..n { let p = if consistent || r.below(2) == 0 { json!({"x": x}) } else { json!({"x": x + 1.0}) }; lines.push(node(&format!("v{i}"), &["N"], p)); x /= gain; }
        for i in 0..n - 1 { lines.push(rel(&format!("e{i}"), "T", &format!("v{i}"), &format!("v{}", i + 1))); }
        let g = ingest(&lines.join("\n")).unwrap();
        let a = audit(&g, &s, "x").unwrap(); let d = direct_discord(&g, &s);
        let oracle: Vec<String> = d.iter().filter(|(_, &v)| v > 1e-9).map(|(k, _)| k.clone()).collect();
        let mut got: Vec<String> = a.flags.iter().map(|f| f.rel.clone()).collect(); got.sort();
        assert_eq!(got, oracle, "case {case}");
        if consistent { assert!(a.flags.is_empty(), "G3 case {case}"); assert!(a.summary.energy <= 1e-18); }
    }
}
#[test]
fn audit_is_deterministic() {
    let (g, s, st) = loan();
    let a = serde_json::to_string(&audit(&g, &s, &st).unwrap()).unwrap();
    let b = serde_json::to_string(&audit(&g, &s, &st).unwrap()).unwrap();
    assert_eq!(sheaf_graph::sha256_hex(a.as_bytes()), sheaf_graph::sha256_hex(b.as_bytes()));
}

// ---------- 1.7 gate ----------
#[test]
fn gate_laws_on_loan_deltas() {
    let (g, s, st) = loan();
    let d = |f: &str| parse_lines(&fixture(f)).unwrap();
    let empty = sheaf_graph::gate::gate(&g, &sheaf_graph::graph::Graph::default(), &s, &st).unwrap();
    assert_eq!(empty.decision, "ADMIT", "Γ1"); assert!(empty.witnesses.is_empty());
    assert_eq!(sheaf_graph::gate::gate(&g, &d("delta-good.jsonl"), &s, &st).unwrap().decision, "ADMIT");
    let bad = sheaf_graph::gate::gate(&g, &d("delta-bad.jsonl"), &s, &st).unwrap();
    assert_eq!(bad.decision, "REJECT");
    assert_eq!(bad.witnesses.iter().map(|w| w.rel.as_str()).collect::<Vec<_>>(), ["r-95"], "Γ3 names the witness");
    let fix = sheaf_graph::gate::gate(&g, &d("delta-fix.jsonl"), &s, &st).unwrap();
    assert_eq!(fix.decision, "ADMIT"); assert!(fix.energy_delta < 0.0, "fixing the stale policy citation lowers the energy");
}

// ---------- 1.10 drift, G5 ----------
#[test]
fn drift_matches_direct_oracle_and_g5() {
    let sf = sheaf_graph::skillsheaf::load_skills(&fixture("skills.json")).unwrap();
    let get = |n: &str| sf.skills.iter().find(|s| s.name == n).unwrap().clone();
    let c = sheaf_graph::operad::compose(&get("loan_approval"), "risk_model", &get("risk_pipeline")).unwrap();
    let run = |f: &str| serde_json::from_str::<sheaf_graph::skillsheaf::Run>(&fixture(f)).unwrap();
    let ok = sheaf_graph::skillsheaf::drift(&c, &sf.types, &run("run-faithful.json"), 1e-6).unwrap();
    assert_eq!(ok.verdict, "faithful"); assert_eq!(ok.energy, 0.0); // D1 / G5: the glued run of a composite is faithful
    let bad = sheaf_graph::skillsheaf::drift(&c, &sf.types, &run("run-drift.json"), 1e-6).unwrap();
    assert_eq!(bad.verdict, "drift");
    // D2 oracle: wires whose two recorded ends encode differently
    let r = run("run-drift.json"); let enc = |ty: &str, v: &serde_json::Value| match encode(sf.types.get(ty).unwrap(), Some(v)) { Enc::Value(x) => x, _ => panic!() };
    let mut oracle = vec![];
    for w in &c.wires { let (a, b) = (format!("src:{}", w.from), format!("tgt:{}", w.to));
        if let (Some(x), Some(y), Some(ty)) = (r.values.get(&a), r.values.get(&b), c.source_ty(&w.from)) {
            if sf.types.get(ty).is_some() && enc(ty, x) != enc(ty, y) { oracle.push((w.from.clone(), w.to.clone())); } } }
    let got: Vec<(String, String)> = bad.drift.iter().filter(|d| d.kind == "observed").map(|d| (d.from.clone(), d.to.clone())).collect();
    assert_eq!(got, oracle);
    assert_eq!(got, [("risk_model/tierize.tier".to_string(), "decide.tier".to_string())]);
    assert_eq!(bad.filled.get("tgt:report.decision"), Some(&1.0), "D3: the unlogged report input is filled from decide.decision");
}

// ---------- 1.11 emit, G4 ----------
#[test]
fn cypher_escapes_hostile_keys_and_never_deletes() {
    use sheaf_graph::cypher::{ident, lit};
    assert_eq!(ident("a`b"), "`a``b`");
    assert_eq!(lit(&json!("x\"}) DETACH DELETE n //")), "\"x\\\"}) DETACH DELETE n //\"");
    assert_eq!(lit(&json!({"k`": [1.5, true, null]})), "{`k```: [1.5, true, null]}");
    let (g, s, st) = loan(); let a = audit(&g, &s, &st).unwrap();
    let w = sheaf_graph::cypher::writeback(&a, "run\"1");
    let code: String = w.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for bad in ["DELETE", "DETACH", "REMOVE", "DROP"] { assert!(!code.to_uppercase().contains(bad), "{bad} in writeback"); }
    assert!(code.contains("\"run\\\"1\""), "run id is a literal, not spliced");
}
#[test]
fn fence_no_network_code() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for e in std::fs::read_dir(dir).unwrap() { let p = e.unwrap().path(); let t = std::fs::read_to_string(&p).unwrap();
        for bad in ["std::net", "TcpStream", "reqwest", "hyper", "neo4rs"] { assert!(!t.contains(bad), "{bad} in {}", p.display()); } }
}

#[test]
fn cypher_literals_keep_integer_and_float_types() {
    use sheaf_graph::cypher::lit;
    assert_eq!(lit(&json!(60000)), "60000");
    assert_eq!(lit(&json!(0.6)), "0.6");
    assert_eq!(lit(&json!(1.0)), "1.0");
    assert_eq!(lit(&json!(1e-7)), "1e-7");
    assert_eq!(lit(&json!(-3)), "-3");
}
