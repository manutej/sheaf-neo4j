//! gate : Log × Δ → Certificate ; commit : Log × Δ × Certificate → Log (SPEC 1.5). The gate is a commit protocol.
//! Verdict rule GAMMA-JUDGE, per met valid cell, on the Accepted view before (basis) and after (basis + Δ). Every
//! after-block whose content changed is judged against its predecessors (before-blocks sharing a coordinate with it),
//! pair by pair (GAMMA-NOCREDIT): a recorded coordinate belongs to the predecessor it was recorded in, or is new.
//!   Q1 a new conflict: a pair across predecessors or with new evidence has ω² > τ, or a coherent predecessor's own
//!      pairs now exceed τ · Q2 an unresolved conflict: a predecessor in conflict whose own pairs do not get strictly
//!      better · Q3 a key of Δ's subjects contested after and not before (incl. a subject claimed as node and
//!      relationship) · Q4 Δ retracts or supersedes another agent's fact · Q5 an unreadable value on a subject of Δ or
//!      new to the snapshot · Q6 a conflict hidden by structure: a before-block in conflict holding a subject of Δ
//!      whose witness pair no longer meets in one after-block, while the evidence on its old structure still disagrees
//!      · Q7 a touched block over budget.
//! No reason anywhere: ADMIT-SUPERSEDING if Δ displaces a surviving fact (listed), else ADMIT; CHECKED-NOTHING when no
//! agree row judged the delta, PARTLY-CHECKED when some keys were not judged. QUARANTINE commits Δ with
//! quarantined = true: kept, attributed, reported (GAMMA-QUAR).
//! Cells: elementary intervals of the breakpoints of all accepted facts of the region and of Δ that meet Δ (or what it
//! retracts / supersedes); judged at their left end; adjacent cells with equal content merge into runs.
//! Facts already accepted in the log are no-ops of Δ; facts already present but held (quarantined) are judged as part
//! of Δ, and a re-send never releases them (they are listed in `held`).
use crate::audit::{audit_full, AuditV2};
use crate::engine::{self, Block, Cache, Work, ENGINE_VERSION};
use crate::fact::{Fact, Log, Op, Stamp, FOREVER};
use crate::view::{as_of_facts, breakpoints, region, same_value, View};
use serde::Serialize;
use sheaf_graph::schema::Schema;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub const FORMAT: &str = "sheaf-chrono/certificate-v2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Verdict {
    #[serde(rename = "ADMIT")]
    Admit,
    #[serde(rename = "ADMIT-SUPERSEDING")]
    AdmitSuperseding,
    #[serde(rename = "QUARANTINE")]
    Quarantine,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockCheck {
    pub after: String,
    pub before: Vec<String>,
    pub omega_before: f64,
    pub omega_after: f64,
    pub o_before: f64,
    pub o_after: f64,
    pub ok: bool,
    pub reason: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run {
    pub v_from: i64,
    pub v_to: i64,
    pub blocks: Vec<BlockCheck>,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Certificate {
    /// sha256 of the body, set by `gate` only: a certificate cannot be built outside this crate (private field), and a
    /// changed public field breaks the seal, so `commit` refuses it (HOLE-API, sealed)
    #[serde(skip)]
    seal: String,
    pub format: &'static str,
    pub engine: &'static str,
    pub basis: Option<Stamp>,
    pub basis_digest: String,
    pub delta_digest: String,
    pub schema_sha256: String,
    pub tau: f64,
    pub principal: String,
    pub verdict: Verdict,
    pub checked_nothing: bool,
    pub reasons: Vec<String>,
    pub runs: Vec<Run>,
    /// accepted facts on Δ's keys that Δ displaces (supersede, retract, same-agent overlap)
    pub displaced: Vec<String>,
    /// what an admitted delta did to a block already in conflict ("resolved by retraction", "lowered") (GAMMA-ERASE)
    pub notes: Vec<String>,
    /// keys of Δ that no agree row judged
    pub unjudged_keys: Vec<(String, String)>,
    pub new_facts: usize,
    pub already_present: usize,
    /// facts of Δ already in the log and still quarantined: a re-send judges them again but never releases them
    pub held: Vec<String>,
    /// subjects whose later change invalidates this certificate
    pub region: Vec<String>,
    #[serde(skip)]
    pub work: Work,
}
impl Certificate {
    pub fn body(&self) -> String {
        serde_json::to_string(self).unwrap()
    }
}

pub fn delta_digest(delta: &[Fact]) -> String {
    let mut ids: Vec<String> = delta.iter().map(|f| f.content_id()).collect();
    ids.sort();
    ids.dedup();
    sheaf_graph::sha256_hex(ids.join(",").as_bytes())
}

fn add_work(w: &mut Work, a: &Work) {
    w.blocks += a.blocks;
    w.solved += a.solved;
    w.cache_hits += a.cache_hits;
    w.cg_iterations += a.cg_iterations;
    w.coords += a.coords;
    w.rows += a.rows;
    w.over_budget += a.over_budget;
}

/// subjects of each block, from an audit
fn subjects_by_block(a: &AuditV2) -> BTreeMap<String, BTreeSet<String>> {
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (s, ks) in &a.blocks_of_subject {
        for k in ks {
            m.entry(k.clone()).or_default().insert(s.clone());
        }
    }
    m
}
/// coordinates of each block: predecessors share a coordinate, never merely a node (a node's coordinates can sit in
/// different blocks; sharing a node is no evidence that two blocks are one)
fn coords_by_block(a: &AuditV2) -> BTreeMap<String, BTreeSet<String>> {
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (c, (k, _)) in &a.coord_block {
        m.entry(k.clone()).or_default().insert(c.clone());
    }
    m
}
fn node_of(cid: &str) -> &str {
    cid.rsplit_once('.').map(|x| x.0).unwrap_or(cid)
}
/// Is Δ's key (subject, attr) a coordinate some agree row constrains in this snapshot? (@rel: is the relationship a row;
/// @labels: does the subject carry any constrained coordinate)
fn key_judged(
    a: &AuditV2,
    nodes_with_coords: &HashSet<&str>,
    g: &sheaf_graph::graph::Graph,
    s: &Schema,
    subject: &str,
    attr: &str,
) -> bool {
    match attr {
        "@rel" => a.blocks_of_subject.contains_key(subject),
        "@labels" => nodes_with_coords.contains(subject),
        _ => g
            .node(subject)
            .and_then(|n| sheaf_graph::compile::stalk(s, &n.labels).ok())
            .is_some_and(|st| {
                st.iter().any(|(k, c)| {
                    c.prop == attr
                        && a.coord_block
                            .contains_key(&sheaf_graph::compile::coord_id(subject, k))
                })
            }),
    }
}
fn list(rec: &[(String, Option<serde_json::Value>)]) -> String {
    rec.iter()
        .map(|(id, raw)| {
            format!(
                "{id} = {}",
                raw.as_ref().map(|v| v.to_string()).unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}
fn short(k: &str) -> &str {
    &k[..12.min(k.len())]
}

pub fn gate(
    log: &Log,
    delta: &[Fact],
    s: &Schema,
    schema_text: &str,
    cache: &Cache,
    wall: i64,
) -> Result<Certificate, Vec<String>> {
    // GAMMA-PRINCIPAL: one agent per delta
    let agents: BTreeSet<&str> = delta.iter().map(|f| f.agent.as_str()).collect();
    if agents.len() > 1 {
        return Err(vec![format!(
            "a delta speaks for one principal; this one mixes agents {:?}",
            agents
        )]);
    }
    let principal = agents.into_iter().next().unwrap_or("").to_string();
    let basis = log.head().cloned();
    let present: Vec<&Fact> = delta
        .iter()
        .filter_map(|f| log.get(&f.content_id()))
        .collect();
    let held_ids: BTreeSet<String> = present
        .iter()
        .filter(|f| f.quarantined)
        .map(|f| f.id.clone())
        .collect();
    let staged = log.stage(delta.to_vec(), wall)?;
    let head_after = staged
        .last()
        .map(|f| f.stamp().clone())
        .or_else(|| basis.clone());
    // Δ = facts not yet in the log + facts present but held; facts already accepted are part of the base (P1-1)
    let delta_facts: Vec<&Fact> = present
        .iter()
        .copied()
        .filter(|f| f.quarantined)
        .chain(staged.iter())
        .collect();
    let delta_accepted: Vec<Fact> = delta_facts
        .iter()
        .map(|f| Fact {
            quarantined: false,
            ..(*f).clone()
        })
        .collect();
    let mut subj: BTreeSet<String> = BTreeSet::new();
    for f in &delta_facts {
        subj.insert(f.subject.clone());
        if f.attr == "@rel" {
            for k in ["start", "end"] {
                if let Some(x) = f.value.get(k).and_then(|x| x.as_str()) {
                    subj.insert(x.to_string());
                }
            }
        }
        if let Some(t) = f.target.as_ref().and_then(|t| log.get(t)) {
            subj.insert(t.subject.clone());
        }
    }
    let follow = |t: &str| s.relations.contains_key(t);
    let reg = region(log.facts(), &staged, &subj, &follow);
    let base_region: Vec<Fact> = log
        .facts()
        .iter()
        .filter(|f| reg.contains(&f.subject) && !held_ids.contains(&f.id))
        .cloned()
        .collect();
    let tau = s.policy.tau;
    let mut reasons_global: Vec<String> = vec![];
    for f in &delta_facts {
        if let (Op::Retract | Op::Supersede, Some(t)) =
            (f.op, f.target.as_ref().and_then(|t| log.get(t)))
        {
            if t.agent != f.agent {
                reasons_global.push(format!("Q4 {} {:?}s fact {} of agent {} ({} {} = {}): another agent's evidence is never removed or replaced by a write", f.agent, f.op, t.id, t.agent, t.subject, t.attr, t.value));
            }
        }
    }
    // met cells (GAMMA-CELLS)
    let mut cuts: BTreeSet<i64> = breakpoints(
        base_region
            .iter()
            .filter(|f| !f.quarantined)
            .chain(delta_facts.iter().copied()),
    )
    .into_iter()
    .collect();
    let spans: Vec<(i64, i64)> = delta_facts
        .iter()
        .map(|f| match f.target.as_ref().and_then(|t| log.get(t)) {
            Some(t) if f.op != Op::Assert => (f.vf.min(t.vf), f.vt.max(t.vt)),
            _ => (f.vf, f.vt),
        })
        .collect();
    for &(a, _) in &spans {
        cuts.insert(a);
    }
    let cuts: Vec<i64> = cuts.into_iter().collect();
    let mut met: Vec<(i64, i64)> = vec![];
    for (i, &a) in cuts.iter().enumerate() {
        let b = cuts.get(i + 1).cloned().unwrap_or(FOREVER);
        if a < b && spans.iter().any(|&(x, y)| a < y && x < b) {
            met.push((a, b));
        }
    }
    let keys: BTreeSet<(String, String)> = delta_facts
        .iter()
        .map(|f| (f.subject.clone(), f.attr.clone()))
        .collect();
    let retracts = delta_facts.iter().any(|f| f.op == Op::Retract);
    let removes: BTreeSet<(String, String)> = delta_facts
        .iter()
        .filter(|f| f.op != Op::Assert)
        .map(|f| (f.subject.clone(), f.attr.clone()))
        .collect();
    let mut work = Work::default();
    let mut displaced: BTreeSet<String> = BTreeSet::new();
    let mut cas_region: BTreeSet<String> = subj.clone();
    let mut judged_keys: BTreeSet<(String, String)> = BTreeSet::new();
    let mut cells: Vec<(i64, i64, Vec<BlockCheck>, Vec<String>)> = vec![];
    let mut notes: BTreeSet<String> = BTreeSet::new();
    for &(v, vto) in &met {
        let sb = as_of_facts(&base_region, &[], v, basis.as_ref(), View::Accepted);
        let sa = as_of_facts(
            &base_region,
            &delta_accepted,
            v,
            head_after.as_ref(),
            View::Accepted,
        );
        let (ab, blocks_b, res_b) = audit_full(&sb, s, schema_text, cache)?;
        let (aa, blocks_a, res_a) = audit_full(&sa, s, schema_text, cache)?;
        add_work(&mut work, &ab.work);
        add_work(&mut work, &aa.work);
        let mut rs: Vec<String> = vec![];
        let mut checks = vec![];
        // Q3 contests (properties, structure, and a subject claimed both as node and relationship)
        let old: BTreeSet<(String, String)> = sb
            .contested
            .iter()
            .map(|c| (c.subject.clone(), c.attr.clone()))
            .collect();
        for c in &sa.contested {
            if subj.contains(&c.subject) && !old.contains(&(c.subject.clone(), c.attr.clone())) {
                rs.push(format!(
                    "Q3 {} {}: agents disagree ({})",
                    c.subject,
                    c.attr,
                    c.claims
                        .iter()
                        .map(|k| format!(
                            "{} (fact {}, {}) says {}",
                            k.agent, k.fact, k.source, k.value
                        ))
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
        }
        // Q5 unreadable values
        let old_ill: BTreeSet<(String, String)> = ab
            .illtyped
            .iter()
            .map(|x| (x.node.clone(), x.coord.clone()))
            .collect();
        for x in &aa.illtyped {
            if subj.contains(&x.node) || !old_ill.contains(&(x.node.clone(), x.coord.clone())) {
                rs.push(format!(
                    "Q5 {} {} = {} cannot be read ({})",
                    x.node, x.prop, x.raw, x.why
                ));
            }
        }
        let (bb, ba) = (subjects_by_block(&ab), subjects_by_block(&aa));
        let (cb, ca) = (coords_by_block(&ab), coords_by_block(&aa));
        let nwc_a: HashSet<&str> = aa.coord_block.keys().map(|c| node_of(c)).collect();
        let nwc_b: HashSet<&str> = ab.coord_block.keys().map(|c| node_of(c)).collect();
        for k in &keys {
            if key_judged(&aa, &nwc_a, &sa.graph, s, &k.0, &k.1)
                || key_judged(&ab, &nwc_b, &sb.graph, s, &k.0, &k.1)
            {
                judged_keys.insert(k.clone());
            }
        }
        let pred_ix: HashMap<&str, usize> = blocks_b
            .iter()
            .enumerate()
            .map(|(i, b)| (b.key.as_str(), i))
            .collect();
        // per changed after-block (Q1, Q2, Q7), pair by pair
        for (bk, rk) in blocks_a.iter().zip(&res_a) {
            let k = &rk.key;
            let Some(subs) = ba.get(k) else { continue };
            if !subs.iter().any(|x| subj.contains(x)) || ab.blocks.contains_key(k) {
                continue;
            } // untouched, or content unchanged
            cas_region.extend(subs.iter().cloned());
            let mine = ca.get(k).cloned().unwrap_or_default();
            let preds: Vec<String> = cb
                .iter()
                .filter(|(_, c2)| !c2.is_disjoint(&mine))
                .map(|(k2, _)| k2.clone())
                .collect();
            for k2 in &preds {
                cas_region.extend(bb[k2].iter().cloned());
            }
            let wb = preds.iter().map(|k2| ab.blocks[k2].0).fold(0.0, f64::max);
            let ob: f64 = preds.iter().map(|k2| ab.blocks[k2].1).sum();
            let (wa, oa, st) = aa.blocks[k];
            let mut why: Vec<String> = vec![];
            let wit = aa
                .conflicts
                .iter()
                .find(|c| &c.block == k)
                .map(|c| {
                    format!(
                        "; witness pair {:?} = {:?}; recorded values {}",
                        c.witness,
                        c.witness_raw,
                        list(&c.recorded)
                    )
                })
                .unwrap_or_default();
            if st != "ok" {
                why.push(format!("Q7 block {} is over budget", short(k)));
            } else {
                // group: the predecessor each recorded coordinate was recorded in
                let group: Vec<Option<usize>> = bk
                    .nodes
                    .iter()
                    .map(|n| {
                        n.value?;
                        match ab.coord_block.get(&n.id) {
                            Some((k2, true)) => preds.iter().position(|p| p == k2),
                            _ => None,
                        }
                    })
                    .collect();
                match engine::omega_split(bk, &rk.x, &group) {
                    Some((within, cross)) => {
                        if cross * cross > tau {
                            why.push(format!("Q1 block {}: new disagreement across what was apart or with new evidence (ω {:e}){wit}", short(k), cross));
                        }
                        for (gi, p) in preds.iter().enumerate() {
                            let w_p = ab.blocks[p].0;
                            let w = within.get(&gi).copied().unwrap_or(0.0);
                            if w_p * w_p <= tau && w * w > tau {
                                why.push(format!("Q1 block {} was coherent (ω {:e}) and would be in conflict (ω {:e}){wit}", short(p), w_p, w));
                            } else if w_p * w_p > tau
                                && w.partial_cmp(&(w_p - 1e-12 * w_p.max(1.0)))
                                    != Some(std::cmp::Ordering::Less)
                            {
                                why.push(format!("Q2 block {} is already in conflict (ω {:e}); a write into it must lower ω (would be {:e}){wit}", short(p), w_p, w));
                            } else if w_p * w_p > tau {
                                let how = if w * w > tau {
                                    "lowered"
                                } else if retracts {
                                    "resolved by retraction"
                                } else {
                                    "resolved"
                                };
                                notes.insert(format!("valid from {v}: block {} was in conflict (ω {:e}); {how} (ω {:e})", short(p), w_p, w));
                            }
                        }
                    }
                    None => {
                        if wa * wa > tau {
                            // non-trivial holonomy after, or > 4,096 recorded values: judged as one block, conservatively
                            if preds.len() == 1 && wb * wb > tau && wa < wb - 1e-12 * wb.max(1.0) {
                                notes.insert(format!("valid from {v}: block {} was in conflict (ω {:e}); lowered (ω {:e})", short(&preds[0]), wb, wa));
                            } else if wb * wb > tau {
                                why.push(format!("Q2 block {} is in conflict (ω {:e}) and is not strictly lowered (ω {:e}){wit}", short(k), wb, wa));
                            } else {
                                why.push(format!("Q1 block {} was coherent (ω {:e}) and would be in conflict (ω {:e}){wit}", short(k), wb, wa));
                            }
                        }
                    }
                }
            }
            rs.extend(why.iter().cloned());
            checks.push(BlockCheck {
                after: k.clone(),
                before: preds,
                omega_before: wb,
                omega_after: wa,
                o_before: ob,
                o_after: oa,
                ok: why.is_empty(),
                reason: if why.is_empty() {
                    None
                } else {
                    Some(why.join(" | "))
                },
            });
        }
        // Q6: a conflict hidden by structure. Each before-block in conflict holding a subject of Δ whose witness pair no
        // longer meets in one after-block is re-judged on its own old structure with the after-state's evidence.
        for (c, (bk, rk)) in ab.conflicts.iter().filter_map(|c| {
            pred_ix
                .get(c.block.as_str())
                .map(|&i| (c, (&blocks_b[i], &res_b[i])))
        }) {
            if !bb
                .get(&c.block)
                .is_some_and(|ss| ss.iter().any(|x| subj.contains(x)))
            {
                continue;
            }
            let Some((w1, w2)) = c.witness.clone() else {
                continue;
            };
            if ca.values().any(|cs| cs.contains(&w1) && cs.contains(&w2)) {
                continue;
            }
            let mut virt: Block = bk.clone();
            for nd in virt.nodes.iter_mut() {
                if nd.value.is_none() {
                    continue;
                }
                let key = (nd.node.clone(), nd.prop.clone());
                let after = sa
                    .supporting
                    .get(&key)
                    .and_then(|cl| cl.first())
                    .map(|cl| cl.value.clone());
                nd.value = match after {
                    Some(val) => {
                        let enc = sb
                            .graph
                            .node(&nd.node)
                            .and_then(|n| sheaf_graph::compile::stalk(s, &n.labels).ok())
                            .and_then(|st| st.get(nd.coord.as_str()).map(|c| c.encode.clone()));
                        match enc.map(|e| sheaf_graph::schema::encode(&e, Some(&val))) {
                            Some(sheaf_graph::schema::Enc::Value(x)) => Some(x),
                            _ => nd.value,
                        }
                    }
                    None if removes.contains(&key) => None,
                    None => nd.value,
                }
            }
            let rv = engine::solve(&virt);
            let wp = rk.omega;
            // structure may be cut only once the evidence on it agrees: lowering is not enough here, or a 1e-9 nudge of
            // one witness plus a removed row would hide the rest of the conflict (P1-4)
            if rv.omega * rv.omega > tau {
                rs.push(format!("Q6 block {} in conflict (ω {:e}) would be split or removed while its evidence still disagrees on the old structure (ω {:e}); conflicts are resolved by a supersede or retract of one side, not by removing structure; recorded values {}", short(&c.block), wp, rv.omega, list(&c.recorded)));
                cas_region.extend(bb[&c.block].iter().cloned());
            }
        }
        // displaced accepted facts on Δ's keys: a fact stops surviving and its agent now says something else, or nothing
        for k in &keys {
            if let Some(ids) = sb.provenance.get(k) {
                for id in ids {
                    if sa.provenance.get(k).is_some_and(|x| x.contains(id)) {
                        continue;
                    }
                    let Some(f) = log.get(id) else { continue };
                    let now = sa
                        .supporting
                        .get(k)
                        .and_then(|cl| cl.iter().find(|c| c.agent == f.agent))
                        .map(|c| c.value.clone())
                        .or_else(|| {
                            sa.contested
                                .iter()
                                .find(|c| (&c.subject, &c.attr) == (&k.0, &k.1))
                                .and_then(|c| c.claims.iter().find(|c| c.agent == f.agent))
                                .map(|c| c.value.clone())
                        });
                    if !now.is_some_and(|nv| same_value(&nv, &f.value)) {
                        displaced.insert(id.clone());
                    }
                }
            }
        }
        cells.push((v, vto, checks, rs));
    }
    // CAS region (GAMMA-CAS): every relationship claim of any type and validity that touches a region node, and the
    // endpoints of those that carry agree rows — a shadowed or rule-less relationship revealed or re-typed later
    // touches the region (P1-3)
    let mut by_end: HashMap<&str, Vec<&Fact>> = HashMap::new();
    for f in log
        .facts()
        .iter()
        .chain(staged.iter())
        .filter(|f| f.attr == "@rel")
    {
        for k in ["start", "end"] {
            if let Some(x) = f.value.get(k).and_then(|x| x.as_str()) {
                by_end.entry(x).or_default().push(f);
            }
        }
    }
    let rel_claims: HashMap<&str, Vec<&Fact>> = {
        let mut m: HashMap<&str, Vec<&Fact>> = HashMap::new();
        for f in log
            .facts()
            .iter()
            .chain(staged.iter())
            .filter(|f| f.attr == "@rel")
        {
            m.entry(f.subject.as_str()).or_default().push(f);
        }
        m
    };
    let mut extra: BTreeSet<String> = BTreeSet::new();
    for x in &cas_region {
        for f in by_end
            .get(x.as_str())
            .into_iter()
            .flatten()
            .chain(rel_claims.get(x.as_str()).into_iter().flatten())
        {
            extra.insert(f.subject.clone());
            if f.value
                .get("type")
                .and_then(|t| t.as_str())
                .is_some_and(&follow)
            {
                for k in ["start", "end"] {
                    if let Some(e) = f.value.get(k).and_then(|e| e.as_str()) {
                        extra.insert(e.to_string());
                    }
                }
            }
        }
    }
    cas_region.extend(extra);
    // runs: merge adjacent met cells with equal content
    let mut runs: Vec<Run> = vec![];
    for (v, vto, checks, rs) in cells {
        if let Some(last) = runs.last_mut() {
            if last.v_to == v && last.blocks == checks && last.reasons == rs {
                last.v_to = vto;
                continue;
            }
        }
        runs.push(Run {
            v_from: v,
            v_to: vto,
            blocks: checks,
            reasons: rs,
        });
    }
    let mut reasons = reasons_global;
    for r in &runs {
        for x in &r.reasons {
            reasons.push(format!(
                "valid [{}, {}): {x}",
                r.v_from,
                if r.v_to == FOREVER {
                    "∞".to_string()
                } else {
                    r.v_to.to_string()
                }
            ));
        }
    }
    let mut by_key: HashMap<(&str, &str), Vec<&Fact>> = HashMap::new();
    for g in base_region
        .iter()
        .filter(|g| g.op != Op::Retract && !g.quarantined)
    {
        by_key
            .entry((g.subject.as_str(), g.attr.as_str()))
            .or_default()
            .push(g);
    }
    let same_agent_overlap = delta_facts.iter().any(|f| {
        f.op == Op::Assert
            && by_key
                .get(&(f.subject.as_str(), f.attr.as_str()))
                .is_some_and(|gs| {
                    gs.iter().any(|g| {
                        g.agent == f.agent
                            && g.overlaps(f.vf, f.vt)
                            && !same_value(&g.value, &f.value)
                    })
                })
    });
    let verdict = if !reasons.is_empty() {
        Verdict::Quarantine
    } else if !displaced.is_empty()
        || same_agent_overlap
        || delta_facts.iter().any(|f| f.op != Op::Assert)
    {
        Verdict::AdmitSuperseding
    } else {
        Verdict::Admit
    };
    if verdict == Verdict::Quarantine {
        displaced.clear();
        notes.clear();
    }
    let unjudged_keys: Vec<(String, String)> = keys
        .iter()
        .filter(|k| !judged_keys.contains(*k))
        .cloned()
        .collect();
    let mut cert = Certificate {
        format: FORMAT,
        engine: ENGINE_VERSION,
        basis: basis.clone(),
        basis_digest: log.basis_digest(basis.as_ref()),
        delta_digest: delta_digest(delta),
        schema_sha256: sheaf_graph::sha256_hex(schema_text.as_bytes()),
        tau,
        principal,
        verdict,
        checked_nothing: verdict != Verdict::Quarantine && judged_keys.is_empty(),
        reasons,
        runs,
        displaced: displaced.into_iter().collect(),
        notes: notes.into_iter().collect(),
        unjudged_keys,
        new_facts: staged.len(),
        already_present: present.len(),
        held: held_ids.into_iter().collect(),
        region: cas_region.into_iter().collect(),
        work,
        seal: String::new(),
    };
    cert.seal = sheaf_graph::sha256_hex(cert.body().as_bytes());
    Ok(cert)
}

/// The printed decision (GAMMA-COVER).
pub fn decision(c: &Certificate) -> String {
    let w = serde_json::to_value(c.verdict)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string();
    let mut tags: Vec<String> = vec![];
    if c.checked_nothing {
        tags.push("CHECKED-NOTHING".into());
    } else if c.verdict != Verdict::Quarantine && !c.unjudged_keys.is_empty() {
        tags.push(format!(
            "PARTLY-CHECKED: {} key(s) no agree row judged",
            c.unjudged_keys.len()
        ));
    }
    if !c.held.is_empty() {
        tags.push(format!("STILL HELD: {} fact(s) already present and quarantined; a re-send never releases them, a supersede or retract by their author does", c.held.len()));
    }
    if tags.is_empty() {
        w
    } else {
        format!("{w} ({})", tags.join("; "))
    }
}

/// Compare-and-swap commit (GAMMA-CAS). Appends iff the delta digest matches, the prefix at the basis is unchanged,
/// and no fact stamped after the basis has its subject (or, for @rel, an endpoint) in the certified region.
/// A QUARANTINE appends the facts with quarantined = true (GAMMA-QUAR).
/// `commit`, also bound to the schema the certificate was judged under (a certificate never crosses schemas).
pub fn commit_bound(
    log: &mut Log,
    delta: Vec<Fact>,
    cert: &Certificate,
    schema_text: &str,
    wall: i64,
) -> Result<Vec<String>, String> {
    let sha = sheaf_graph::sha256_hex(schema_text.as_bytes());
    if sha != cert.schema_sha256 {
        return Err(format!(
            "SchemaMismatch: certificate judged under schema {}, commit under {}",
            cert.schema_sha256, sha
        ));
    }
    commit(log, delta, cert, wall)
}

pub fn commit(
    log: &mut Log,
    delta: Vec<Fact>,
    cert: &Certificate,
    wall: i64,
) -> Result<Vec<String>, String> {
    if cert.seal != sheaf_graph::sha256_hex(cert.body().as_bytes()) {
        return Err(
            "Forged: this certificate was not produced by gate, or was edited after it".into(),
        );
    }
    if delta_digest(&delta) != cert.delta_digest {
        return Err("certificate is for a different delta".into());
    }
    if log.basis_digest(cert.basis.as_ref()) != cert.basis_digest {
        return Err("Stale: the log's prefix up to the certificate basis has changed".into());
    }
    let region: BTreeSet<&str> = cert.region.iter().map(|s| s.as_str()).collect();
    for f in log
        .facts()
        .iter()
        .filter(|f| cert.basis.as_ref().is_none_or(|b| f.stamp() > b))
    {
        let mut touches = region.contains(f.subject.as_str());
        if f.attr == "@rel" {
            for k in ["start", "end"] {
                if let Some(x) = f.value.get(k).and_then(|x| x.as_str()) {
                    touches |= region.contains(x);
                }
            }
        }
        if touches {
            return Err(format!("Stale certificate: fact {} ({} {}) committed after the basis touches the certified region; re-gate", f.id, f.subject, f.attr));
        }
    }
    log.append(delta, wall, cert.verdict == Verdict::Quarantine)
        .map_err(|e| e.join("; "))
}

/// A certificate cannot be written by hand outside this crate:
/// ```compile_fail
/// let c = sheaf_chrono::gate::Certificate { seal: String::new(), ..todo!() };
/// ```
#[allow(dead_code)]
fn _certificate_is_sealed() {}
