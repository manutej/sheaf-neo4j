#![allow(dead_code)]
use sheaf_graph::operad::{Kind, Port, Skill, Step, Wire};
use std::path::PathBuf;

pub fn fixture(name: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../neo4j/fixtures/loan").join(name);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Seeded xorshift (no external crates; same draws on every host).
pub struct Rng(pub u64);
impl Rng { pub fn u(&mut self) -> u64 { let mut x = self.0; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; x }
           pub fn f(&mut self) -> f64 { (self.u() >> 11) as f64 / (1u64 << 53) as f64 }
           pub fn below(&mut self, n: usize) -> usize { (self.u() % n as u64) as usize } }

fn port(n: &str, t: &str) -> Port { Port { name: n.into(), ty: t.into() } }

/// The X-tier skill domain for O2–O6 and K2 (stated in ONTOLOGY 1.8): port types {A, B}; outer inputs i0 (and i1),
/// exactly one outer output o0; 0–2 steps, each a hole with input i0 and output o0 (so any 1-input skill can fill it);
/// every target fed by a type-compatible source chosen among the outer inputs and EARLIER steps' outputs (all choices).
pub fn domain() -> Vec<Skill> {
    let tys = ["A", "B"];
    let mut out = vec![];
    let mut ins_opts: Vec<Vec<Port>> = vec![];
    for a in tys { ins_opts.push(vec![port("i0", a)]); for b in tys { ins_opts.push(vec![port("i0", a), port("i1", b)]); } }
    for ins in &ins_opts { for o in tys { for nsteps in 0..=2usize {
        let mut step_types: Vec<Vec<(&str, &str)>> = vec![vec![]];
        for _ in 0..nsteps {
            let mut next = vec![];
            for v in &step_types { for a in tys { for b in tys { let mut w = v.clone(); w.push((a, b)); next.push(w); } } }
            step_types = next;
        }
        for st in step_types {
            let steps: Vec<Step> = st.iter().enumerate().map(|(i, (a, b))| Step { id: format!("s{i}"), kind: Kind::Hole, inputs: vec![port("i0", a)], outputs: vec![port("o0", b)] }).collect();
            // targets in order: each step's i0, then $out.o0; sources available: outer inputs + earlier step outputs
            let mut partial: Vec<Vec<Wire>> = vec![vec![]];
            for (i, s) in steps.iter().enumerate() {
                let mut srcs: Vec<String> = ins.iter().filter(|p| p.ty == s.inputs[0].ty).map(|p| format!("$in.{}", p.name)).collect();
                srcs.extend(steps[..i].iter().filter(|e| e.outputs[0].ty == s.inputs[0].ty).map(|e| format!("{}.o0", e.id)));
                partial = partial.into_iter().flat_map(|w| srcs.iter().map(move |src| { let mut w = w.clone(); w.push(Wire { from: src.clone(), to: format!("{}.i0", s.id) }); w })).collect();
            }
            let mut srcs: Vec<String> = ins.iter().filter(|p| p.ty == o).map(|p| format!("$in.{}", p.name)).collect();
            srcs.extend(steps.iter().filter(|e| e.outputs[0].ty == o).map(|e| format!("{}.o0", e.id)));
            for w in partial { for src in &srcs {
                let mut wires = w.clone(); wires.push(Wire { from: src.clone(), to: "$out.o0".into() });
                out.push(Skill { name: format!("d{}", out.len()), inputs: ins.clone(), outputs: vec![port("o0", o)], steps: steps.clone(), wires });
            } }
        }
    } } }
    out
}
