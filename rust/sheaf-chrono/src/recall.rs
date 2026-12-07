//! recall : Log × subject × attr × V × T × trust → Recall (SPEC 1.7). Values and tags come from the Claims view, so
//! what a reader is told does not depend on which claim the gate saw first (G-NOFWW); a fill comes only from the
//! Accepted view, from a block neither in conflict nor over budget, and only as a recommendation (G-NOFAB).
//! Tags: clean · flagged (block in conflict, unreadable value, or every supporter quarantined — "held") · contested ·
//! filled-recommendation · unknown. Trust orders the claims and breaks a silent structure's tie; nothing else (G-TRUST).
use crate::audit::audit;
use crate::engine::Cache;
use crate::fact::Fact;
use crate::fact::{Log, Stamp};
use crate::view::{as_of_facts, claim, region, Claim, View};
use serde::Serialize;
use serde_json::Value;
use sheaf_graph::schema::Schema;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recall {
    pub subject: String,
    pub attr: String,
    pub v: i64,
    pub t: Option<Stamp>,
    pub value: Value,
    pub tag: &'static str,
    pub reason: String,
    /// true iff an agree row constrains this coordinate
    pub checked: bool,
    pub claims: Vec<Claim>,
    pub provenance: Vec<Claim>,
    pub recommendation: Option<Value>,
    pub witness: Option<(String, String)>,
    pub omega: Option<f64>,
}

pub type Trust = BTreeMap<String, i64>;

#[allow(clippy::too_many_arguments)] // the query is a point (subject, attr, V, T) plus its context; Store::recall is the narrow entry
pub fn recall(
    log: &Log,
    s: &Schema,
    schema_text: &str,
    subject: &str,
    attr: &str,
    v: i64,
    t: Option<&Stamp>,
    trust: &Trust,
    cache: &Cache,
) -> Result<Recall, Vec<String>> {
    let tau = s.policy.tau;
    // a key's block lies inside the subject's region (rule-bearing relationships only): read that, not the whole log
    let reg = region(
        log.facts(),
        &[],
        &BTreeSet::from([subject.to_string()]),
        &|ty: &str| s.relations.contains_key(ty),
    );
    let facts: Vec<Fact> = log
        .facts()
        .iter()
        .filter(|f| reg.contains(&f.subject))
        .cloned()
        .collect();
    let cl = as_of_facts(&facts, &[], v, t, View::Claims);
    let ac = as_of_facts(&facts, &[], v, t, View::Accepted);
    let (ca, aa) = (
        audit(&cl, s, schema_text, cache)?,
        audit(&ac, s, schema_text, cache)?,
    );
    let key = (subject.to_string(), attr.to_string());
    let coord = |a: &crate::audit::AuditV2| -> Option<(String, bool)> {
        a.coord_block
            .iter()
            .find(|(id, _)| id.rsplit_once('.').is_some_and(|(n, _)| n == subject))
            .and_then(|_| snap_coord(a, subject, attr, &cl.graph, s))
    };
    let rank = |c: &Claim| -(trust.get(&c.agent).copied().unwrap_or(0));
    let mut claims: Vec<Claim> = if let Some(ct) = cl
        .contested
        .iter()
        .find(|c| c.subject == subject && c.attr == attr)
    {
        ct.claims.clone()
    } else {
        cl.provenance
            .get(&key)
            .map(|ids| ids.iter().filter_map(|id| log.get(id)).map(claim).collect())
            .unwrap_or_default()
    };
    claims.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(a.agent.cmp(&b.agent))
            .then(a.fact.cmp(&b.fact))
    });
    // every coordinate that reads the property: the worst block among them speaks (P2-3)
    let block_in = |a: &crate::audit::AuditV2| {
        let _ = &coord;
        snap_coords(a, subject, attr, &cl.graph, s)
            .into_iter()
            .filter_map(|(k, _)| a.blocks.get(&k).map(|b| (k.clone(), *b)))
            .max_by(|x, y| (x.1 .0).total_cmp(&y.1 .0))
    };
    let contested = cl
        .contested
        .iter()
        .any(|c| c.subject == subject && c.attr == attr);
    let recommendation_from = |a: &crate::audit::AuditV2, contested_rec: bool| -> Option<Value> {
        if contested_rec {
            if let Some(r) = a
                .recommendations
                .iter()
                .find(|r| r.subject == subject && r.attr == attr)
            {
                if let Some(nc) = &r.nearest_claim {
                    return Some(nc.value.clone());
                }
            }
        }
        let f = a
            .fills
            .iter()
            .find(|f| f.node == subject && f.prop == attr && f.grounded)?;
        let (w, _, st) = a.blocks.get(&f.block)?;
        if w * w > tau || *st != "ok" {
            return None;
        }
        Some(f.decoded.clone())
    };
    let cb = block_in(&ca);
    let conflict = ca
        .conflicts
        .iter()
        .find(|c| cb.as_ref().is_some_and(|(k, _)| &c.block == k));
    let unreadable = ca
        .illtyped
        .iter()
        .find(|x| x.node == subject && x.prop == attr);
    let (value, tag, reason, rec) = if contested {
        // the structure's recommendation: the claim nearest to what the Claims-view fill favours; trust breaks a silent tie
        let rec = recommendation_from(&ca, true).or_else(|| {
            claims
                .first()
                .map(|c| c.value.clone())
                .filter(|_| !trust.is_empty())
        });
        (
            Value::Null,
            "contested",
            format!("{} claims disagree; no value is served", claims.len()),
            rec,
        )
    } else if !claims.is_empty() {
        let v0 = claims[0].value.clone();
        if let Some(c) = conflict {
            (
                v0,
                "flagged",
                format!(
                    "its block is in conflict (ω {:e}); witness pair {:?}",
                    c.omega, c.witness
                ),
                None,
            )
        } else if let Some(x) = unreadable {
            (
                v0,
                "flagged",
                format!("the recorded value cannot be read: {}", x.why),
                None,
            )
        } else if claims.iter().all(|c| c.quarantined) {
            (
                v0,
                "flagged",
                "held: every supporting claim is quarantined".to_string(),
                None,
            )
        } else {
            (v0, "clean", String::new(), None)
        }
    } else if let Some(r) = recommendation_from(&aa, false) {
        (
            Value::Null,
            "filled-recommendation",
            "no claim; this is what the surrounding accepted structure implies".to_string(),
            Some(r),
        )
    } else {
        (Value::Null, "unknown", String::new(), None)
    };
    Ok(Recall {
        subject: subject.into(),
        attr: attr.into(),
        v,
        t: t.cloned(),
        value,
        tag,
        reason,
        checked: cb.is_some(),
        provenance: claims.clone(),
        claims,
        recommendation: rec,
        witness: conflict.and_then(|c| c.witness.clone()),
        omega: cb.map(|(_, b)| b.0),
    })
}

/// The (block key, recorded?) of every coordinate that reads `attr` on `subject` and that an agree row constrains.
fn snap_coords(
    a: &crate::audit::AuditV2,
    subject: &str,
    attr: &str,
    g: &sheaf_graph::graph::Graph,
    s: &Schema,
) -> Vec<(String, bool)> {
    let Some(labels) = g.node(subject).map(|n| n.labels.clone()) else {
        return vec![];
    };
    let Ok(st) = sheaf_graph::compile::stalk(s, &labels) else {
        return vec![];
    };
    st.iter()
        .filter(|(_, c)| c.prop == attr)
        .filter_map(|(k, _)| {
            a.coord_block
                .get(&sheaf_graph::compile::coord_id(subject, k))
                .cloned()
        })
        .collect()
}
/// The (block key, recorded?) of the coordinate that carries `attr` on `subject`, if any agree row constrains it.
fn snap_coord(
    a: &crate::audit::AuditV2,
    subject: &str,
    attr: &str,
    g: &sheaf_graph::graph::Graph,
    s: &Schema,
) -> Option<(String, bool)> {
    let labels = g.node(subject).map(|n| n.labels.clone())?;
    let st = sheaf_graph::compile::stalk(s, &labels).ok()?;
    let coord = st
        .iter()
        .find(|(_, c)| c.prop == attr)
        .map(|(k, _)| k.to_string())?;
    a.coord_block
        .get(&sheaf_graph::compile::coord_id(subject, &coord))
        .cloned()
}
