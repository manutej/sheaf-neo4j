//! 1.4 fill · 1.5 analyze · 1.6 localize. `audit : PropertyGraph × Schema → AuditReport`.
//! Fill: observed coordinates are the boundary, missing ones the interior; the core's harmonic extension gives the
//! minimiser of ‖δx‖² (F1–F6). Analyze: the core on the filled x. Localize: the core's per-row discord
//! (g_v·x_v − g_u·x_u)², summed per relationship, flagged above τ (L1–L5); per component, the energy of the fill names
//! the recorded values that cannot be jointly extended (L6) — so a contradiction cannot dilute through missing values.
use crate::compile::{compile, parse_row_label, CoordSheaf, IllTyped};
use crate::graph::Graph;
use crate::schema::Schema;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "sheaf-graph/audit-v2";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fill {
    pub coord: String, pub node: String, pub prop: String, pub value: f64,
    /// some recorded value lies on this coordinate's component
    pub grounded: bool,
    /// the filled value is the only minimiser: grounded, or an unpinned component whose cycle gains force 0 (F3/F6)
    pub unique: bool,
    /// the filled value in the property's own units (null when ungrounded: there is nothing to infer from)
    pub decoded: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowDetail {
    pub k: usize, pub u_coord: String, pub v_coord: String, pub u_raw: Option<Value>, pub v_raw: Option<Value>,
    pub u_value: f64, pub v_value: f64, pub u_filled: bool, pub v_filled: bool, pub gu: f64, pub gv: f64, pub discord: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flag { pub rel: String, pub ty: String, pub start: String, pub end: String, pub discord: f64, pub kind: &'static str, pub rows: Vec<RowDetail> }

/// L6: a component whose recorded values cannot be jointly extended (fill energy > τ) although no single relationship
/// between two recorded values is flagged — the contradiction runs through filled values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentConflict { pub energy: f64, pub recorded: Vec<Pinned>, pub rels: Vec<String> }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pinned { pub coord: String, pub node: String, pub raw: Option<Value> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Blame { pub node: String, pub incident_discord: f64 }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Summary {
    pub graph_nodes: usize, pub graph_rels: usize, pub coord_nodes: usize, pub rows: usize, pub components: usize,
    pub h0: usize, pub h1: usize, pub energy: f64, pub flags: usize, pub flags_observed: usize, pub flags_inferred: usize,
    pub component_conflicts: usize, pub illtyped: usize,
    pub fills: usize, pub fills_ungrounded: usize,
    /// dim H⁰(X,B;F) from the core; None = no fill was needed, nothing was recorded, or a block exceeded the core's dense cap
    pub h0_relative: Option<usize>, pub h0_relative_note: &'static str,
    pub fill_converged: Option<bool>, pub fill_residual_rel: Option<f64>,
    pub tau: f64, pub epsilon: f64, pub verdict: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditReport {
    pub format: &'static str, pub graph_sha256: String, pub schema_sha256: String,
    pub summary: Summary, pub flags: Vec<Flag>, pub component_conflicts: Vec<ComponentConflict>, pub illtyped: Vec<IllTyped>,
    pub fills: Vec<Fill>, pub blame: Vec<Blame>,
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

pub struct Filled { pub x: Vec<f64>, pub filled: Vec<bool>, pub grounded: Vec<bool>, pub unique: Vec<bool>,
                    pub h0_relative: Option<usize>, pub converged: Option<bool>, pub residual: Option<f64>, pub comp: Vec<usize> }

/// Does a component carry a non-zero section? For scalar stalks: iff every cycle's gain product is 1 (trivial
/// holonomy). Propagate x_v = (g_u/g_v)·x_u from x_root = 1 along a spanning tree and test every row — in
/// log-magnitude and sign, so long gain chains neither overflow nor underflow (REVIEW N3). Exact-arithmetic statement
/// on the gains as given (up to a 1e-9 tolerance on summed logs); the core's h0_relative is a numerical rank — the
/// report keeps both and says which is which.
pub fn has_free_section(cs: &CoordSheaf, comp: &[usize], c: usize) -> bool {
    let n = cs.nodes.len(); let mut val: Vec<Option<(f64, bool)>> = vec![None; n]; // (ln|x|, x < 0)
    let Some(root) = (0..n).find(|&i| comp[i] == c) else { return false };
    val[root] = Some((0.0, false));
    let lg = |g: f64| (g.abs().ln(), g < 0.0);
    let rows: Vec<_> = cs.rows.iter().filter(|r| comp[r.u] == c).collect();
    let mut adj: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (k, r) in rows.iter().enumerate() { adj.entry(r.u).or_default().push(k); adj.entry(r.v).or_default().push(k); }
    let mut stack = vec![root];
    while let Some(i) = stack.pop() { for &k in adj.get(&i).map(|v| v.as_slice()).unwrap_or(&[]) { let r = rows[k];
        let (gu, gv) = (lg(r.gu), lg(r.gv));
        match (val[r.u], val[r.v]) {
            (Some((a, sa)), None) => { val[r.v] = Some((gu.0 + a - gv.0, gu.1 ^ sa ^ gv.1)); stack.push(r.v); }
            (None, Some((b, sb))) => { val[r.u] = Some((gv.0 + b - gu.0, gv.1 ^ sb ^ gu.1)); stack.push(r.u); }
            _ => {}
        } } }
    rows.iter().all(|r| { let ((a, sa), (b, sb)) = (val[r.u].unwrap(), val[r.v].unwrap()); let (gu, gv) = (lg(r.gu), lg(r.gv));
        ((gv.0 + b) - (gu.0 + a)).abs() <= 1e-9 * (1.0 + (gv.0 + b).abs()) && (gv.1 ^ sb) == (gu.1 ^ sa) })
}

/// 1.4 fill (F1–F6).
pub fn fill(cs: &CoordSheaf, seed: u64) -> Result<Filled, String> {
    let n = cs.nodes.len();
    let filled: Vec<bool> = cs.nodes.iter().map(|c| c.value.is_none()).collect();
    let comp = cs.components();
    let pinned_comps: BTreeSet<usize> = (0..n).filter(|&i| !filled[i]).map(|i| comp[i]).collect();
    let grounded: Vec<bool> = (0..n).map(|i| pinned_comps.contains(&comp[i])).collect();
    let mut free: BTreeMap<usize, bool> = BTreeMap::new();
    for i in 0..n { if filled[i] && !grounded[i] { free.entry(comp[i]).or_insert_with(|| has_free_section(cs, &comp, comp[i])); } }
    let unique: Vec<bool> = (0..n).map(|i| !filled[i] || grounded[i] || !free[&comp[i]]).collect();
    let mut x: Vec<f64> = cs.nodes.iter().map(|c| c.value.unwrap_or(0.0)).collect();
    let base = |h0, conv, res, x| Filled { x, filled: filled.clone(), grounded: grounded.clone(), unique: unique.clone(), h0_relative: h0, converged: conv, residual: res, comp: comp.clone() };
    if !filled.iter().any(|&b| b) { return Ok(base(Some(0), None, None, x)); } // F5: identity, no core call
    if pinned_comps.is_empty() { return Ok(base(None, None, None, x)); }       // F6: nothing to ground on; minimum-norm 0
    let b: Vec<Value> = (0..n).filter(|&i| !filled[i]).map(|i| json!({"node": i, "value": [x[i]]})).collect();
    let rep = crate::core_analyze(&cs.spec(&x, seed), Some(&json!({"format": "frontier-sheaf/boundary-v1", "boundary": b})))?;
    let ext = rep.extension.ok_or("core produced no extension")?;
    let pos: BTreeMap<&str, usize> = cs.nodes.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    for v in &ext.values {
        let &i = pos.get(v.id.as_str()).ok_or_else(|| format!("core returned unknown node {}", v.id))?;
        if filled[i] { x[i] = if grounded[i] { v.value[0] } else { 0.0 }; } // F6: an ungrounded value is the minimum-norm 0
    }
    Ok(base(ext.h0_relative, Some(ext.converged), Some(ext.residual_rel), x))
}

/// The whole node-1 pipeline below `cohere` for one graph.
pub fn audit(g: &Graph, s: &Schema, schema_text: &str) -> Result<AuditReport, Vec<String>> {
    let cs = compile(g, s)?;
    let p = &s.policy;
    let f = fill(&cs, p.seed).map_err(|e| vec![e])?;
    let mut warnings = cs.warnings.clone();
    if f.converged == Some(false) { warnings.push("the core's harmonic-extension solve did not converge: filled values are not certified".into()); }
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
    // L1 / L4 / L5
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
    flags.sort_by(|a, b| b.discord.total_cmp(&a.discord).then(a.rel.cmp(&b.rel)));
    // L6: per-component fill energy; a component with energy > τ and no observed flag is named by its recorded values
    let mut comp_e: BTreeMap<usize, f64> = BTreeMap::new(); let mut comp_rels: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    for (i, r) in cs.rows.iter().enumerate() { *comp_e.entry(f.comp[r.u]).or_default() += row_d[i]; comp_rels.entry(f.comp[r.u]).or_default().insert(&r.rel); }
    let observed_comps: BTreeSet<usize> = flags.iter().filter(|x| x.kind == "observed").flat_map(|fl| by_rel[fl.rel.as_str()].iter().map(|&i| f.comp[cs.rows[i].u])).collect();
    let mut component_conflicts: Vec<ComponentConflict> = comp_e.iter().filter(|(c, &e)| e > p.tau && !observed_comps.contains(c)).map(|(c, &e)| ComponentConflict {
        energy: e, rels: comp_rels[c].iter().map(|s| s.to_string()).collect(),
        recorded: (0..cs.nodes.len()).filter(|&i| f.comp[i] == *c && !f.filled[i]).map(|i| Pinned { coord: cs.nodes[i].id.clone(), node: cs.nodes[i].node.clone(), raw: cs.nodes[i].raw.clone() }).collect() }).collect();
    component_conflicts.sort_by(|a, b| b.energy.total_cmp(&a.energy).then(a.rels.cmp(&b.rels)));
    // L3: blame per graph node, recomputed from the per-row discord (same quantity as the core's per-node ranking, grouped by graph node)
    let mut blame: BTreeMap<&str, f64> = BTreeMap::new();
    for (i, r) in cs.rows.iter().enumerate() { if row_d[i] > 0.0 { *blame.entry(&cs.nodes[r.u].node).or_default() += row_d[i]; *blame.entry(&cs.nodes[r.v].node).or_default() += row_d[i]; } }
    let mut blame: Vec<Blame> = blame.into_iter().map(|(n, d)| Blame { node: n.to_string(), incident_discord: d }).collect();
    blame.sort_by(|a, b| b.incident_discord.total_cmp(&a.incident_discord).then(a.node.cmp(&b.node)));
    let fills: Vec<Fill> = (0..cs.nodes.len()).filter(|&i| f.filled[i]).map(|i| { let c = &cs.nodes[i];
        let enc = crate::compile::stalk(s, &g.node(&c.node).map(|n| n.labels.clone()).unwrap_or_default()).ok().and_then(|st| st.get(c.coord.as_str()).map(|x| x.encode.clone()));
        let decoded = match (f.grounded[i], enc) { (true, Some(e)) => crate::schema::decode(&e, f.x[i]), _ => Value::Null };
        Fill { coord: c.id.clone(), node: c.node.clone(), prop: c.prop.clone(), value: f.x[i], grounded: f.grounded[i], unique: f.unique[i], decoded } }).collect();
    let comps: BTreeSet<usize> = f.comp.iter().copied().collect();
    let fo = flags.iter().filter(|x| x.kind == "observed").count();
    let verdict = if fo > 0 { "conflicts" } else if !cs.illtyped.is_empty() { "illtyped" }
        else if !flags.is_empty() || !component_conflicts.is_empty() || energy > p.epsilon { "conflicts-inferred-only" } else { "coherent" };
    let note = match f.h0_relative { Some(_) => "core certificate", None if !f.filled.iter().any(|&b| b) => "nothing to fill",
        None if !f.grounded.iter().any(|&b| b) => "nothing recorded to ground on", None => "not computed: a block exceeded the core's dense cap" };
    let summary = Summary {
        graph_nodes: g.nodes.len(), graph_rels: g.rels.len(), coord_nodes: cs.nodes.len(), rows: cs.rows.len(), components: comps.len(),
        h0, h1, energy, flags: flags.len(), flags_observed: fo, flags_inferred: flags.len() - fo,
        component_conflicts: component_conflicts.len(), illtyped: cs.illtyped.len(),
        fills: fills.len(), fills_ungrounded: fills.iter().filter(|x| !x.grounded).count(),
        h0_relative: f.h0_relative, h0_relative_note: note, fill_converged: f.converged, fill_residual_rel: f.residual,
        tau: p.tau, epsilon: p.epsilon, verdict,
    };
    Ok(AuditReport { format: FORMAT, graph_sha256: graph_digest(g), schema_sha256: crate::sha256_hex(schema_text.as_bytes()),
                     summary, flags, component_conflicts, illtyped: cs.illtyped.clone(), fills, blame, discord_by_rel, warnings, wording: WORDING })
}

/// Sanity hook for C4 users outside this module.
pub fn rel_of_label(l: &str) -> Option<&str> { parse_row_label(l).map(|x| x.0) }
