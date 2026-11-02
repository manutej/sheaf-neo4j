//! 1.3 fill : Corpus → (FillSpec, Extension, filled values). Depth-3 subtree:
//!   1.3.1 pin        — every non-topic is boundary at its (s, a)                              (F2)
//!   1.3.2 encode_fill— topics get a 1-dim stalk (s only) with [[g]] rows, items the (s, a) stalk (L1', L3', L18 in Bend)
//!   1.3.3 extend     — the core's harmonic extension + uniqueness certificate H⁰(X,B;F) = 0    (F3, F4: core)
//!   1.3.4 substitute — filled topic s replaces the topic's x in the detection spec              (F5 range: H tier)
//! Topics carry no status of their own; a 2-dim topic stalk would leave `a` as a free section and make `unique`
//! vacuous — that is why the fill sheaf differs from the detection sheaf (ONTOLOGY 1.3, ADR note in README).
use crate::types::*;
use serde_json::{json, Value};
use sheaf_cli::report::ExtensionReport;
use sheaf_cli::v1;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Filled { pub s: f64, pub nearest_status: Status }

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FillRecord { pub unique: Option<bool>, pub h0_relative: Option<usize>, pub energy: f64, pub converged: bool, pub values: BTreeMap<String, Filled> }

pub fn fill_spec_json(c: &Corpus, seed: u64) -> Value {
    let row = |k: Kind| if k == Kind::Topic { json!([[GAIN]]) } else { json!([[GAIN, 0.0]]) };
    let row_a = json!([[0.0, GAIN]]);
    let nodes: Vec<Value> = c.nodes.iter().map(|n| json!({"id": n.id, "dim": if n.kind == Kind::Topic { 1 } else { 2 }})).collect();
    let x: Vec<Value> = c.nodes.iter().map(|n| { let [s, a] = crate::encode::node_x(n, None); if n.kind == Kind::Topic { json!([s]) } else { json!([s, a]) } }).collect();
    let edges: Vec<Value> = c.edges.iter().map(|e| {
        let ku = c.node(&e.u).map(|n| n.kind).unwrap_or(Kind::Source); let kv = c.node(&e.v).map(|n| n.kind).unwrap_or(Kind::Source);
        let fv = if e.ty == EdgeType::ClaimOf { row_a.clone() } else { row(kv) };
        json!({"u": e.u, "v": e.v, "Fu": row(ku), "Fv": fv, "label": e.label()})
    }).collect();
    json!({"format": "frontier-sheaf/v1", "nodes": nodes, "edges": edges, "x": x,
           "options": {"k": crate::encode::K, "null_reps": 10, "seed": seed, "top": crate::encode::top_for(c.edges.len())}})
}

/// 1.3.1 pin: boundary data for every non-topic node, in the fill sheaf's stalks.
pub fn pins_json(c: &Corpus) -> Value {
    let b: Vec<Value> = c.nodes.iter().filter(|n| n.kind != Kind::Topic).map(|n| { let [s, a] = crate::encode::node_x(n, None); json!({"node": n.id, "value": [s, a]}) }).collect();
    json!({"format": "frontier-sheaf/boundary-v1", "boundary": b})
}

/// The whole subtree. Returns None when there is nothing to fill (no topic, or no pin): then fill is the identity
/// and `unique` is true by convention (interface law validate→fill).
pub fn fill(c: &Corpus, seed: u64) -> Result<Option<(FillRecord, ExtensionReport, Value)>, String> {
    let n_pins = c.nodes.len() - c.topics();
    if c.topics() == 0 || n_pins == 0 { return Ok(None); }
    let sj = fill_spec_json(c, seed);
    let mut spec = v1::parse(&sj.to_string()).map_err(|e| format!("core refused the fill spec: {e}"))?;
    spec.boundary = Some(v1::parse_boundary(&pins_json(c).to_string(), &spec).map_err(|e| format!("core refused the boundary: {e}"))?);
    let (rep, _effects) = v1::analyze(&spec, None);
    let ext = rep.extension.ok_or_else(|| "core produced no extension".to_string())?;
    let mut values = BTreeMap::new();
    for v in &ext.values { if !v.boundary { let s = v.value[0]; values.insert(v.id.clone(), Filled { s: round6(s), nearest_status: Status::nearest(s) }); } }
    let rec = FillRecord { unique: ext.unique, h0_relative: ext.h0_relative, energy: ext.energy, converged: ext.converged, values };
    Ok(Some((rec, ext, sj)))
}

fn round6(x: f64) -> f64 { (x * 1e6).round() / 1e6 }

/// 1.3.4 substitute: the s values detect will see for topics.
pub fn substitution(rec: Option<&FillRecord>) -> BTreeMap<String, f64> {
    rec.map(|r| r.values.iter().map(|(k, v)| (k.clone(), v.s)).collect()).unwrap_or_default()
}
