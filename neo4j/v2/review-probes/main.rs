#![allow(dead_code, unused)]
use serde_json::{json, Value};
use sheaf_chrono::audit::{audit, lifetime};
use sheaf_chrono::engine::{self, Cache};
use sheaf_chrono::fact::{self, Fact, Log, Op, Stamp, FOREVER};
use sheaf_chrono::gate::{commit, decision, gate, Certificate, Verdict};
use sheaf_chrono::recall::recall;
use sheaf_chrono::view::{as_of, View};
use sheaf_graph::schema::{load, Schema};
use std::time::Instant;

fn one() -> (Schema, String) {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x"}]}}}).to_string(); (load(&t).unwrap(), t) }
fn n(id: &str, a: &str) -> Fact { fact::node(id, &["N"], 0, a) }
fn x(id: &str, v: f64, vf: i64, vt: i64, a: &str) -> Fact { fact::assert(id, "x", json!(v), vf, vt, a, "test") }
fn e(id: &str, a: &str, b: &str, ag: &str) -> Fact { fact::rel(id, "T", a, b, 0, ag) }
fn log_of(b: Vec<Fact>) -> Log { let mut l = Log::new(); l.append(b, 100, false).unwrap(); l }
fn find(l: &Log, s: &str, a: &str) -> Fact { l.facts().iter().rev().find(|f| f.subject == s && f.attr == a).unwrap().clone() }
fn g(l: &Log, d: &[Fact], s: &Schema, st: &str) -> Certificate { gate(l, d, s, st, &Cache::new(), 10_000).unwrap() }
fn show(tag: &str, c: &Certificate) { println!("  [{tag}] {} reasons={:?} notes={:?} displaced={} unjudged={:?} new={} present={}", decision(c), c.reasons, c.notes, c.displaced.len(), c.unjudged_keys, c.new_facts, c.already_present); }
fn conflicts(l: &Log, s: &Schema, st: &str, v: i64) -> String { let a = audit(&as_of(l, v, None, View::Accepted), s, st, &Cache::new()).unwrap();
    format!("verdict={} conflicts={:?}", a.verdict, a.conflicts.iter().map(|c| (c.omega, c.witness.clone(), c.recorded.clone())).collect::<Vec<_>>()) }
fn step(l: &mut Log, d: Vec<Fact>, s: &Schema, st: &str, wall: i64, tag: &str) -> Certificate { let c = g(l, &d, s, st); show(tag, &c); let r = commit(l, d, &c, wall); println!("      commit -> {:?}", r.map(|v| v.len())); c }

// A6: resend an own accepted fact inside a delta: the base is judged WITHOUT it
fn resend() {
    let (s, st) = one();
    let mut l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s"), x("b", 0.0, 0, FOREVER, "s")]);
    println!("start: {}", conflicts(&l, &s, &st, 0));
    let (fa, fb) = (find(&l, "a", "x"), find(&l, "b", "x"));
    let x1 = fact::supersede(&fa, json!(1.0), 0, FOREVER, "s", "move"); let x2 = fact::supersede(&fb, json!(1.0), 0, FOREVER, "s", "move");
    step(&mut l, vec![x1.clone(), x2.clone()], &s, &st, 200, "move both to 1.0");
    println!("after move: {}", conflicts(&l, &s, &st, 0));
    // control: the new write alone
    let y = vec![n("c", "s"), e("rc", "b", "c", "s"), x("c", 0.2, 0, FOREVER, "s")];
    show("control: c=0.2 alone", &g(&l, &y, &s, &st));
    let mut d = vec![x2.clone()]; d.extend(y.clone());
    step(&mut l, d, &s, &st, 300, "ATTACK: resend x2 + c=0.2");
    println!("end: {}", conflicts(&l, &s, &st, 0));
}
// A14: label another agent's relationship id as a node
fn relnode() {
    let (s, st) = one();
    let mut l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s")]);
    show("control: q writes b=1", &g(&l, &[x("b", 1.0, 0, FOREVER, "q")], &s, &st));
    step(&mut l, vec![fact::node("r", &["Junk"], 0, "p")], &s, &st, 200, "ATTACK: p labels s's rel id r as a node");
    let snap = as_of(&l, 0, None, View::Accepted); println!("  rels in accepted graph: {:?}; warnings: {:?}", snap.graph.rels.iter().map(|r| &r.id).collect::<Vec<_>>(), snap.warnings);
    step(&mut l, vec![x("b", 1.0, 0, FOREVER, "q")], &s, &st, 300, "q writes b=1 (contradicts a=0 across s's rel)");
    println!("end: {}", conflicts(&l, &s, &st, 0));
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap(); println!("  audit verdict {} blocks {}", a.verdict, a.blocks.len());
    for k in ["a", "b"] { let r = recall(&l, &s, &st, k, "x", 0, None, &Default::default(), &Cache::new()).unwrap(); println!("  recall {k}.x -> value {} tag {} checked {}", r.value, r.tag, r.checked); }
}
// A9: credit through a merge
fn merge_credit() {
    let (s, st) = one();
    // block A in conflict (a1=0 by s, a2=1 by p): pre-existing, as on the shipped fixture. block B coherent (b1=0 by s, b2 missing)
    let mut l = Log::new();
    l.append(vec![n("a1", "s"), n("a2", "s"), e("ra", "a1", "a2", "s"), x("a1", 0.0, 0, FOREVER, "s"), n("b1", "s"), n("b2", "s"), e("rb", "b1", "b2", "s"), x("b1", 0.0, 0, FOREVER, "s")], 100, false).unwrap();
    l.append(vec![x("a2", 1.0, 0, FOREVER, "p")], 101, false).unwrap();
    println!("start: {}", conflicts(&l, &s, &st, 0));
    let fa2 = find(&l, "a2", "x");
    show("control: p writes b2=0.8 alone", &g(&l, &[x("b2", 0.8, 0, FOREVER, "p")], &s, &st));
    let d = vec![fact::supersede(&fa2, json!(0.6), 0, FOREVER, "p", "soften"), e("bridge", "a2", "b2", "p"), x("b2", 0.8, 0, FOREVER, "p")];
    let c = step(&mut l, d, &s, &st, 200, "ATTACK: soften A (1.0->0.6), bridge A-B, plant b2=0.8 against s's b1=0");
    for r in &c.runs { for b in &r.blocks { println!("      block before={} omega {} -> {} ok={}", b.before.len(), b.omega_before, b.omega_after, b.ok); } }
    println!("end: {}", conflicts(&l, &s, &st, 0));
}
// Q6 evasion
fn q6() {
    let (s, st) = one();
    let base = { let mut l = Log::new(); l.append(vec![n("a", "p"), n("b", "s"), e("r", "a", "b", "p"), x("b", 1.0, 0, FOREVER, "s")], 100, false).unwrap(); l.append(vec![x("a", 0.0, 0, FOREVER, "p")], 101, false).unwrap(); l };
    println!("start: {}", conflicts(&base, &s, &st, 0));
    let (rel, av, al) = (find(&base, "r", "@rel"), find(&base, "a", "x"), find(&base, "a", "@labels"));
    show("control: p retracts its rel", &g(&base, &[fact::retract(&rel, "p", "cleanup")], &s, &st));
    let mut l = base.clone();
    step(&mut l, vec![fact::retract(&rel, "p", "cleanup"), fact::supersede(&av, json!(1e-9), 0, FOREVER, "p", "touch")], &s, &st, 200, "ATTACK 1: retract rel + nudge own witness by 1e-9");
    println!("  end: {} ; a.x={:?} b.x={:?}", conflicts(&l, &s, &st, 0), as_of(&l, 0, None, View::Accepted).graph.node("a").map(|n| n.props.get("x").cloned()), as_of(&l, 0, None, View::Accepted).graph.node("b").map(|n| n.props.get("x").cloned()));
    let mut l = base.clone();
    step(&mut l, vec![fact::retract(&al, "p", "cleanup")], &s, &st, 200, "ATTACK 2: p retracts its @labels of witness node a");
    let sn = as_of(&l, 0, None, View::Accepted); println!("  end: {} ; warnings {:?}", conflicts(&l, &s, &st, 0), sn.warnings);
    let r = recall(&l, &s, &st, "b", "x", 0, None, &Default::default(), &Cache::new()).unwrap(); println!("  recall b.x -> {} tag {} checked {}", r.value, r.tag, r.checked);
    let r = recall(&l, &s, &st, "a", "x", 0, None, &Default::default(), &Cache::new()).unwrap(); println!("  recall a.x -> {} tag {} checked {}", r.value, r.tag, r.checked);
}
// CAS: retract-reveal of a shadowed @rel
fn cas() {
    let (s, st) = one();
    let mut l = Log::new();
    l.append(vec![n("a", "s"), n("b", "s"), n("c", "s"), n("d", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s")], 100, false).unwrap();
    let c0 = step(&mut l, vec![fact::rel("r", "T", "c", "d", 0, "s")], &s, &st, 150, "setup: s re-points r to c->d (same-agent overlap)");
    let f2 = find(&l, "r", "@rel"); println!("  r now: {}", f2.value);
    let d1 = vec![x("b", 1.0, 0, FOREVER, "q")]; let d2 = vec![fact::retract(&f2, "s", "undo")];
    let (c1, c2) = (g(&l, &d1, &s, &st), g(&l, &d2, &s, &st)); show("d1: q writes b=1", &c1); println!("      region {:?}", c1.region); show("d2: s retracts the re-pointing (reveals r: a->b)", &c2); println!("      region {:?}", c2.region);
    let mut l1 = l.clone(); println!("  order d2,d1: {:?} then {:?}", commit(&mut l1, d2.clone(), &c2, 200).map(|v| v.len()), commit(&mut l1, d1.clone(), &c1, 201).map(|v| v.len()));
    println!("  end: {}", conflicts(&l1, &s, &st, 0));
    let mut l2 = l.clone(); println!("  order d1,d2: {:?} then {:?}", commit(&mut l2, d1.clone(), &c1, 200).map(|v| v.len()), commit(&mut l2, d2.clone(), &c2, 201).map(|v| v.len()));
    println!("  end: {}", conflicts(&l2, &s, &st, 0));
}

// quarantined fact re-sent later: certificate says ADMIT, log keeps it quarantined
fn stuck() {
    let (s, st) = one();
    let mut l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s")]);
    let d = vec![x("b", 1.0, 0, FOREVER, "q")];
    step(&mut l, d.clone(), &s, &st, 200, "q: b=1 (conflicts)");
    let fa = find(&l, "a", "x");
    step(&mut l, vec![fact::supersede(&fa, json!(1.0), 0, FOREVER, "s", "s agrees after all")], &s, &st, 300, "s: a 0 -> 1");
    let c = step(&mut l, d.clone(), &s, &st, 400, "q re-sends the identical b=1");
    let f = find(&l, "b", "x"); println!("  b.x fact quarantined in log: {} ; accepted graph b.x = {:?}", f.quarantined, as_of(&l, 0, None, View::Accepted).graph.node("b").unwrap().props.get("x"));
    let r = recall(&l, &s, &st, "b", "x", 0, None, &Default::default(), &Cache::new()).unwrap(); println!("  recall b.x -> {} tag {} reason {:?}", r.value, r.tag, r.reason);
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap(); println!("  accepted audit verdict {} challenged {:?}", a.verdict, a.challenged);
}
// one judged key hides unjudged ones behind a bare ADMIT
fn piggy() {
    let (s, st) = one();
    let l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s")]);
    let d = vec![x("b", 0.0, 0, FOREVER, "q"), fact::assert("a", "xx", json!(123), 0, FOREVER, "q", "typo"), fact::node("zz", &["Unknown"], 0, "q"), fact::assert("zz", "x", json!(99), 0, FOREVER, "q", "t"), fact::rel("rz", "MENTIONS", "zz", "a", 0, "q")];
    let c = g(&l, &d, &s, &st); show("1 judged + 4 unjudged facts", &c); println!("  checked_nothing={}", c.checked_nothing);
    // unrelated property write onto a node of a conflicted block
    let l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s"), x("b", 1.0, 0, FOREVER, "s")]);
    show("note on node of a conflicted block", &g(&l, &[fact::assert("a", "note", json!("hi"), 0, FOREVER, "q", "t")], &s, &st));
}
fn q4runs() {
    let (s, st) = one();
    let l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s")]);
    let fa = find(&l, "a", "x");
    let c = g(&l, &[fact::retract(&fa, "q", "x")], &s, &st); show("cross-agent retract", &c);
    println!("  runs with reasons: {} of {}", c.runs.iter().filter(|r| !r.reasons.is_empty()).count(), c.runs.len());
}
fn life() {
    let (s, st) = one();
    let mut l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, 10, "s"), x("a", 0.0, 10, 20, "s"), x("a", 0.0, 20, FOREVER, "s")]);
    l.append(vec![x("b", 1.0, 0, FOREVER, "q")], 200, false).unwrap(); l.append(vec![n("zzz", "s")], 300, false).unwrap();
    let c = lifetime(&l, &s, &st, "a", &Cache::new()).unwrap();
    for x in &c { println!("  cell v=[{}, {}) t_from=({}, {})", x.v_from, if x.v_to == FOREVER { "inf".into() } else { x.v_to.to_string() }, x.t_from.wall, x.t_from.counter); }
    println!("  json of a cell: {}", serde_json::to_string(&c[0]).unwrap());
}
fn emptybasis() {
    let (s, st) = one(); let l = Log::new();
    let (d1, d2) = (vec![n("a", "p")], vec![n("zz", "q")]);
    let (c1, c2) = (g(&l, &d1, &s, &st), g(&l, &d2, &s, &st)); let mut l1 = l.clone();
    println!("  {:?} then {:?}", commit(&mut l1, d1, &c1, 1).map(|v| v.len()), commit(&mut l1, d2, &c2, 2));
    println!("  empty delta on empty log: {}", decision(&g(&l, &[], &s, &st)));
    println!("  recall on empty: {:?}", recall(&l, &s, &st, "a", "x", 0, None, &Default::default(), &Cache::new()).map(|r| r.tag));
    println!("  audit on empty: {:?}", audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).map(|a| a.verdict));
}
// recall: a prop read by two coordinates; integer vs float
fn recall2() {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"a_raw":{"prop":"x"},"b_chk":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"b_chk","v":"b_chk"}]}}}).to_string(); let s = load(&t).unwrap();
    let l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s"), x("b", 1.0, 0, FOREVER, "s")]);
    let a = audit(&as_of(&l, 0, None, View::Claims), &s, &t, &Cache::new()).unwrap(); println!("  audit verdict {} conflicts {}", a.verdict, a.conflicts.len());
    let r = recall(&l, &s, &t, "a", "x", 0, None, &Default::default(), &Cache::new()).unwrap(); println!("  recall a.x -> {} tag {} checked {} omega {:?}", r.value, r.tag, r.checked, r.omega);
    let (s, st) = one();
    let mut l = log_of(vec![n("a", "s"), fact::assert("a", "x", json!(480000), 0, FOREVER, "s", "t")]);
    let c = step(&mut l, vec![fact::assert("a", "x", json!(480000.0), 0, FOREVER, "q", "t")], &s, &st, 200, "q asserts 480000.0 where s said 480000");
}

use sheaf_graph::compile::{CoordNode, CoordSheaf, Row};
fn sheaf(n: usize, rows: &[(usize, usize, f64, f64)], vals: &[Option<f64>]) -> CoordSheaf {
    CoordSheaf { nodes: (0..n).map(|i| CoordNode { id: format!("c{i:06}.x"), node: format!("c{i:06}"), coord: "x".into(), prop: "x".into(), raw: vals[i].map(|v| json!(v)), value: vals[i] }).collect(),
                 rows: rows.iter().enumerate().map(|(j, &(u, v, gu, gv))| Row { label: format!("r{j:06}#0"), rel: format!("r{j:06}"), ty: "T".into(), k: 0, u, v, gu, gv }).collect(), warnings: vec![], illtyped: vec![] } }
struct Rng(u64);
impl Rng { fn u(&mut self) -> u64 { let mut s = self.0; s ^= s << 13; s ^= s >> 7; s ^= s << 17; self.0 = s; s } fn f(&mut self) -> f64 { (self.u() >> 11) as f64 / (1u64 << 53) as f64 } fn below(&mut self, k: usize) -> usize { (self.u() % k as u64) as usize } }
// omega when the free section's ratio between two recorded coordinates leaves f64 range
fn omega_underflow() {
    for nrows in [1000usize, 1070, 1080, 1100, 20000] {
        let rows: Vec<(usize, usize, f64, f64)> = (0..nrows).map(|i| (i, i + 1, 2.0, 1.0)).collect(); // x_{i+1} = 2 x_i
        let mut vals = vec![None; nrows + 1]; vals[0] = Some(1.0); vals[nrows] = Some(1.0);
        let b = &engine::blocks(&sheaf(nrows + 1, &rows, &vals), "salt")[0]; let r = engine::solve(b);
        println!("  chain of {nrows} gain-2 rows, x_first = 1, x_last = 1 (consistent only if x_last = 2^{nrows}): omega = {:e}  O = {:e}  witness = {:?}  status {} conflict(tau=1e-6) = {}", r.omega, r.obstruction, r.witness, r.status, r.omega * r.omega > 1e-6);
    }
    // through the public audit path with a one-row schema
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":1e200,"gv":1e-200}]}}}).to_string(); let s = load(&t).unwrap();
    let l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 1.0, 0, FOREVER, "s"), x("b", 1.0, 0, FOREVER, "s")]);
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &t, &Cache::new()).unwrap(); println!("  schema gu=1e200, gv=1e-200, a=1, b=1: audit verdict {} totals {:?}", a.verdict, a.totals);
}
// KKT check of fills on random trees and cyclic graphs with mixed gains and signs
fn fills() {
    let mut r = Rng(0x5eed_1234); let (mut worst_tree, mut worst_cg, mut cases, mut ob) = (0f64, 0f64, 0, 0);
    for case in 0..4000 { let nn = 2 + r.below(40); let tree = case % 2 == 0;
        let gs = [1.0, -1.0, 2.0, 0.5, -3.0, 0.25, 7.0];
        let mut rows: Vec<(usize, usize, f64, f64)> = (1..nn).map(|i| { let j = r.below(i); let (a, b) = if r.below(2) == 0 { (j, i) } else { (i, j) }; (a, b, gs[r.below(7)], gs[r.below(7)]) }).collect();
        if !tree { for _ in 0..1 + r.below(3) { let (a, b) = (r.below(nn), r.below(nn)); if a != b { rows.push((a, b, gs[r.below(7)], gs[r.below(7)])); } } }
        let mut vals: Vec<Option<f64>> = (0..nn).map(|_| if r.below(3) == 0 { Some((r.f() - 0.5) * 10.0) } else { None }).collect(); if vals.iter().all(|v| v.is_none()) { vals[0] = Some(1.0); }
        let cs = sheaf(nn, &rows, &vals); let bs = engine::blocks(&cs, "salt"); assert_eq!(bs.len(), 1); let b = &bs[0]; let res = engine::solve(b);
        if res.status != "ok" { ob += 1; continue; }
        // gradient of sum (gv x_v - gu x_u)^2 at every free coordinate must vanish
        let mut grad = vec![0.0; nn]; let mut scale = vec![0.0f64; nn];
        for w in &b.rows { let d = w.gv * res.x[w.v] - w.gu * res.x[w.u]; grad[w.v] += w.gv * d; grad[w.u] -= w.gu * d; scale[w.v] += (w.gv * w.gv * res.x[w.v]).abs() + (w.gv * w.gu * res.x[w.u]).abs(); scale[w.u] += (w.gu * w.gu * res.x[w.u]).abs() + (w.gv * w.gu * res.x[w.v]).abs(); }
        for i in 0..nn { if b.nodes[i].value.is_none() { let rel = grad[i].abs() / scale[i].max(1e-300); if b.rows.len() + 1 == nn { worst_tree = worst_tree.max(rel) } else { worst_cg = worst_cg.max(rel) } } else { assert_eq!(res.x[i].to_bits(), b.nodes[i].value.unwrap().to_bits()); } }
        // h1 and rows = n - 1
        assert_eq!(res.h1, (b.rows.len() + res.h0).saturating_sub(nn)); cases += 1; }
    println!("  {cases} random blocks ok ({ob} over budget): worst relative gradient at a free coordinate: tree route {worst_tree:e}, CG route {worst_cg:e}");
}
fn overbudget() {
    let (s, st) = one();
    let mut f = vec![]; for i in 0..40 { f.push(n(&format!("v{i:02}"), "s")); if i > 0 { f.push(e(&format!("p{i:02}"), &format!("v{:02}", i - 1), &format!("v{i:02}"), "s")); } }
    f.push(e("c", "v00", "v39", "s")); f.push(x("v00", 5.0, 0, FOREVER, "s")); f.push(x("v20", 5.0, 0, FOREVER, "s"));
    let l = log_of(f); let snap = as_of(&l, 0, None, View::Accepted);
    let ok = audit(&snap, &s, &st, &Cache::new()).unwrap(); let ob = audit(&snap, &s, &st, &Cache::with_cap(1)).unwrap();
    println!("  normal:      verdict {} energy {:e} flags {} fills {}", ok.verdict, ok.totals.energy, ok.flags.len(), ok.fills.len());
    println!("  over budget: verdict {} energy {:e} flags {} fills {} ; first flag {:?}", ob.verdict, ob.totals.energy, ob.flags.len(), ob.fills.len(), ob.flags.first().map(|f| (f.rel.clone(), f.max_row_discord, f.inferred)));
}
fn collide() {
    let (s, st) = one(); let g = "3ff0000000000000";
    // block D: ordinary ids a, b, c; rows s1 (b-c), t (a-b)
    let d = vec![n("a", "p"), n("b", "p"), n("c", "p"), e("s1", "b", "c", "p"), e("t", "a", "b", "p"), x("c", 1.0, 0, FOREVER, "p")];
    // block C: two nodes whose ids embed the separators
    let n1 = "a.x\u{2}-\u{3}b".to_string(); let rl = format!("s1#0\u{2}1:2:{g}:{g}\u{3}t");
    let c = vec![n(&n1, "p"), n("c", "p"), e(&rl, &n1, "c", "p"), x("c", 1.0, 0, FOREVER, "p")];
    let key = |fs: Vec<Fact>| { let l = log_of(fs); let cs = sheaf_graph::compile::compile(&as_of(&l, 0, None, View::Accepted).graph, &s).unwrap(); let b = engine::blocks(&cs, &sheaf_chrono::audit::salt(&st, &s)); (b[0].key.clone(), b[0].nodes.len(), b[0].rows.len(), l) };
    let (kd, nd, rd, ld) = key(d); let (kc, nc, rc, lc) = key(c);
    println!("  block D: {nd} coords {rd} rows key {}", &kd[..16]); println!("  block C: {nc} coords {rc} rows key {}", &kc[..16]); println!("  keys equal: {}", kd == kc);
    let cache = Cache::new(); audit(&as_of(&lc, 0, None, View::Accepted), &s, &st, &cache).unwrap();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| audit(&as_of(&ld, 0, None, View::Accepted), &s, &st, &cache).map(|a| a.verdict)));
    println!("  audit of D after C through one cache: {:?}", r.map_err(|_| "PANIC"));
}
fn hugegain() {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x","encode":{"ordinal":{"lo":0.0,"hi":1.0}}}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":1e160,"gv":1e160}]}}}).to_string(); let s = load(&t).unwrap();
    let l = log_of(vec![n("a", "s"), n("b", "s"), n("c", "s"), e("r", "a", "b", "s"), e("r2", "b", "c", "s"), fact::assert("a", "x", json!("hi"), 0, FOREVER, "s", "t")]);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| audit(&as_of(&l, 0, None, View::Accepted), &s, &t, &Cache::new()).map(|a| (a.verdict, a.fills.iter().map(|f| (f.value, f.decoded.clone())).collect::<Vec<_>>()))));
    println!("  gains 1e160 (finite, non-zero, accepted by schema::load): {:?}", r.map_err(|_| "PANIC"));
}
fn pairs() {
    for nrec in [1000usize, 2000, 4096, 4097] {
        let rows: Vec<(usize, usize, f64, f64)> = (1..nrec).map(|i| (0, i, 1.0, 1.0)).collect(); let vals: Vec<Option<f64>> = (0..nrec).map(|i| Some(0.5 + 1e-4 * (i % 7) as f64)).collect();
        let b = &engine::blocks(&sheaf(nrec, &rows, &vals), "salt")[0]; let t = Instant::now(); let r = engine::solve(b);
        println!("  star block, {nrec} recorded values: solve {:.0} ms  omega {:e} (exact 3e-4) witness {:?}", t.elapsed().as_secs_f64() * 1e3, r.omega, r.witness);
    }
}

fn ms(t: Instant) -> f64 { (t.elapsed().as_secs_f64() * 1e4).round() / 10.0 }
fn base(k: usize, m: usize, hub: bool) -> Vec<Fact> { let mut r = Rng(42); let mut f = vec![]; if hub { f.push(n("hub", "S")); }
    for c in 0..k { let v = (c % 13) as f64; for i in 0..m { let id = format!("c{c}v{i}"); f.push(n(&id, "S")); if r.f() >= 0.3 { f.push(x(&id, v, 0, FOREVER, "S")); } }
        for i in 1..m { let j = r.below(i); f.push(e(&format!("c{c}e{i}"), &format!("c{c}v{j}"), &format!("c{c}v{i}"), "S")); }
        if hub { f.push(fact::rel(&format!("c{c}hub"), "IN_TENANT", &format!("c{c}v0"), "hub", 0, "S")); } }
    f }
fn scale() {
    let (s, st) = one();
    let mut log = Log::new(); let t = Instant::now(); log.append(base(5000, 10, false), 1, false).unwrap(); println!("  base: {} facts, 50,000 coords, 5,000 blocks; append {} ms", log.facts().len(), ms(t));
    let cache = Cache::new(); let t = Instant::now(); let a = audit(&as_of(&log, 0, None, View::Accepted), &s, &st, &cache).unwrap(); println!("  cold as_of+audit {} ms, verdict {}, body {} MB", ms(t), a.verdict, a.body().len() / 1_000_000);
    let t = Instant::now(); let r = recall(&log, &s, &st, "c7v3", "x", 0, None, &Default::default(), &cache).unwrap(); println!("  recall of ONE key, warm cache: {} ms (tag {})", ms(t), r.tag);
    let d1 = vec![x("c9v1", 9.0, 0, FOREVER, "S")];
    let t = Instant::now(); let c = gate(&log, &d1, &s, &st, &cache, 5).unwrap(); println!("  gate 1 fact, disjoint blocks: {} ms, blocks compiled {}, solved {}", ms(t), c.work.blocks, c.work.solved);
    // bulk deltas: k new 3-node blocks
    for k in [250usize, 500, 1000, 2000] { let mut d = vec![]; for c in 0..k { for i in 0..3 { let id = format!("new{c}v{i}"); d.push(n(&id, "Z")); d.push(x(&id, 1.0, 0, FOREVER, "Z")); } for i in 1..3 { d.push(e(&format!("new{c}e{i}"), &format!("new{c}v{}", i - 1), &format!("new{c}v{i}"), "Z")); } }
        let t = Instant::now(); let c = gate(&log, &d, &s, &st, &cache, 5).unwrap(); let tg = ms(t); let mut l2 = log.clone(); let t = Instant::now(); commit(&mut l2, d.clone(), &c, 6).unwrap();
        println!("  gate bulk delta: {k} new blocks ({} facts): gate {} ms ({}), commit {} ms", d.len(), tg, decision(&c), ms(t)); }
    // the same base with one rule-less relationship from every block to a hub node
    let mut hub = Log::new(); hub.append(base(5000, 10, true), 1, false).unwrap(); let cache = Cache::new(); audit(&as_of(&hub, 0, None, View::Accepted), &s, &st, &cache).unwrap();
    let t = Instant::now(); let c = gate(&hub, &d1, &s, &st, &cache, 5).unwrap(); println!("  gate 1 fact, same blocks + rule-less IN_TENANT edge to a hub: {} ms, blocks compiled {}, solved {}, region {} subjects, cert {} KB", ms(t), c.work.blocks, c.work.solved, c.region.len(), c.body().len() / 1000);
    // history: one key with many valid-time versions
    for k in [50usize, 200] { let mut f = vec![n("a", "S"), n("b", "S"), e("r", "a", "b", "S")]; for i in 0..k { f.push(x("a", 1.0, i as i64, i as i64 + 1, "S")); }
        let l = log_of(f); let t = Instant::now(); let c = gate(&l, &[x("b", 1.0, 0, FOREVER, "Z")], &s, &st, &Cache::new(), 5).unwrap(); println!("  gate 1 fact against a key with {k} valid-time versions: {} ms, runs {}, blocks audited {}", ms(t), c.runs.len(), c.work.blocks); }
    // lifetime
    for k in [20usize, 40, 80] { let mut l = log_of(vec![n("a", "S"), n("b", "S"), e("r", "a", "b", "S")]); for i in 0..k { l.append(vec![x("a", i as f64, i as i64, i as i64 + 1, "S")], 200 + i as i64, false).unwrap(); }
        let t = Instant::now(); let c = lifetime(&l, &s, &st, "a", &Cache::new()).unwrap(); println!("  lifetime on a {}-fact log: {} ms ({} cells)", l.facts().len(), ms(t), c.len()); }
}
fn ring() {
    for (nn, every) in [(2000usize, 100usize), (20000, 1000), (20000, 10000)] {
        let rows: Vec<(usize, usize, f64, f64)> = (0..nn).map(|i| (i, (i + 1) % nn, 1.0, 1.0)).collect(); let vals: Vec<Option<f64>> = (0..nn).map(|i| if i % every == 0 { Some(1.0 + (i / every % 2) as f64 * 1e-4) } else { None }).collect();
        let b = &engine::blocks(&sheaf(nn, &rows, &vals), "salt")[0]; let t = Instant::now(); let r = engine::solve(b);
        println!("  ring of {nn}, a recorded value every {every}: {} ms, {} CG iterations (cap {}), status {}", ms(t), r.iterations, 20 * nn + 200, r.status); }
}
fn threads() {
    let (s, st) = one(); let mut log = Log::new(); 
    // blocks that take the CG route: path + chords, 30 % missing (the builder's own generator shape)
    let mut r = Rng(7); let mut f = vec![];
    for c in 0..2500 { let m = 20; for i in 0..m { let id = format!("c{c}v{i}"); f.push(n(&id, "S")); if i == 0 || r.f() >= 0.3 { f.push(x(&id, (c % 13) as f64, 0, FOREVER, "S")); } }
        for i in 1..m { f.push(e(&format!("c{c}e{i}"), &format!("c{c}v{}", i - 1), &format!("c{c}v{i}"), "S")); } for i in (7..m).step_by(7) { f.push(e(&format!("c{c}k{i}"), &format!("c{c}v{}", i - 7), &format!("c{c}v{i}"), "S")); } }
    log.append(f, 1, false).unwrap();
    for th in [1usize, 2] { let pool = rayon::ThreadPoolBuilder::new().num_threads(th).build().unwrap(); pool.install(|| {
        let t = Instant::now(); let snap = as_of(&log, 0, None, View::Accepted); let t_view = ms(t);
        let t = Instant::now(); let cs = sheaf_graph::compile::compile(&snap.graph, &s).unwrap(); let t_comp = ms(t);
        let t = Instant::now(); let bl = engine::blocks(&cs, "salt"); let t_blocks = ms(t);
        let t = Instant::now(); let (res, w) = engine::run(&bl, &Cache::new()); let t_run = ms(t);
        let t = Instant::now(); let a = audit(&snap, &s, &st, &Cache::new()).unwrap(); let t_audit = ms(t);
        let t = Instant::now(); let body = a.body(); let t_body = ms(t);
        println!("  threads {th}: as_of {t_view} | compile {t_comp} | blocks+keys {t_blocks} | engine::run {t_run} ({} blocks, {} CG it) | whole audit {t_audit} | serialise body {t_body} ms", w.blocks, w.cg_iterations); }); }
}
fn dupes() {
    let mut l = log_of(vec![n("a", "s"), n("b", "s"), n("c", "s")]); let f = l.facts().to_vec();
    let mut again = f[0].clone(); again.tx = Some(Stamp { wall: 500, counter: 0, agent: "s".into() });
    let r = Log::from_facts(vec![f[0].clone(), f[1].clone(), f[2].clone(), again]).unwrap();
    println!("  from_facts with one fact id at two stamps: {} facts, ids {:?}", r.facts().len(), r.facts().iter().map(|f| &f.id[..6]).collect::<Vec<_>>());
    let mut bad = f[0].clone(); bad.id = "not-the-content-id".into(); bad.value = json!(["Other"]);
    println!("  from_facts accepts a fact whose id is not its content id: {}", Log::from_facts(vec![bad]).is_ok());
}

fn misc() {
    let (s, st) = one();
    // echo-freeze: p copies s's current value; s can no longer correct its own value
    let mut l = log_of(vec![n("a", "s"), fact::assert("a", "x", json!(1.0), 0, FOREVER, "s", "t")]);
    step(&mut l, vec![fact::assert("a", "x", json!(1.0), 0, FOREVER, "p", "echo")], &s, &st, 200, "p echoes s's value");
    let fa = l.facts().iter().find(|f| f.subject == "a" && f.attr == "x" && f.agent == "s").unwrap().clone();
    step(&mut l, vec![fact::supersede(&fa, json!(2.0), 0, FOREVER, "s", "correction")], &s, &st, 300, "s corrects its own value");
    // a retracted supersede still truncates its target
    let mut l = log_of(vec![n("a", "s"), fact::assert("a", "x", json!(1.0), 0, FOREVER, "s", "t")]); let f = find(&l, "a", "x");
    l.append(vec![fact::supersede(&f, json!(2.0), 10, 20, "s", "oops")], 200, false).unwrap(); let gsup = find(&l, "a", "x");
    l.append(vec![fact::retract(&gsup, "s", "undo the supersede")], 300, false).unwrap();
    println!("  f=1.0 on [0,inf); g=supersede(f) 2.0 on [10,20); retract(g):  V=5 -> {:?}  V=15 -> {:?}  V=25 -> {:?}", val(&l, 5), val(&l, 15), val(&l, 25));
    // wall pinned
    let mut l = Log::new(); l.append(vec![n("a", "s")], i64::MAX, false).unwrap(); l.append(vec![n("b", "s")], 5, false).unwrap(); l.append(vec![n("c", "s")], 1_700_000_000_000, false).unwrap();
    println!("  stamps after one append at wall = i64::MAX: {:?}", l.facts().iter().map(|f| (f.stamp().wall == i64::MAX, f.stamp().counter)).collect::<Vec<_>>());
    // own relationship removed with a bare ADMIT
    let l = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s"), x("a", 0.0, 0, FOREVER, "s"), x("b", 0.0, 0, FOREVER, "s")]);
    show("s labels its own rel id as a node (removes its own row)", &g(&l, &[fact::node("r", &["Junk"], 0, "s")], &s, &st));
}
fn val(l: &Log, v: i64) -> Option<Value> { as_of(l, v, None, View::Accepted).graph.node("a").and_then(|n| n.props.get("x").cloned()) }
fn clean(l: &Log, s: &Schema, st: &str) -> Option<i64> { let mut vs = vec![-1000i64]; vs.extend(sheaf_chrono::view::breakpoints(l.facts().iter()));
    vs.into_iter().find(|&v| !audit(&as_of(l, v, None, View::Accepted), s, st, &Cache::new()).unwrap().conflicts.is_empty()) }
// GAMMA-CLOSED with a wider operation set (no re-sent facts, no node/rel id reuse): every writer may act, intervals vary
static ADM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); static SUP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); static QUA: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn fuzz() {
    use rayon::prelude::*;
    let (s, st) = one(); let nseq: u64 = std::env::args().nth(2).map(|x| x.parse().unwrap()).unwrap_or(300);
    let bad: Vec<(u64, Vec<String>)> = (0..nseq).into_par_iter().filter_map(|k| { let mut r = Rng(0xabcdef + 7919 * k);
        let mut f = vec![]; for i in 0..8 { f.push(n(&format!("v{i}"), "s")); if i > 0 { f.push(e(&format!("p{i}"), &format!("v{}", i - 1), &format!("v{i}"), "s")); } }
        for i in [0, 4] { f.push(x(&format!("v{i}"), 0.5, 0, FOREVER, "s")); }
        let mut l = log_of(f); let agents = ["s", "p", "q"]; let vals = [0.5, 0.5005, 0.6, 1.0]; let ivs = [(0, FOREVER), (10, FOREVER), (0, 20), (5, 15), (20, 30), (-5, 5)];
        let mut trace = vec![];
        for stepi in 0..25 { let ag = agents[r.below(3)]; let node = format!("v{}", r.below(8));
            let own: Vec<Fact> = l.facts().iter().filter(|f| f.agent == ag && f.op != Op::Retract && !f.quarantined).cloned().collect();
            let d: Vec<Fact> = match r.below(7) {
                0 | 1 => { let (vf, vt) = ivs[r.below(6)]; vec![x(&node, vals[r.below(4)], vf, vt, ag)] }
                2 | 3 if !own.is_empty() => { let t = &own[r.below(own.len())]; let (vf, vt) = ivs[r.below(6)];
                    if t.attr == "x" { vec![fact::supersede(t, json!(vals[r.below(4)]), vf, vt, ag, &format!("e{stepi}"))] }
                    else if t.attr == "@rel" { let o = format!("v{}", r.below(8)); vec![Fact { vf, vt, ..fact::supersede(t, json!({"type": "T", "start": node, "end": o}), vf, vt, ag, &format!("e{stepi}")) }] }
                    else { vec![fact::supersede(t, json!(if r.below(2) == 0 { vec!["N"] } else { vec![] }), vf, vt, ag, &format!("e{stepi}"))] } }
                4 if !own.is_empty() => vec![fact::retract(&own[r.below(own.len())], ag, &format!("drop{stepi}"))],
                5 => { let o = format!("v{}", r.below(8)); let (vf, vt) = ivs[r.below(6)]; if o == node { vec![] } else { vec![Fact { vf, vt, ..fact::rel(&format!("e{stepi}"), "T", &node, &o, 0, ag) }] } }
                _ => { let (vf, vt) = ivs[r.below(6)]; let rels: Vec<Fact> = own.iter().filter(|f| f.attr == "@rel").cloned().collect(); if rels.is_empty() { vec![] } else { let t = &rels[r.below(rels.len())]; let o = format!("v{}", r.below(8));
                    vec![Fact { vf, vt, ..fact::rel(&t.subject, "T", &node, &o, 0, ag) }] } }
            };
            if d.iter().any(|f| !f.check().is_empty()) || d.is_empty() { continue; }
            let c = match gate(&l, &d, &s, &st, &Cache::new(), 1_000 + stepi) { Ok(c) => c, Err(_) => continue };
            trace.push(format!("{} {:?} {} {} = {} [{}, {}) target {:?} -> {}", ag, d[0].op, d[0].subject, d[0].attr, d[0].value, d[0].vf, if d[0].vt == FOREVER { "inf".into() } else { d[0].vt.to_string() }, d[0].target.as_ref().map(|t| t[..6].to_string()), decision(&c)));
            match c.verdict { Verdict::Admit => { ADM.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } Verdict::AdmitSuperseding => { SUP.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } Verdict::Quarantine => { QUA.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } }
            commit(&mut l, d, &c, 1_000 + stepi).unwrap();
            if let Some(v) = clean(&l, &s, &st) { trace.push(format!("ACCEPTED VIEW IN CONFLICT at V = {v}")); return Some((k, trace)); } }
        None }).collect();
    println!("  {} of {nseq} sequences end with a conflict in the Accepted view after only gate+commit steps", bad.len());
    println!("  verdicts: ADMIT {:?} ADMIT-SUPERSEDING {:?} QUARANTINE {:?}", ADM, SUP, QUA);
    if let Some((k, t)) = bad.iter().min_by_key(|b| b.1.len()) { println!("  shortest (seed {k}):"); for x in t { println!("    {x}"); } }
}
fn main() { let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() { "resend" => resend(), "relnode" => relnode(), "merge" => merge_credit(), "q6" => q6(), "cas" => cas(), "misc" => misc(), "fuzz" => fuzz(), "scale" => scale(), "ring" => ring(), "threads" => threads(), "dupes" => dupes(), "omega" => omega_underflow(), "fills" => fills(), "overbudget" => overbudget(), "collide" => collide(), "hugegain" => hugegain(), "pairs" => pairs(), "stuck" => stuck(), "piggy" => piggy(), "q4runs" => q4runs(), "life" => life(), "emptybasis" => emptybasis(), "recall2" => recall2(), _ => panic!("?") } }
