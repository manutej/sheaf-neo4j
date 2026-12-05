//! 1.3 compile : PropertyGraph × TypedSchema → CoordSheaf.
//! Coordinate-split encoding: one 1-dim core node per (graph node, coordinate) that takes part in at least one row; one
//! core edge per (relationship, agree-pair) with Fu = [[gu]], Fv = [[gv]]. Every restriction row has exactly one non-zero
//! entry on each side, so this is the node-grouped complex in the coordinate basis (C3 grouping invariance), and every
//! stalk is scalar — the shape GDS Pregel can carry (its messages are scalar doubles; RESEARCH/02).
//! Laws: C1 nodes · C2 rows · C3 grouping invariance · C4 labels injective · C5 multi-label union / conflict.
use crate::graph::Graph;
use crate::schema::{encode, Coord, Enc, Schema};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CoordNode {
    pub id: String, pub node: String, pub coord: String, pub prop: String,
    pub raw: Option<Value>, pub value: Option<f64>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row { pub label: String, pub rel: String, pub ty: String, pub k: usize, pub u: usize, pub v: usize, pub gu: f64, pub gv: f64 }

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct CoordSheaf { pub nodes: Vec<CoordNode>, pub rows: Vec<Row>, pub warnings: Vec<String>,
                        /// recorded values the encoder could not read (E3): never silently treated as absent (P1-3)
                        pub illtyped: Vec<IllTyped> }

/// A recorded value that is present but unreadable under the schema's encoder (wrong JSON type, off-table ordinal, out of range).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IllTyped { pub node: String, pub coord: String, pub prop: String, pub raw: Value, pub why: String }

pub fn coord_id(node: &str, coord: &str) -> String { format!("{node}.{coord}") }
pub fn row_label(rel: &str, k: usize) -> String { format!("{rel}#{k}") }
/// Inverse of `row_label` (C4): the relationship id is everything before the last '#'.
pub fn parse_row_label(l: &str) -> Option<(&str, usize)> { let i = l.rfind('#')?; Some((&l[..i], l[i + 1..].parse().ok()?)) }

/// C5: the stalk of a node = union of its labels' coordinates; the same coordinate name with a different declaration is an error.
pub fn stalk<'a>(s: &'a Schema, labels: &[String]) -> Result<BTreeMap<&'a str, &'a Coord>, String> {
    let mut out: BTreeMap<&str, &Coord> = BTreeMap::new();
    for l in labels { if let Some(cs) = s.labels.get(l) { for (name, c) in cs {
        if let Some(prev) = out.get(name.as_str()) { if *prev != c { return Err(format!("coordinate {name} is declared differently on two labels of the same node ({labels:?})")); } }
        out.insert(name, c);
    } } }
    Ok(out)
}

pub fn compile(g: &Graph, s: &Schema) -> Result<CoordSheaf, Vec<String>> {
    let mut errs = vec![]; let mut warnings = vec![]; let mut illtyped = vec![];
    let mut stalks = BTreeMap::new();
    for n in &g.nodes { match stalk(s, &n.labels) { Ok(st) => { stalks.insert(n.id.as_str(), st); } Err(e) => errs.push(format!("node {}: {e}", n.id)) } }
    if !errs.is_empty() { return Err(errs); }
    let mut index: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut nodes: Vec<CoordNode> = vec![];
    // first pass: collect rows on (node, coord) keys; nodes get indices after sorting (C1 canonical order)
    let mut raw_rows: Vec<(String, String, usize, (String, String), (String, String), f64, f64)> = vec![];
    for r in &g.rels {
        let Some(rules) = s.relations.get(&r.ty) else { continue }; // T3: no rule ⇒ topology only
        let (Some(a), Some(b)) = (g.node(&r.start), g.node(&r.end)) else { continue };
        let mut k = 0usize;
        for rule in rules.list() {
            if !(a.labels.contains(&rule.from) && b.labels.contains(&rule.to)) { continue; }
            for ag in &rule.agree {
                if r.start == r.end && ag.u == ag.v { warnings.push(format!("relationship {} is a self-loop on coordinate {}: row skipped (no consistency content)", r.id, ag.u)); continue; }
                raw_rows.push((r.id.clone(), r.ty.clone(), k, (r.start.clone(), ag.u.clone()), (r.end.clone(), ag.v.clone()), ag.gu, ag.gv));
                k += 1;
            }
        }
    }
    let mut keys: Vec<(String, String)> = raw_rows.iter().flat_map(|r| [r.3.clone(), r.4.clone()]).collect();
    keys.sort(); keys.dedup();
    for (node, coord) in keys {
        let st = &stalks[node.as_str()];
        let c = st[coord.as_str()];
        let raw = g.node(&node).and_then(|n| n.props.get(&c.prop)).cloned();
        let value = match encode(&c.encode, raw.as_ref()) {
            Enc::Value(x) => Some(x), Enc::Missing => None,
            Enc::Bad(why) => { illtyped.push(IllTyped { node: node.clone(), coord: coord.clone(), prop: c.prop.clone(), raw: raw.clone().unwrap_or(Value::Null), why }); None }
        };
        index.insert((node.clone(), coord.clone()), nodes.len());
        nodes.push(CoordNode { id: coord_id(&node, &coord), node, coord, prop: c.prop.clone(), raw, value });
    }
    let rows = raw_rows.into_iter().map(|(rel, ty, k, a, b, gu, gv)| Row { label: row_label(&rel, k), u: index[&a], v: index[&b], rel, ty, k, gu, gv }).collect();
    Ok(CoordSheaf { nodes, rows, warnings, illtyped })
}

impl CoordSheaf {
    /// frontier-sheaf/v1 spec for the core. `x` = one value per node (fill first if any is missing).
    pub fn spec(&self, x: &[f64], seed: u64) -> Value {
        let nodes: Vec<Value> = self.nodes.iter().map(|n| json!({"id": n.id, "dim": 1})).collect();
        let edges: Vec<Value> = self.rows.iter().map(|r| json!({"u": r.u, "v": r.v, "Fu": [[r.gu]], "Fv": [[r.gv]], "label": r.label})).collect();
        let xs: Vec<Value> = x.iter().map(|v| json!([v])).collect();
        // top ≥ |E| so edges_by_discord lists every edge with discord > 0 (interface analyze→localize); k = 1 and no null
        // replicates: this product reads H⁰/H¹, energy, discord and the extension, not the spectrum or the null model (P2-11)
        json!({"format": "frontier-sheaf/v1", "nodes": nodes, "edges": edges, "x": xs,
               "options": {"k": 1, "null_reps": 0, "seed": seed, "top": self.rows.len().max(10)}})
    }
    /// Connected components of the coordinate graph (union-find), as a component id per node.
    pub fn components(&self) -> Vec<usize> {
        let mut p: Vec<usize> = (0..self.nodes.len()).collect();
        fn f(p: &mut Vec<usize>, i: usize) -> usize { let mut r = i; while p[r] != r { r = p[r]; } let mut j = i; while p[j] != r { let n = p[j]; p[j] = r; j = n; } r }
        for r in &self.rows { let (a, b) = (f(&mut p, r.u), f(&mut p, r.v)); if a != b { p[a.max(b)] = a.min(b); } }
        (0..self.nodes.len()).map(|i| f(&mut p, i)).collect()
    }
}
