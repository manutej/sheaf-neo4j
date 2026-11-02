#![allow(dead_code)]
use sheaf_audit::*;

pub fn node(id: &str, kind: Kind, status: Status, assertive: bool) -> Node { Node { id: id.into(), kind, status, assertive } }
pub fn edge(ty: EdgeType, u: &str, v: &str) -> CEdge { CEdge { ty, u: u.into(), v: v.into() } }

/// A corpus in canonical order (what validate would produce).
pub fn corpus(mut nodes: Vec<Node>, mut edges: Vec<CEdge>) -> Corpus {
    nodes.sort_by(|a, b| a.id.cmp(&b.id)); edges.sort();
    Corpus { nodes, edges, ingest_errors: vec![] }
}

pub fn init() { sheaf_audit::audit::pin_threads(); }
