//! 1.4 encode : Corpus → Spec (frontier-sheaf/v1). The uniform (s, a) encoding whose structural laws L1/L3/L13/L14 are
//! proven in Bend: every node a 2-dim stalk, every edge a 1-dim edge stalk with 1×2 rows —
//!   related / same_slug / about / logged : Fu = Fv = [[g, 0]]      discord g²(s_u − s_v)²
//!   claim_of (source u → claim v)        : Fu = [[g, 0]], Fv = [[0, g]]  discord g²(a_claim − s_source)²
//! The spec is emitted as JSON and handed to the CORE's parser (sheaf_cli::v1::parse) — the interface law
//! encode→analyze ("Edges.ok ⇒ parse accepts") is exercised on every run, never assumed.
use crate::types::*;
use serde_json::{json, Value};
use sheaf_cli::v1;

pub const K: usize = 6;
pub const NULL_REPS: usize = 40;

/// x values per node: (s, a). `filled` overrides s for topics (1.3.4 substitute); unfilled topics carry s = 0.
pub fn node_x(n: &Node, filled: Option<f64>) -> [f64; 2] {
    let s = match (n.kind, filled) { (Kind::Topic, Some(f)) => f, (Kind::Topic, None) => 0.0, _ => n.status.value() };
    let a = if n.kind == Kind::Claim && n.assertive { 1.0 } else { 0.0 };
    [s, a]
}

pub fn memory_spec_json(c: &Corpus, seed: u64, filled: &std::collections::BTreeMap<String, f64>) -> Value {
    let row_s = json!([[GAIN, 0.0]]); let row_a = json!([[0.0, GAIN]]);
    let nodes: Vec<Value> = c.nodes.iter().map(|n| json!({"id": n.id, "dim": 2})).collect();
    let x: Vec<Value> = c.nodes.iter().map(|n| { let [s, a] = node_x(n, filled.get(&n.id).copied()); json!([s, a]) }).collect();
    let edges: Vec<Value> = c.edges.iter().map(|e| {
        let fv = if e.ty == EdgeType::ClaimOf { &row_a } else { &row_s };
        json!({"u": e.u, "v": e.v, "Fu": row_s, "Fv": fv, "label": e.label()})
    }).collect();
    json!({"format": "frontier-sheaf/v1", "nodes": nodes, "edges": edges, "x": x,
           "options": {"k": K, "null_reps": NULL_REPS, "seed": seed, "top": top_for(c.edges.len())}})
}

/// encode→analyze interface: the report lists only `top` edges per ranking, so top ≥ |E| or detect is blind.
pub fn top_for(n_edges: usize) -> usize { n_edges.max(10) }

pub fn memory_spec(c: &Corpus, seed: u64, filled: &std::collections::BTreeMap<String, f64>) -> Result<(v1::Spec, Value), String> {
    let j = memory_spec_json(c, seed, filled);
    let spec = v1::parse(&j.to_string()).map_err(|e| format!("core refused the encoded spec: {e}"))?;
    Ok((spec, j))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_are_1x2_and_claim_reads_a() {
        let c = Corpus { nodes: vec![Node { id: "c".into(), kind: Kind::Claim, status: Status::Claimed, assertive: true }, Node { id: "s".into(), kind: Kind::Source, status: Status::Verified, assertive: false }],
                         edges: vec![CEdge { ty: EdgeType::ClaimOf, u: "s".into(), v: "c".into() }], ingest_errors: vec![] };
        let j = memory_spec_json(&c, 1, &Default::default());
        assert_eq!(j["edges"][0]["Fu"], json!([[4.0, 0.0]])); assert_eq!(j["edges"][0]["Fv"], json!([[0.0, 4.0]]));
        assert_eq!(j["x"], json!([[0.25, 1.0], [1.0, 0.0]]));
        assert!(v1::parse(&j.to_string()).is_ok());
    }
}
