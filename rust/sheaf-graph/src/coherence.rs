//! 1.4 fill · 1.5 analyze · 1.6 localize. `audit : PropertyGraph × Schema → AuditReport`.
//! Fill: observed coordinates are the boundary, missing ones the interior; the core's harmonic extension gives the
//! minimiser of ‖δx‖² with its relative-H⁰ uniqueness certificate (F1–F6). Analyze: the core on the filled x. Localize:
//! the core's per-row discord (g_v·x_v − g_u·x_u)², summed per relationship, flagged above τ (L1–L5).
use crate::compile::{compile, parse_row_label, CoordSheaf};
use crate::graph::Graph;
use crate::schema::Schema;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "sheaf-graph/audit-v1";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fill { pub coord: String, pub node: String, pub prop: String, pub value: f64, pub grounded: bool,
                  /// the filled value in the property's own units (null when ungrounded: there is nothing to infer from)
                  pub decoded: Value }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowDetail {
    pub k: usize, pub u_coord: String, pub v_coord: String, pub u_raw: Option<Value>, pub v_raw: Option<Value>,
    pub u_value: f64, pub v_value: f64, pub u_filled: bool, pub v_filled: bool, pub gu: f64, pub gv: f64, pub discord: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flag { pub rel: String, pub ty: String, pub start: String, pub end: String, pub discord: f64, pub kind: &'static str, pub rows: Vec<RowDetail> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Blame { pub node: String, pub incident_discord: f64 }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub graph_nodes: usize, pub graph_rels: usize, pub coord_nodes: usize, pub rows: usize, pub components: usize,
    pub h0: usize, pub h1: usize, pub energy: f64, pub flags: usize, pub flags_observed: usize, pub flags_inferred: usize,
    pub fills: usize, pub fills_ungrounded: usize, pub h0_relative: Option<usize>, pub fill_residual_rel: Option<f64>,
    pub tau: f64, pub epsilon: f64, pub verdict: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditReport {
    pub format: &'static str, pub graph_sha256: String, pub schema_sha256: String,
    pub summary: Summary, pub flags: Vec<Flag>, pub fills: Vec<Fill>, pub blame: Vec<Blame>,
    /// per-relationship discord for every relationship that carries rows (flagged or not) — the gate compares these
    pub discord_by_rel: BTreeMap<String, f64>,
    pub warnings: Vec<String>,
    pub wording: &'static str,
}

const WORDING: &str = "Numbers are numerical linear algebra on the exact complex with certified residuals (sheaf-core ADR-008); flags are a policy threshold (tau) on them, not a proof. 'inferred' flags involve a harmonically filled value.";

/// Canonical digest of a graph (G1 provenance): sorted JSONL re-serialisation.
pub fn graph_digest(g: &Graph) -> String {
    let mut s = String::new();
    for n in &g.nodes { s.push_str(&json!({"n": n.id, "l": n.labels, "p": n.props}).to_string()); s.push('\n'); }
    for r in &g.rels { s.push_str(&json!({"r": r.id, "t": r.ty, "s": r.start, "e": r.end, "p": r.props}).to_string()); s.push('\n'); }
    crate::sha256_hex(s.as_bytes())
}

pub struct Filled { pub x: Vec<f64>, pub filled: Vec<bool>, pub grounded: Vec<bool>, pub h0_relative: Option<usize>, pub residual: Option<f64> }

/// 1.4 fill (F1–F6).
pub fn fill(cs: &CoordSheaf, seed: u64) -> Result<Filled, String> {
    let n = cs.nodes.len();
    let filled: Vec<bool> = cs.nodes.iter().map(|c| c.value.is_none()).collect();
    let comp = cs.components();
    let pinned_comps: BTreeSet<usize> = (0..n).filter(|&i| !filled[i]).map(|i| comp[i]).collect();
    let grounded: Vec<bool> = (0..n).map(|i| pinned_comps.contains(&comp[i])).collect();
    let mut x: Vec<f64> = cs.nodes.iter().map(|c| c.value.unwrap_or(0.0)).collect();
    if !filled.iter().any(|&b| b) { return Ok(Filled { x, filled, grounded, h0_relative: Some(0), residual: None }); } // F5
    if pinned_comps.is_empty() { return Ok(Filled { x, filled, grounded, h0_relative: None, residual: None }); }    // F6: nothing to ground on
    let b: Vec<Value> = (0..n).filter(|&i| !filled[i]).map(|i| json!({"node": i, "value": [x[i]]})).collect();
    let rep = crate::core_analyze(&cs.spec(&x, seed), Some(&json!({"format": "frontier-sheaf/boundary-v1", "boundary": b})))?;
    let ext = rep.extension.ok_or("core produced no extension")?;
    for v in &ext.values {
        let i = cs.nodes.iter().position(|c| c.id == v.id).ok_or_else(|| format!("core returned unknown node {}", v.id))?;
        if filled[i] { x[i] = if grounded[i] { v.value[0] } else { 0.0 }; } // F6: minimum-norm value on an unpinned part is 0
    }
    Ok(Filled { x, filled, grounded, h0_relative: ext.h0_relative, residual: Some(ext.residual_rel) })
}

/// The whole node-1 pipeline below `cohere` for one graph.
pub fn audit(g: &Graph, s: &Schema, schema_text: &str) -> Result<AuditReport, Vec<String>> {
    let cs = compile(g, s)?;
    let p = &s.policy;
    let f = fill(&cs, p.seed).map_err(|e| vec![e])?;
    let mut row_d = vec![0.0f64; cs.rows.len()];
    let (mut h0, mut h1, mut energy) = (0usize, 0usize, 0.0f64);
    if !cs.rows.is_empty() {
        let rep = crate::core_analyze(&cs.spec(&f.x, p.seed), None).map_err(|e| vec![e])?;
        h0 = rep.h0.dim; h1 = rep.h1.dim; energy = rep.energy_xlx.unwrap_or(0.0);
        let pos: BTreeMap<&str, usize> = cs.rows.iter().enumerate().map(|(i, r)| (r.label.as_str(), i)).collect();
        if rep.edges_by_discord.len() > cs.rows.len() { return Err(vec!["core listed more discord rows than edges".into()]); }
        for e in &rep.edges_by_discord {
            let Some(&i) = pos.get(e.label.as_str()) else { return Err(vec![format!("core row label {} not parsed back (C4)", e.label)]) };
            row_d[i] = e.discord;
        }
    }
    // L1 / L3 / L4 / L5
    let mut by_rel: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, r) in cs.rows.iter().enumerate() { by_rel.entry(r.rel.as_str()).or_default().push(i); }
    let mut flags = vec![]; let mut discord_by_rel = BTreeMap::new();
    let rels: BTreeMap<&str, &crate::graph::Rel> = g.rels.iter().map(|r| (r.id.as_str(), r)).collect();
    for (rel, idx) in &by_rel {
        let d: f64 = idx.iter().map(|&i| row_d[i]).sum();
        discord_by_rel.insert(rel.to_string(), d);
        if d <= p.tau { continue; }
        let r = rels[rel];
        let rows: Vec<RowDetail> = idx.iter().map(|&i| { let w = &cs.rows[i]; let (a, b) = (&cs.nodes[w.u], &cs.nodes[w.v]);
            RowDetail { k: w.k, u_coord: a.coord.clone(), v_coord: b.coord.clone(), u_raw: a.raw.clone(), v_raw: b.raw.clone(),
                        u_value: f.x[w.u], v_value: f.x[w.v], u_filled: f.filled[w.u], v_filled: f.filled[w.v], gu: w.gu, gv: w.gv, discord: row_d[i] } }).collect();
        let kind = if rows.iter().any(|x| x.u_filled || x.v_filled) { "inferred" } else { "observed" };
        flags.push(Flag { rel: rel.to_string(), ty: r.ty.clone(), start: r.start.clone(), end: r.end.clone(), discord: d, kind, rows });
    }
    flags.sort_by(|a, b| b.discord.partial_cmp(&a.discord).unwrap().then(a.rel.cmp(&b.rel)));
    let mut blame: BTreeMap<&str, f64> = BTreeMap::new();
    for (i, r) in cs.rows.iter().enumerate() { if row_d[i] > 0.0 { *blame.entry(&cs.nodes[r.u].node).or_default() += row_d[i]; *blame.entry(&cs.nodes[r.v].node).or_default() += row_d[i]; } }
    let mut blame: Vec<Blame> = blame.into_iter().map(|(n, d)| Blame { node: n.to_string(), incident_discord: d }).collect();
    blame.sort_by(|a, b| b.incident_discord.partial_cmp(&a.incident_discord).unwrap().then(a.node.cmp(&b.node)));
    let fills: Vec<Fill> = (0..cs.nodes.len()).filter(|&i| f.filled[i]).map(|i| { let c = &cs.nodes[i];
        let enc = crate::compile::stalk(s, &g.node(&c.node).map(|n| n.labels.clone()).unwrap_or_default()).ok().and_then(|st| st.get(c.coord.as_str()).map(|x| x.encode.clone()));
        let decoded = match (f.grounded[i], enc) { (true, Some(e)) => crate::schema::decode(&e, f.x[i]), _ => Value::Null };
        Fill { coord: c.id.clone(), node: c.node.clone(), prop: c.prop.clone(), value: f.x[i], grounded: f.grounded[i], decoded } }).collect();
    let comps: BTreeSet<usize> = cs.components().into_iter().collect();
    let fo = flags.iter().filter(|x| x.kind == "observed").count();
    let summary = Summary {
        graph_nodes: g.nodes.len(), graph_rels: g.rels.len(), coord_nodes: cs.nodes.len(), rows: cs.rows.len(), components: comps.len(),
        h0, h1, energy, flags: flags.len(), flags_observed: fo, flags_inferred: flags.len() - fo,
        fills: fills.len(), fills_ungrounded: fills.iter().filter(|x| !x.grounded).count(), h0_relative: f.h0_relative, fill_residual_rel: f.residual,
        tau: p.tau, epsilon: p.epsilon, verdict: if flags.is_empty() { "coherent" } else if fo > 0 { "conflicts" } else { "conflicts-inferred-only" },
    };
    Ok(AuditReport { format: FORMAT, graph_sha256: graph_digest(g), schema_sha256: crate::sha256_hex(schema_text.as_bytes()),
                     summary, flags, fills, blame, discord_by_rel, warnings: cs.warnings, wording: WORDING })
}

/// Sanity hook for C4 users outside this module.
pub fn rel_of_label(l: &str) -> Option<&str> { parse_row_label(l).map(|x| x.0) }
