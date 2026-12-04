//! 1.7 gate : PropertyGraph × Delta → Verdict. A write-ahead coherence check for a proposed agent write (a delta of
//! nodes/relationships, e.g. from a tool call or a CDC batch). Deterministic: a function of (base, Δ, schema, policy).
//! Γ1 empty Δ ⇒ ADMIT · Γ2 ADMIT ⇔ no witness ∧ energy(base∪Δ) − energy(base) ≤ ε, where a witness is an `observed` flag
//! in base∪Δ that touches Δ and is new or worse than in base · Γ3 a REJECT names every witness · Γ4 pure.
use crate::coherence::{audit, AuditReport, Flag};
use crate::graph::Graph;
use crate::schema::Schema;
use serde::Serialize;
use std::collections::BTreeSet;

pub const FORMAT: &str = "sheaf-graph/gate-v1";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Verdict {
    pub format: &'static str, pub decision: &'static str, pub reasons: Vec<String>,
    pub witnesses: Vec<Flag>, pub energy_before: f64, pub energy_after: f64, pub energy_delta: f64,
    pub delta_nodes: Vec<String>, pub delta_rels: Vec<String>, pub epsilon: f64, pub tau: f64,
    pub before: AuditReport, pub after: AuditReport,
}

pub fn gate(base: &Graph, delta: &Graph, s: &Schema, schema_text: &str) -> Result<Verdict, Vec<String>> {
    let merged = base.merge(delta).map_err(|e| e.into_iter().map(|x| x.to_string()).collect::<Vec<_>>())?;
    let before = audit(base, s, schema_text)?;
    let after = audit(&merged, s, schema_text)?;
    let dn: BTreeSet<&str> = delta.nodes.iter().map(|n| n.id.as_str()).collect();
    let dr: BTreeSet<&str> = delta.rels.iter().map(|r| r.id.as_str()).collect();
    let touches = |f: &Flag| dr.contains(f.rel.as_str()) || dn.contains(f.start.as_str()) || dn.contains(f.end.as_str());
    let witnesses: Vec<Flag> = after.flags.iter().filter(|f| f.kind == "observed" && touches(f)).filter(|f| {
        match before.discord_by_rel.get(&f.rel) { Some(&b) => f.discord > b + s.policy.epsilon, None => true } // new or worse
    }).cloned().collect();
    let (eb, ea) = (before.summary.energy, after.summary.energy);
    let mut reasons = vec![];
    for w in &witnesses { for r in &w.rows { if r.discord > 0.0 {
        reasons.push(format!("{} ({} -[{}]-> {}): {} = {} disagrees with {} = {} (discord {:.6})", w.rel, w.start, w.ty, w.end,
            r.u_coord, show(&r.u_raw, r.u_value), r.v_coord, show(&r.v_raw, r.v_value), r.discord));
    } } }
    if ea - eb > s.policy.epsilon { reasons.push(format!("total inconsistency energy rises by {:.6} (> epsilon {})", ea - eb, s.policy.epsilon)); }
    let decision = if reasons.is_empty() { "ADMIT" } else { "REJECT" };
    Ok(Verdict { format: FORMAT, decision, reasons, witnesses, energy_before: eb, energy_after: ea, energy_delta: ea - eb,
                 delta_nodes: dn.iter().map(|s| s.to_string()).collect(), delta_rels: dr.iter().map(|s| s.to_string()).collect(),
                 epsilon: s.policy.epsilon, tau: s.policy.tau, before, after })
}

fn show(raw: &Option<serde_json::Value>, v: f64) -> String { match raw { Some(r) => r.to_string(), None => format!("{v:.4} (filled)") } }
