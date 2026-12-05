//! 1.8 operad : the operad of typed wiring diagrams, with skills as its operations (Neo4j's "procedural graphs" /
//! AIP skill graphs, RESEARCH/03 and /06, given a composition law). A skill has an outer interface (typed input and
//! output ports), steps (boxes with typed ports) and wires. `compose(f, h, g)` substitutes skill g into box h of f.
//! Endpoints are written "$in.port" / "$out.port" for the outer interface and "step.port" for a box.
//! Laws: O1 well-typed (check) · O2 closure · O3 interface preserved · O4 unit · O5 associativity · O6 interchange.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port { pub name: String, pub ty: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Script, Nl, Hole }

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step { pub id: String, pub kind: Kind, #[serde(default)] pub inputs: Vec<Port>, #[serde(default)] pub outputs: Vec<Port> }

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wire { pub from: String, pub to: String }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill { pub name: String, #[serde(default)] pub inputs: Vec<Port>, #[serde(default)] pub outputs: Vec<Port>,
                   #[serde(default)] pub steps: Vec<Step>, #[serde(default)] pub wires: Vec<Wire> }

pub const IN: &str = "$in";
pub const OUT: &str = "$out";

/// Split "box.port" at the LAST '.' (step ids may contain '/', never '.').
pub fn split(e: &str) -> Option<(&str, &str)> { let i = e.rfind('.')?; Some((&e[..i], &e[i + 1..])) }
pub fn ep(b: &str, p: &str) -> String { format!("{b}.{p}") }

/// Interface of a box or skill, order-free.
pub fn iface(inputs: &[Port], outputs: &[Port]) -> (BTreeSet<Port>, BTreeSet<Port>) { (inputs.iter().cloned().collect(), outputs.iter().cloned().collect()) }

impl Skill {
    pub fn step(&self, id: &str) -> Option<&Step> { self.steps.iter().find(|s| s.id == id) }
    pub fn interface(&self) -> (BTreeSet<Port>, BTreeSet<Port>) { iface(&self.inputs, &self.outputs) }

    /// Type of a wire source (outer input or step output).
    pub fn source_ty(&self, e: &str) -> Option<&str> {
        let (b, p) = split(e)?;
        if b == IN { return self.inputs.iter().find(|x| x.name == p).map(|x| x.ty.as_str()); }
        self.step(b)?.outputs.iter().find(|x| x.name == p).map(|x| x.ty.as_str())
    }
    /// Type of a wire target (step input or outer output).
    pub fn target_ty(&self, e: &str) -> Option<&str> {
        let (b, p) = split(e)?;
        if b == OUT { return self.outputs.iter().find(|x| x.name == p).map(|x| x.ty.as_str()); }
        self.step(b)?.inputs.iter().find(|x| x.name == p).map(|x| x.ty.as_str())
    }
    /// Every target endpoint (must each be fed exactly once).
    pub fn targets(&self) -> Vec<String> {
        let mut t: Vec<String> = self.outputs.iter().map(|p| ep(OUT, &p.name)).collect();
        for s in &self.steps { for p in &s.inputs { t.push(ep(&s.id, &p.name)); } }
        t
    }

    /// O1: every violation, by name. Empty = well-typed.
    pub fn check(&self) -> Vec<String> {
        let mut v = vec![];
        let mut ids = BTreeSet::new();
        for s in &self.steps {
            if s.id.contains('.') || s.id.contains('$') || s.id.is_empty() || !crate::schema::safe_name(&s.id) { v.push(format!("step id {:?} is empty or contains '.', '$', a backslash or a control character", s.id)); }
            if !ids.insert(s.id.as_str()) { v.push(format!("duplicate step id {}", s.id)); }
        }
        let dup = |ports: &[Port], what: String, v: &mut Vec<String>| { let mut n = BTreeSet::new(); for p in ports {
            if p.name.contains('.') || !crate::schema::safe_name(&p.name) { v.push(format!("{what}: port name {:?} is empty or contains '.', a backslash or a control character", p.name)); }
            if !n.insert(&p.name) { v.push(format!("{what}: duplicate port {}", p.name)); } } };
        dup(&self.inputs, format!("{} inputs", self.name), &mut v); dup(&self.outputs, format!("{} outputs", self.name), &mut v);
        for s in &self.steps { dup(&s.inputs, format!("step {} inputs", s.id), &mut v); dup(&s.outputs, format!("step {} outputs", s.id), &mut v); }
        let mut fed: BTreeMap<String, usize> = BTreeMap::new();
        let mut edges: Vec<(String, String)> = vec![];
        for w in &self.wires {
            let (st, tt) = (self.source_ty(&w.from), self.target_ty(&w.to));
            match (st, tt) {
                (None, _) => v.push(format!("wire {} -> {}: {} is not an outer input or a step output", w.from, w.to, w.from)),
                (_, None) => v.push(format!("wire {} -> {}: {} is not a step input or an outer output", w.from, w.to, w.to)),
                (Some(a), Some(b)) if a != b => v.push(format!("wire {} -> {}: type {a} does not match {b}", w.from, w.to)),
                _ => {}
            }
            *fed.entry(w.to.clone()).or_default() += 1;
            // only step→step wires order the steps; a wire naming an unknown box was reported above (P1-1: never unwrap here)
            if let (Some((a, _)), Some((b, _))) = (split(&w.from), split(&w.to)) { if self.step(a).is_some() && self.step(b).is_some() { edges.push((a.to_string(), b.to_string())); } }
        }
        for t in self.targets() { match fed.get(&t).copied().unwrap_or(0) { 1 => {}, 0 => v.push(format!("{t} is not fed by any wire")), n => v.push(format!("{t} is fed by {n} wires")) } }
        // acyclic (Kahn)
        let mut indeg: BTreeMap<&str, usize> = self.steps.iter().map(|s| (s.id.as_str(), 0)).collect();
        for (_, b) in &edges { if let Some(d) = indeg.get_mut(b.as_str()) { *d += 1; } }
        let mut q: Vec<&str> = indeg.iter().filter(|(_, &d)| d == 0).map(|(k, _)| *k).collect(); let mut seen = 0;
        while let Some(x) = q.pop() { seen += 1; for (a, b) in &edges { if a == x { if let Some(d) = indeg.get_mut(b.as_str()) { *d -= 1; if *d == 0 { q.push(b.as_str()); } } } } }
        if seen < self.steps.len() { v.push("step graph has a cycle".into()); }
        v
    }

    /// Normal form for ≅: steps sorted by id, port lists sorted, wires sorted and deduplicated. No renaming: ≅ is
    /// equality given compose's deterministic "h/<id>" naming (stronger than isomorphism; see ONTOLOGY 1.8).
    pub fn normal(&self) -> Skill {
        let sp = |p: &[Port]| { let mut p = p.to_vec(); p.sort(); p };
        let mut steps: Vec<Step> = self.steps.iter().map(|s| Step { id: s.id.clone(), kind: s.kind, inputs: sp(&s.inputs), outputs: sp(&s.outputs) }).collect();
        steps.sort();
        let mut wires = self.wires.clone(); wires.sort(); wires.dedup();
        Skill { name: String::new(), inputs: sp(&self.inputs), outputs: sp(&self.outputs), steps, wires }
    }
    /// Rename step ids by a function (used to state the unit laws up to renaming).
    pub fn rename(&self, f: &dyn Fn(&str) -> String) -> Skill {
        let re = |e: &str| match split(e) { Some((b, p)) if b != IN && b != OUT => ep(&f(b), p), _ => e.to_string() };
        Skill { name: self.name.clone(), inputs: self.inputs.clone(), outputs: self.outputs.clone(),
                steps: self.steps.iter().map(|s| Step { id: f(&s.id), ..s.clone() }).collect(),
                wires: self.wires.iter().map(|w| Wire { from: re(&w.from), to: re(&w.to) }).collect() }
    }
}

/// O4 unit for a box type: one step `u` of the same kind and interface, wired straight through.
pub fn unit_for(name: &str, s: &Step) -> Skill {
    let mut wires: Vec<Wire> = s.inputs.iter().map(|p| Wire { from: ep(IN, &p.name), to: ep("u", &p.name) }).collect();
    wires.extend(s.outputs.iter().map(|p| Wire { from: ep("u", &p.name), to: ep(OUT, &p.name) }));
    Skill { name: name.into(), inputs: s.inputs.clone(), outputs: s.outputs.clone(), steps: vec![Step { id: "u".into(), ..s.clone() }], wires }
}

/// O1 + O2 + O3: f ∘_h g. Refused (nothing built) unless f and g are well-typed, h is a hole of f, g's interface
/// equals h's, and no step of f is already named "h/<id of a step of g>" (freshness). Inner step ids become "h/<id>".
/// Wires through the interface are fused.
pub fn compose(f: &Skill, h: &str, g: &Skill) -> Result<Skill, Vec<String>> {
    let mut errs: Vec<String> = f.check().into_iter().map(|e| format!("outer: {e}")).collect();
    errs.extend(g.check().into_iter().map(|e| format!("inner: {e}")));
    let Some(hole) = f.step(h) else { errs.push(format!("outer skill {} has no step {h}", f.name)); return Err(errs) };
    if hole.kind != Kind::Hole { errs.push(format!("step {h} of {} is a {:?} step, not a hole: only holes are substituted", f.name, hole.kind)); }
    if iface(&hole.inputs, &hole.outputs) != g.interface() {
        let show = |ps: &[Port]| ps.iter().map(|p| format!("{}:{}", p.name, p.ty)).collect::<Vec<_>>().join(", ");
        errs.push(format!("interface mismatch at {h}: box is ({}) -> ({}), skill {} is ({}) -> ({})", show(&hole.inputs), show(&hole.outputs), g.name, show(&g.inputs), show(&g.outputs)));
    }
    let pre = |id: &str| format!("{h}/{id}");
    for s in &g.steps { if f.step(&pre(&s.id)).is_some() { errs.push(format!("renamed step {} collides with an outer step", pre(&s.id))); } }
    if !errs.is_empty() { return Err(errs); }
    // feed[p] = the outer source wired into h.p ; outs[q] = the outer targets fed by h.q
    let mut feed: BTreeMap<&str, &str> = BTreeMap::new(); let mut outs: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut wires = vec![];
    for w in &f.wires {
        let (fb, fp) = split(&w.from).unwrap(); let (tb, tp) = split(&w.to).unwrap();
        if tb == h { feed.insert(tp, &w.from); } else if fb == h { outs.entry(fp).or_default().push(&w.to); } else { wires.push(w.clone()); }
        let _ = fp; let _ = tp;
    }
    let re = |e: &str| { let (b, p) = split(e).unwrap(); ep(&pre(b), p) };
    for w in &g.wires {
        let (fb, fp) = split(&w.from).unwrap(); let (tb, tp) = split(&w.to).unwrap();
        let srcs: Vec<String> = if fb == IN { vec![feed[fp].to_string()] } else { vec![re(&w.from)] };
        let tgts: Vec<String> = if tb == OUT { outs.get(tp).map(|v| v.iter().map(|s| s.to_string()).collect()).unwrap_or_default() } else { vec![re(&w.to)] };
        for s in &srcs { for t in &tgts { wires.push(Wire { from: s.clone(), to: t.clone() }); } }
    }
    let mut steps: Vec<Step> = f.steps.iter().filter(|s| s.id != h).cloned().collect();
    steps.extend(g.steps.iter().map(|s| Step { id: pre(&s.id), ..s.clone() }));
    let out = Skill { name: format!("{}∘[{h}]{}", f.name, g.name), inputs: f.inputs.clone(), outputs: f.outputs.clone(), steps, wires };
    let v = out.check();
    if !v.is_empty() { return Err(v.into_iter().map(|e| format!("composite (closure law O2 violated — a bug, please report): {e}")).collect()); }
    Ok(out)
}
