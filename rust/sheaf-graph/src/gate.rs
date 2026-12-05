//! 1.7 gate : PropertyGraph × Delta → Verdict. A write-ahead coherence check for a proposed agent write (a delta of
//! nodes/relationships, e.g. from a tool call or a CDC batch). Deterministic: a function of (base, Δ, schema, policy).
//! Γ1 empty Δ ⇒ ADMIT · Γ2 ADMIT ⇔ no witness ∧ energy(base∪Δ) − energy(base) ≤ ε · Γ3 every REJECT names at least
//! one witness · Γ4 pure. Witnesses: (a) an ill-typed recorded value on a node of Δ (a value the schema cannot read is
//! never treated as absent); (b) an `observed` flag touching Δ that is new or worse than in base — a relationship whose
//! endpoints or type changed under the same id counts as new; (c) a component conflict (L6) touching Δ that is new or
//! worse, named by its recorded values; (d) when only the energy rule fires, the relationships of Δ that carry rows.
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
    let illtyped: Vec<IllTyped> = after.illtyped.iter().filter(|x| dn.contains(x.node.as_str())).cloned().collect();
    let key = |c: &ComponentConflict| -> BTreeSet<String> { c.recorded.iter().map(|p| p.coord.clone()).collect() };
    let prev: BTreeMap<BTreeSet<String>, f64> = before.component_conflicts.iter().map(|c| (key(c), c.energy)).collect();
    let component_witnesses: Vec<ComponentConflict> = after.component_conflicts.iter().filter(|c|
        c.recorded.iter().any(|p| dn.contains(p.node.as_str())) || c.rels.iter().any(|r| dr.contains(r.as_str())))
        .filter(|c| prev.get(&key(c)).map_or(true, |&e| c.energy > e + eps)).cloned().collect();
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
            let mine: Vec<&str> = after.discord_by_rel.keys().map(|s| s.as_str()).filter(|r| dr.contains(r)).collect();
            let touching: Vec<String> = after.flags.iter().filter(|f| touches(f)).map(|f| f.rel.clone()).collect();
            reasons.push(format!("relationships of the delta that carry agreement rows: {:?}; flags touching the delta: {:?}", mine, touching));
        }
    }
    let decision = if reasons.is_empty() { "ADMIT" } else { "REJECT" };
    Ok(Verdict { format: FORMAT, decision, reasons, witnesses, illtyped, component_witnesses, energy_before: eb, energy_after: ea, energy_delta: ea - eb,
                 delta_nodes: dn.iter().map(|s| s.to_string()).collect(), delta_rels: dr.iter().map(|s| s.to_string()).collect(),
                 epsilon: eps, tau: s.policy.tau, before, after })
}
