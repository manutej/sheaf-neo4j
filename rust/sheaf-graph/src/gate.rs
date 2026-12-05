//! 1.7 gate : PropertyGraph × Delta → Verdict. A write-ahead coherence check for a proposed agent write (a delta of
//! nodes/relationships, e.g. from a tool call or a CDC batch). Deterministic: a function of (base, Δ, schema, policy).
//! Γ1 empty Δ ⇒ ADMIT · Γ2 ADMIT ⇔ no witness ∧ energy(base∪Δ) − energy(base) ≤ ε · Γ3 every REJECT names something
//! · Γ4 pure. Witnesses: (a) an unreadable value on any schema coordinate of a Δ node, or any unreadable value new to the
//! complex after Δ; (b) an `observed` flag touching Δ that is new or worse than in base — a relationship whose endpoints
//! or type changed under the same id counts as new; (c) a component conflict (L6) touching Δ that is new, or whose
//! energy rose by more than ε over every predecessor sharing a recorded coordinate; (d) when only the energy rule
//! fires, the relationships whose discord rose.
use crate::coherence::{audit, AuditReport, ComponentConflict, Flag};
use crate::compile::IllTyped;
use crate::graph::Graph;
use crate::schema::Schema;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "sheaf-graph/gate-v2";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub format: &'static str, pub decision: &'static str, pub reasons: Vec<String>,
    pub witnesses: Vec<Flag>, pub illtyped: Vec<IllTyped>, pub component_witnesses: Vec<ComponentConflict>,
    pub energy_before: f64, pub energy_after: f64, pub energy_delta: f64,
    pub delta_nodes: Vec<String>, pub delta_rels: Vec<String>, pub epsilon: f64, pub tau: f64,
    pub before: AuditReport, pub after: AuditReport,
}

fn show(raw: &Option<serde_json::Value>, v: f64) -> String { match raw { Some(r) => r.to_string(), None => format!("{v:.4} (filled)") } }

pub fn gate(base: &Graph, delta: &Graph, s: &Schema, schema_text: &str) -> Result<Verdict, Vec<String>> {
    let merged = base.merge(delta).map_err(|e| e.into_iter().map(|x| x.to_string()).collect::<Vec<_>>())?;
    let before = audit(base, s, schema_text)?;
    let after = audit(&merged, s, schema_text)?;
    let eps = s.policy.epsilon;
    let dn: BTreeSet<&str> = delta.nodes.iter().map(|n| n.id.as_str()).collect();
    let dr: BTreeSet<&str> = delta.rels.iter().map(|r| r.id.as_str()).collect();
    let sig = |g: &Graph| -> BTreeMap<String, (String, String, String)> { g.rels.iter().map(|r| (r.id.clone(), (r.start.clone(), r.end.clone(), r.ty.clone()))).collect() };
    let (sb, sa) = (sig(base), sig(&merged));
    let touches = |f: &Flag| dr.contains(f.rel.as_str()) || dn.contains(f.start.as_str()) || dn.contains(f.end.as_str());
    let witnesses: Vec<Flag> = after.flags.iter().filter(|f| f.kind == "observed" && touches(f)).filter(|f| {
        let same = sb.get(&f.rel).is_some() && sb.get(&f.rel) == sa.get(&f.rel);
        match (same, before.discord_by_rel.get(&f.rel)) { (true, Some(&b)) => f.discord > b + eps, _ => true } // new, re-pointed, or worse
    }).cloned().collect();
    // (a) ill-typed witnesses (REVIEW N1): every schema coordinate of a Δ node, in a row or not; and every ill-typed
    // value that is new to the complex after Δ, whoever wrote it (a value written earlier can be pulled in by a new edge)
    let mut illtyped: Vec<IllTyped> = vec![];
    for n in &delta.nodes { if let Ok(st) = crate::compile::stalk(s, &n.labels) { for (coord, c) in st {
        if let crate::schema::Enc::Bad(why) = crate::schema::encode(&c.encode, n.props.get(&c.prop)) {
            illtyped.push(IllTyped { node: n.id.clone(), coord: coord.to_string(), prop: c.prop.clone(), raw: n.props.get(&c.prop).cloned().unwrap_or_default(), why }); } } } }
    let had: BTreeSet<(String, String)> = before.illtyped.iter().map(|x| (x.node.clone(), x.coord.clone())).collect();
    for x in &after.illtyped { if !had.contains(&(x.node.clone(), x.coord.clone())) && !illtyped.iter().any(|y| y.node == x.node && y.coord == x.coord) { illtyped.push(x.clone()); } }
    // (c) component witnesses, matched to their predecessor by any shared recorded coordinate (REVIEW N4): touching an
    // old contradiction is not blamed unless its energy rises by more than ε
    let coords = |c: &ComponentConflict| -> BTreeSet<String> { c.recorded.iter().map(|p| p.coord.clone()).collect() };
    let component_witnesses: Vec<ComponentConflict> = after.component_conflicts.iter().filter(|c|
        c.recorded.iter().any(|p| dn.contains(p.node.as_str())) || c.rels.iter().any(|r| dr.contains(r.as_str())))
        .filter(|c| { let mine = coords(c);
            let prev = before.component_conflicts.iter().filter(|b| !coords(b).is_disjoint(&mine)).map(|b| b.energy).fold(None, |m: Option<f64>, e| Some(m.map_or(e, |m| m.max(e))));
            prev.map_or(true, |e| c.energy > e + eps) }).cloned().collect();
    let (eb, ea) = (before.summary.energy, after.summary.energy);
    let mut reasons = vec![];
    for x in &illtyped { reasons.push(format!("{} {} = {} cannot be read as {} ({}): an unreadable value is never treated as absent", x.node, x.prop, x.raw, x.coord, x.why)); }
    for w in &witnesses { for r in &w.rows { if r.discord > 0.0 {
        reasons.push(format!("{} ({} -[{}]-> {}): {} = {} disagrees with {} = {} (discord {:e})", w.rel, w.start, w.ty, w.end,
            r.u_coord, show(&r.u_raw, r.u_value), r.v_coord, show(&r.v_raw, r.v_value), r.discord));
    } } }
    for c in &component_witnesses {
        let rec: Vec<String> = c.recorded.iter().map(|p| format!("{} = {}", p.coord, p.raw.as_ref().map(|v| v.to_string()).unwrap_or_default())).collect();
        reasons.push(format!("recorded values {} cannot be jointly extended through the filled values between them (component energy {:e})", rec.join(", "), c.energy));
    }
    if ea - eb > eps {
        reasons.push(format!("total inconsistency energy rises by {:e} (> epsilon {:e})", ea - eb, eps));
        if witnesses.is_empty() && component_witnesses.is_empty() && illtyped.is_empty() {
            // Γ3 (REVIEW N5): energy is the sum of relationship discords, so a rise means some relationship got worse; name them
            let mut worse: Vec<(f64, &str)> = after.discord_by_rel.iter().map(|(r, &d)| (d - before.discord_by_rel.get(r).copied().unwrap_or(0.0), r.as_str())).filter(|(x, _)| *x > 0.0).collect();
            worse.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
            let named: Vec<String> = worse.iter().take(5).map(|(x, r)| format!("{r} (+{x:e})")).collect();
            reasons.push(format!("relationships whose discord rose (largest first, each below tau): {}", named.join(", ")));
        }
    }
    let decision = if reasons.is_empty() { "ADMIT" } else { "REJECT" };
    Ok(Verdict { format: FORMAT, decision, reasons, witnesses, illtyped, component_witnesses, energy_before: eb, energy_after: ea, energy_delta: ea - eb,
                 delta_nodes: dn.iter().map(|s| s.to_string()).collect(), delta_rels: dr.iter().map(|s| s.to_string()).collect(),
                 epsilon: eps, tau: s.policy.tau, before, after })
}
