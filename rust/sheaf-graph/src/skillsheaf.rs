//! 1.9 skill-sheaf : Skill → CoordSheaf, and 1.10 drift : Skill × Run → DriftReport.
//! The bridge between the operad and the sheaf: a skill compiles to a sheaf whose nodes are its typed ports (a wire's
//! source end `src:<endpoint>`, its target end `tgt:<endpoint>`) and whose edges are its wires with identity maps
//! (the value a step consumes must be the value its producer emitted). Opaque types (ids, free text) carry no stalk.
//! K2: composition compiles to gluing — H⁰/H¹ of sheaf(f ∘_h g) equal those of sheaf(f) ⊔ sheaf(g) glued at h.
//! A run (a Neo4j decision trace: values recorded at step ports) is a partial section; drift = where it fails to glue.
use crate::compile::{CoordNode, CoordSheaf, Row};
use crate::operad::{split, Skill, IN, OUT};
use crate::schema::{encode, Enc, Encode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Port-type encoders. A type mapped to "opaque" (or not listed) carries no stalk.
#[derive(Debug, Clone, Default)]
pub struct Types(pub BTreeMap<String, Encode>);
impl Types {
    pub fn from_value(v: &Value) -> Result<Types, String> {
        let mut m = BTreeMap::new();
        let Some(o) = v.as_object() else { return Err("types must be an object".into()) };
        for (k, e) in o { if e.as_str() == Some("opaque") { continue; }
            let enc = serde_json::from_value::<Encode>(e.clone()).map_err(|x| format!("type {k}: {x}"))?;
            match &enc { Encode::Affine([lo, hi]) if !(lo.is_finite() && hi.is_finite() && lo < hi) => return Err(format!("type {k}: affine needs finite lo < hi")),
                         Encode::Ordinal(t) if t.is_empty() || t.values().any(|x| !x.is_finite()) => return Err(format!("type {k}: ordinal table must be non-empty and finite")), _ => {} }
            m.insert(k.clone(), enc); }
        Ok(Types(m))
    }
    pub fn get(&self, ty: &str) -> Option<&Encode> { self.0.get(ty) }
}

#[derive(Debug, Clone)]
pub struct SkillFile { pub types: Types, pub skills: Vec<Skill> }
pub fn load_skills(text: &str) -> Result<SkillFile, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("skill file is not JSON: {e}"))?;
    let types = Types::from_value(v.get("types").unwrap_or(&json!({})))?;
    let skills: Vec<Skill> = serde_json::from_value(v.get("skills").cloned().unwrap_or(json!([]))).map_err(|e| format!("skills: {e}"))?;
    Ok(SkillFile { types, skills })
}

/// K1. Nodes: every typed port end; rows: every typed wire (identity, gain 1). `prefix` renames boxes ("h/").
pub fn skill_sheaf(s: &Skill, types: &Types, prefix: &str) -> CoordSheaf {
    // total: callers type-check first (drift, skill-cypher refuse unchecked skills); a malformed endpoint is skipped (P1-2)
    let pre = |e: &str| -> String { match split(e) { Some((b, p)) => format!("{prefix}{b}.{p}"), None => format!("{prefix}{e}") } };
    let mut nodes: Vec<CoordNode> = vec![]; let mut idx: BTreeMap<String, usize> = BTreeMap::new();
    let mut add = |role: &str, e: &str, ty: &str, nodes: &mut Vec<CoordNode>| {
        if types.get(ty).is_none() { return; }
        let id = format!("{role}:{}", pre(e)); if idx.contains_key(&id) { return; }
        let Some((b, p)) = split(e) else { return };
        idx.insert(id.clone(), nodes.len());
        nodes.push(CoordNode { id, node: format!("{prefix}{b}"), coord: p.to_string(), prop: ty.to_string(), raw: None, value: None });
    };
    for p in &s.inputs { add("src", &format!("{IN}.{}", p.name), &p.ty, &mut nodes); }
    for p in &s.outputs { add("tgt", &format!("{OUT}.{}", p.name), &p.ty, &mut nodes); }
    for st in &s.steps {
        for p in &st.inputs { add("tgt", &format!("{}.{}", st.id, p.name), &p.ty, &mut nodes); }
        for p in &st.outputs { add("src", &format!("{}.{}", st.id, p.name), &p.ty, &mut nodes); }
    }
    let mut rows = vec![];
    for (i, w) in s.wires.iter().enumerate() {
        let (Some(a), Some(b)) = (idx.get(&format!("src:{}", pre(&w.from))), idx.get(&format!("tgt:{}", pre(&w.to)))) else { continue };
        let rel = format!("{prefix}w{i}");
        rows.push(Row { label: format!("{rel}#0"), rel, ty: "WIRE".into(), k: 0, u: *a, v: *b, gu: 1.0, gv: 1.0 });
    }
    CoordSheaf { nodes, rows, warnings: vec![], illtyped: vec![] }
}

/// Gluing for K2: sheaf(f) ⊔ sheaf(g) with g's boxes prefixed "h/", plus identity edges joining box h's port ends in f
/// to g's outer port ends.
pub fn glue(f: &Skill, h: &str, g: &Skill, types: &Types) -> CoordSheaf {
    let mut a = skill_sheaf(f, types, "");
    let b = skill_sheaf(g, types, &format!("{h}/"));
    let off = a.nodes.len();
    a.nodes.extend(b.nodes);
    a.rows.extend(b.rows.into_iter().map(|r| Row { u: r.u + off, v: r.v + off, ..r }));
    let pos = |id: &str, a: &CoordSheaf| a.nodes.iter().position(|n| n.id == id);
    let hole = f.step(h).cloned();
    if let Some(hole) = hole {
        let mut k = 0;
        for p in &hole.inputs { if let (Some(x), Some(y)) = (pos(&format!("tgt:{h}.{}", p.name), &a), pos(&format!("src:{h}/{IN}.{}", p.name), &a)) {
            a.rows.push(Row { label: format!("glue{k}#0"), rel: format!("glue{k}"), ty: "GLUE".into(), k: 0, u: x, v: y, gu: 1.0, gv: 1.0 }); k += 1; } }
        for p in &hole.outputs { if let (Some(x), Some(y)) = (pos(&format!("tgt:{h}/{OUT}.{}", p.name), &a), pos(&format!("src:{h}.{}", p.name), &a)) {
            a.rows.push(Row { label: format!("glue{k}#0"), rel: format!("glue{k}"), ty: "GLUE".into(), k: 0, u: x, v: y, gu: 1.0, gv: 1.0 }); k += 1; } }
    }
    a
}

/// (h0, h1) of a coordinate sheaf through the core (x = 0; only the complex matters).
pub fn cohomology(cs: &CoordSheaf) -> Result<(usize, usize), String> {
    if cs.nodes.is_empty() { return Ok((0, 0)); }
    let r = crate::core_analyze(&cs.spec(&vec![0.0; cs.nodes.len()], 1), None)?;
    Ok((r.h0.dim, r.h1.dim))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run { #[serde(default)] pub format: String, pub skill: String, #[serde(default)] pub run: String, pub values: BTreeMap<String, Value> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WireDrift { pub wire: String, pub from: String, pub to: String, pub from_raw: Option<Value>, pub to_raw: Option<Value>,
                       pub from_value: f64, pub to_value: f64, pub from_filled: bool, pub to_filled: bool, pub discord: f64, pub kind: &'static str }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DriftReport { pub format: &'static str, pub skill: String, pub run: String, pub drift: Vec<WireDrift>, pub energy: f64,
                         pub filled: BTreeMap<String, f64>, pub ungrounded: Vec<String>,
                         /// recorded values the port type cannot read: reported, never treated as unrecorded (P1-3)
                         pub illtyped: Vec<String>, pub warnings: Vec<String>, pub verdict: &'static str,
                         /// D2 threshold: a wire drifts when (x_to − x_from)² > tau on the encoded scale
                         pub tau: f64 }

/// 1.10 drift (D1–D3).
pub fn drift(s: &Skill, types: &Types, run: &Run, tau: f64) -> Result<DriftReport, String> {
    let v = s.check(); if !v.is_empty() { return Err(format!("skill {} is not well-typed: {}", s.name, v.join("; "))); }
    if !(tau.is_finite() && tau >= 0.0) { return Err(format!("tau must be finite and >= 0, got {tau}")); }
    if !run.skill.is_empty() && run.skill != s.name { return Err(format!("run {} was recorded for skill {:?}, not {:?}", run.run, run.skill, s.name)); }
    let mut cs = skill_sheaf(s, types, "");
    let mut warnings = vec![]; let mut matched = 0usize; let mut illtyped = vec![];
    // every port end of the skill, typed or opaque: a run key outside this set is a typo or the wrong skill (REVIEW N6)
    let mut ends: std::collections::BTreeSet<String> = s.inputs.iter().map(|p| format!("src:{IN}.{}", p.name)).collect();
    ends.extend(s.outputs.iter().map(|p| format!("tgt:{OUT}.{}", p.name)));
    for st in &s.steps { ends.extend(st.inputs.iter().map(|p| format!("tgt:{}.{}", st.id, p.name))); ends.extend(st.outputs.iter().map(|p| format!("src:{}.{}", st.id, p.name))); }
    let unknown: Vec<&String> = run.values.keys().filter(|k| !ends.contains(*k)).collect();
    if !unknown.is_empty() { return Err(format!("run {} has keys that name no port end of {}: {:?}", run.run, s.name, unknown)); }
    for (k, v) in &run.values {
        match cs.nodes.iter_mut().find(|n| &n.id == k) {
            None => warnings.push(format!("{k} is an opaque port end: recorded, not checked")),
            Some(n) => { matched += 1; n.raw = Some(v.clone()); match types.get(&n.prop).map(|e| encode(e, Some(v))) {
                Some(Enc::Value(x)) => n.value = Some(x), Some(Enc::Missing) | None => {},
                Some(Enc::Bad(why)) => illtyped.push(format!("{k} = {v}: {why}")) } }
        }
    }
    if matched == 0 && !run.values.is_empty() { return Err(format!("no run value names a typed port end of {} (expected keys like src:<step>.<port>, tgt:<step>.<port>)", s.name)); }
    let f = crate::coherence::fill(&cs, 1)?;
    let mut drift = vec![]; let mut energy = 0.0;
    for (i, r) in cs.rows.iter().enumerate() {
        let d = (r.gv * f.x[r.v] - r.gu * f.x[r.u]).powi(2);
        let _ = i;
        energy += d;
        if d > tau {
            let (a, b) = (&cs.nodes[r.u], &cs.nodes[r.v]);
            let Some(w) = r.rel.strip_prefix('w').and_then(|i| i.parse::<usize>().ok()).and_then(|i| s.wires.get(i)) else { return Err(format!("internal: row {} names no wire", r.rel)) };
            drift.push(WireDrift { wire: r.rel.clone(), from: w.from.clone(), to: w.to.clone(), from_raw: a.raw.clone(), to_raw: b.raw.clone(),
                from_value: f.x[r.u], to_value: f.x[r.v], from_filled: f.filled[r.u], to_filled: f.filled[r.v], discord: d,
                kind: if f.filled[r.u] || f.filled[r.v] { "inferred" } else { "observed" } });
        }
    }
    // cross-check the direct sum against the core (L1 analogue): the core's energy on the same x must agree
    if !cs.rows.is_empty() {
        let rep = crate::core_analyze(&cs.spec(&f.x, 1), None)?;
        let ce = rep.energy_xlx.unwrap_or(0.0);
        if (ce - energy).abs() > 1e-9 * energy.max(1.0) { return Err(format!("drift energy {energy} disagrees with the core's {ce}")); }
        energy = ce;
    }
    let filled = (0..cs.nodes.len()).filter(|&i| f.filled[i] && f.grounded[i]).map(|i| (cs.nodes[i].id.clone(), f.x[i])).collect();
    let ungrounded = (0..cs.nodes.len()).filter(|&i| f.filled[i] && !f.grounded[i]).map(|i| cs.nodes[i].id.clone()).collect();
    let verdict = if drift.iter().any(|d| d.kind == "observed") { "drift" } else if !illtyped.is_empty() { "illtyped" }
                  else if drift.is_empty() && energy <= tau { "faithful" } else { "drift-inferred-only" };
    Ok(DriftReport { format: "sheaf-graph/drift-v2", skill: s.name.clone(), run: run.run.clone(), drift, energy, filled, ungrounded, illtyped, warnings, verdict, tau })
}
