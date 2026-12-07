#![allow(dead_code)]
//! Shared fixtures and the bounded domains of SPEC §3 (D_LOG, D_SHEAF, D_GATE).
use serde_json::{json, Value};
use sheaf_chrono::fact::{self, Fact, Log, Op, Stamp, FOREVER};
use sheaf_graph::compile::{CoordNode, CoordSheaf, Row};
use sheaf_graph::schema::{load, Schema};

pub fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../neo4j/fixtures/loan")
            .join(name),
    )
    .unwrap()
}
pub fn one(gains: &[(&str, f64, f64)]) -> (Schema, String) {
    let mut r = serde_json::Map::new();
    for (t, gu, gv) in gains {
        r.insert(
            t.to_string(),
            json!({"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":gu,"gv":gv}]}),
        );
    }
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":r})
        .to_string();
    (load(&t).unwrap(), t)
}
pub fn n(id: &str, agent: &str) -> Fact {
    fact::node(id, &["N"], 0, agent)
}
pub fn x(id: &str, v: f64, vf: i64, vt: i64, agent: &str) -> Fact {
    fact::assert(id, "x", json!(v), vf, vt, agent, "test")
}
pub fn e(id: &str, a: &str, b: &str, agent: &str) -> Fact {
    fact::rel(id, "T", a, b, 0, agent)
}
pub fn log_of(batch: Vec<Fact>) -> Log {
    let mut l = Log::new();
    l.append(batch, 100, false).unwrap();
    l
}
pub fn loan() -> (Log, Schema, String) {
    let g = sheaf_graph::graph::ingest(&fixture("graph.jsonl")).unwrap();
    let st = fixture("schema.json");
    (
        log_of(sheaf_chrono::facts_from_graph(&g, "system", "import", 0)),
        load(&st).unwrap(),
        st,
    )
}
/// the loan fixture with its four planted conflicts corrected (a coherent base)
pub fn loan_coherent() -> (Log, Schema, String) {
    let g = sheaf_graph::graph::ingest(&fixture("graph.jsonl")).unwrap();
    let st = fixture("schema.json");
    let mut facts = sheaf_chrono::facts_from_graph(&g, "system", "import", 0);
    for f in facts.iter_mut() {
        match (f.subject.as_str(), f.attr.as_str()) {
            ("app-3", "risk_score") => f.value = json!(0.41),
            ("dec-2", "max_risk_used") => f.value = json!(0.6),
            ("dec-5", "tier_used") => f.value = json!("high"),
            ("mem-5", "annual_revenue") => f.value = json!(480000),
            _ => {}
        }
    }
    (log_of(facts), load(&st).unwrap(), st)
}
pub struct Rng(pub u64);
impl Rng {
    pub fn u(&mut self) -> u64 {
        let mut s = self.0;
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        self.0 = s;
        s
    }
    pub fn f(&mut self) -> f64 {
        (self.u() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn below(&mut self, k: usize) -> usize {
        (self.u() % k as u64) as usize
    }
}
/// a stamp strictly between t and the next stamp (same wall and counter, agent suffixed)
pub fn just_after(t: &Stamp) -> Stamp {
    Stamp {
        wall: t.wall,
        counter: t.counter,
        agent: format!("{}~", t.agent),
    }
}

// ---------------- D_LOG
#[derive(Clone, Debug)]
pub enum Spec {
    Assert {
        agent: &'static str,
        value: f64,
        vf: i64,
        vt: i64,
    },
    Supersede {
        target: usize,
        agent: &'static str,
        value: f64,
        vf: i64,
        vt: i64,
    },
    Retract {
        target: usize,
        agent: &'static str,
    },
}
pub const INTERVALS: [(i64, i64); 4] = [(0, 10), (5, 15), (0, FOREVER), (10, FOREVER)];
fn options(k: usize) -> Vec<Spec> {
    let mut o = vec![];
    for agent in ["a", "b"] {
        for value in [0.0, 1.0] {
            for &(vf, vt) in &INTERVALS {
                o.push(Spec::Assert {
                    agent,
                    value,
                    vf,
                    vt,
                });
            }
        }
    }
    for target in 0..k {
        for agent in ["a", "b"] {
            for value in [0.0, 1.0] {
                for &(vf, vt) in &INTERVALS {
                    o.push(Spec::Supersede {
                        target,
                        agent,
                        value,
                        vf,
                        vt,
                    });
                }
            }
        }
    }
    for target in 0..k {
        for agent in ["a", "b"] {
            o.push(Spec::Retract { target, agent });
        }
    }
    o
}
/// Every D_LOG log as a list of fact specs (1 + 16 + 16·34 + 16·34·52 = 28,849).
pub fn d_log() -> Vec<Vec<Spec>> {
    let mut out: Vec<Vec<Spec>> = vec![vec![]];
    let mut frontier: Vec<Vec<Spec>> = vec![vec![]];
    for k in 0..3 {
        let mut next = vec![];
        for p in &frontier {
            for o in options(k) {
                let mut q = p.clone();
                q.push(o);
                next.push(q);
            }
        }
        out.extend(next.iter().cloned());
        frontier = next;
    }
    out
}
/// Build the log: preamble (n1 labelled by s; with `n2`, n2 = 0 by s and a unit-gain row n1—n2), then one batch per
/// fact at walls 1, 2, 3. Returns the log and the content id of each spec'd fact.
pub fn build(specs: &[Spec], n2: bool) -> (Log, Vec<String>) {
    let mut l = Log::new();
    let mut pre = vec![fact::node("n1", &["N"], 0, "s")];
    if n2 {
        pre.push(fact::node("n2", &["N"], 0, "s"));
        pre.push(fact::assert("n2", "x", json!(0.0), 0, FOREVER, "s", "pre"));
        pre.push(fact::rel("r12", "T", "n1", "n2", 0, "s"));
    }
    l.append(pre, 0, false).unwrap();
    let mut ids: Vec<String> = vec![];
    for (i, sp) in specs.iter().enumerate() {
        let f = make(sp, &ids, &l);
        let id = f.content_id();
        l.append(vec![f], (i + 1) as i64, false).unwrap();
        ids.push(id);
    }
    (l, ids)
}
pub fn make(sp: &Spec, ids: &[String], l: &Log) -> Fact {
    match sp {
        Spec::Assert {
            agent,
            value,
            vf,
            vt,
        } => fact::assert("n1", "x", json!(value), *vf, *vt, agent, "d_log"),
        Spec::Supersede {
            target,
            agent,
            value,
            vf,
            vt,
        } => {
            let t = l.get(&ids[*target]).unwrap();
            Fact {
                vf: *vf,
                vt: *vt,
                ..fact::supersede(t, json!(value), *vf, *vt, agent, "d_log")
            }
        }
        Spec::Retract { target, agent } => {
            let t = l.get(&ids[*target]).unwrap();
            fact::retract(t, agent, "d_log")
        }
    }
}
pub const PROBES_V: [i64; 6] = [-1, 0, 5, 10, 15, 20];
pub fn probe_ts(l: &Log) -> Vec<Option<Stamp>> {
    let mut v: Vec<Option<Stamp>> = l.facts().iter().map(|f| Some(f.stamp().clone())).collect();
    v.push(None);
    v
}
pub fn erase(v: &Value) -> Value {
    // erase stamps and quarantined flags for order-insensitive comparisons
    match v {
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(k, _)| *k != "tx" && *k != "quarantined" && *k != "t")
                .map(|(k, v)| (k.clone(), erase(v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(erase).collect()),
        x => x.clone(),
    }
}
pub fn op_of(f: &Fact) -> Op {
    f.op
}

// ---------------- D_SHEAF
pub struct Case {
    pub cs: CoordSheaf,
}
fn sheaf(n: usize, rows: &[(usize, usize, f64)], vals: &[Option<f64>]) -> CoordSheaf {
    CoordSheaf {
        nodes: (0..n)
            .map(|i| CoordNode {
                id: format!("c{i}.x"),
                node: format!("c{i}"),
                coord: "x".into(),
                prop: "x".into(),
                raw: vals[i].map(|v| json!(v)),
                value: vals[i],
            })
            .collect(),
        rows: rows
            .iter()
            .enumerate()
            .map(|(j, &(u, v, gv))| Row {
                label: format!("r{j}#0"),
                rel: format!("r{j}"),
                ty: "T".into(),
                k: 0,
                u,
                v,
                gu: 1.0,
                gv,
            })
            .collect(),
        warnings: vec![],
        illtyped: vec![],
    }
}
fn states(n: usize, vals: &[f64]) -> Vec<Vec<Option<f64>>> {
    let mut out: Vec<Vec<Option<f64>>> = vec![vec![]];
    for _ in 0..n {
        let mut nx = vec![];
        for p in &out {
            let mut q = p.clone();
            q.push(None);
            nx.push(q);
            for &v in vals {
                let mut q = p.clone();
                q.push(Some(v));
                nx.push(q);
            }
        }
        out = nx;
    }
    out
}
fn gains(rows: &[(usize, usize)]) -> Vec<Vec<(usize, usize, f64)>> {
    let mut out: Vec<Vec<(usize, usize, f64)>> = vec![vec![]];
    for &(u, v) in rows {
        let mut nx = vec![];
        for p in &out {
            for g in [1.0, 2.0, -1.0] {
                let mut q = p.clone();
                q.push((u, v, g));
                nx.push(q);
            }
        }
        out = nx;
    }
    out
}
/// Every D_SHEAF case (48 + 4,032 + 30,618 = 34,698).
pub fn d_sheaf() -> Vec<CoordSheaf> {
    let mut out = vec![];
    for g in gains(&[(0, 1)]) {
        for s in states(2, &[0.0, 1.0, 3.0]) {
            out.push(sheaf(2, &g, &s));
        }
    }
    let pairs = [(0, 1), (0, 2), (1, 2)];
    for mask in 1..8u32 {
        let rs: Vec<(usize, usize)> = (0..3)
            .filter(|i| mask >> i & 1 == 1)
            .map(|i| pairs[i])
            .collect();
        for g in gains(&rs) {
            for s in states(3, &[0.0, 1.0, 3.0]) {
                out.push(sheaf(3, &g, &s));
            }
        }
    }
    let shapes: [&[(usize, usize)]; 4] = [
        &[(0, 1), (1, 2), (2, 3)],
        &[(0, 1), (0, 2), (0, 3)],
        &[(0, 1), (1, 2), (2, 3), (0, 3)],
        &[(0, 1), (1, 2), (2, 3), (0, 3), (0, 2)],
    ];
    for sh in shapes {
        for g in gains(sh) {
            for s in states(4, &[0.0, 1.0]) {
                out.push(sheaf(4, &g, &s));
            }
        }
    }
    out
}

// ---------------- D_GATE
pub fn d_gate_base(extra: Vec<Fact>) -> Log {
    let mut f = vec![
        n("a1", "s"),
        n("a2", "s"),
        e("ra", "a1", "a2", "s"),
        n("b1", "s"),
        n("b2", "s"),
        e("rb", "b1", "b2", "s"),
    ];
    for id in ["a1", "a2", "b1", "b2"] {
        f.push(x(id, 0.0, 0, FOREVER, "s"));
    }
    f.extend(extra);
    log_of(f)
}
pub fn d_gate_deltas(block: &str, agent: &str) -> Vec<Vec<Fact>> {
    let mut out = vec![];
    for v in [0.0, 1.0] {
        for (vf, vt) in [(0, FOREVER), (10, FOREVER)] {
            out.push(vec![x(&format!("{block}1"), v, vf, vt, agent)]);
        }
    }
    out
}

// ---------------- generated logs for the engine laws
/// `sizes[b]` coordinates per block, a path plus a chord every 7 nodes (so blocks of ≥ 3 take the CG route),
/// `missing` fraction of values left missing (never all of a block), values `base_b + noise·u` with `conflict`
/// blocks carrying one value shifted by 1.0. Unit gains, schema `one(&[("T", 1.0, 1.0)])`.
pub fn gen_facts(
    seed: u64,
    sizes: &[usize],
    missing: f64,
    noise: f64,
    conflict: &[usize],
) -> Vec<Fact> {
    let mut r = Rng(seed | 1);
    let mut f = vec![];
    for (b, &m) in sizes.iter().enumerate() {
        let base = (b % 17) as f64 * 0.25;
        for i in 0..m {
            let id = format!("b{b:04}n{i:04}");
            f.push(n(&id, "s"));
            if i == 0 || r.f() >= missing {
                let shift = if i == 0 && conflict.contains(&b) {
                    1.0
                } else {
                    0.0
                };
                f.push(x(
                    &id,
                    base + shift + noise * (r.f() - 0.5),
                    0,
                    FOREVER,
                    "s",
                ));
            }
        }
        for i in 1..m {
            f.push(e(
                &format!("b{b:04}r{i:04}"),
                &format!("b{b:04}n{:04}", i - 1),
                &format!("b{b:04}n{i:04}"),
                "s",
            ));
        }
        for i in (7..m).step_by(7) {
            f.push(e(
                &format!("b{b:04}c{i:04}"),
                &format!("b{b:04}n{:04}", i - 7),
                &format!("b{b:04}n{i:04}"),
                "s",
            ));
        }
    }
    f
}
pub fn gen_log(seed: u64, sizes: &[usize], missing: f64, noise: f64, conflict: &[usize]) -> Log {
    log_of(gen_facts(seed, sizes, missing, noise, conflict))
}
pub fn mixed_sizes(seed: u64, k: usize, lo: usize, hi: usize) -> Vec<usize> {
    let mut r = Rng(seed | 1);
    (0..k).map(|_| lo + r.below(hi - lo + 1)).collect()
}
