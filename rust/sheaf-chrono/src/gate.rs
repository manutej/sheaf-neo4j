//! gate : Log × Δ → Certificate ; commit : Log × Δ × Certificate → Log (SPEC 1.5). The gate is a commit protocol.
//! Verdict rule GAMMA-JUDGE, per met valid cell, on the Accepted view before (basis) and after (basis + Δ), for each
//! after-block k holding a subject of Δ, predecessors = before-blocks sharing a subject with k, ω_b = max ω(preds):
//!   Q1 new conflict (ω_b² ≤ τ < ω_a²) · Q2 unresolved conflict (ω_b² > τ and not ω_a < ω_b − tol) · Q3 a key of Δ's
//!   subjects contested after and not before · Q4 Δ retracts or supersedes another agent's fact · Q5 an unreadable
//!   value on a subject of Δ or new to the snapshot · Q6 a before-block in conflict holding a subject of Δ has no
//!   successor (erasure under conflict) · Q7 a touched block over budget.
//! No reason anywhere: ADMIT-SUPERSEDING if Δ displaces a surviving fact (listed), else ADMIT; CHECKED-NOTHING when no
//! agree row judged the delta. QUARANTINE commits Δ with quarantined = true: kept, attributed, reported (GAMMA-QUAR).
//! Cells: elementary intervals of the breakpoints of all accepted facts of the region and of Δ that meet Δ (or what it
//! retracts / supersedes); judged at their left end; adjacent cells with equal content merge into runs.
//! Facts already in the log are judged against the base without them (a post-commit CDC write is not self-admitted).
use crate::audit::{audit, AuditV2};
use crate::engine::{Cache, Work, ENGINE_VERSION};
use crate::fact::{Fact, Log, Op, Stamp, FOREVER};
use crate::view::{as_of_region, breakpoints, region, View};
use serde::Serialize;
use sheaf_graph::schema::Schema;
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "sheaf-chrono/certificate-v2";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Verdict { #[serde(rename = "ADMIT")] Admit, #[serde(rename = "ADMIT-SUPERSEDING")] AdmitSuperseding, #[serde(rename = "QUARANTINE")] Quarantine }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlockCheck { pub after: String, pub before: Vec<String>, pub omega_before: f64, pub omega_after: f64, pub o_before: f64, pub o_after: f64, pub ok: bool, pub reason: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run { pub v_from: i64, pub v_to: i64, pub blocks: Vec<BlockCheck>, pub reasons: Vec<String> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Certificate {
    pub format: &'static str, pub engine: &'static str,
    pub basis: Option<Stamp>, pub basis_digest: String, pub delta_digest: String, pub schema_sha256: String, pub tau: f64,
    pub principal: String,
    pub verdict: Verdict, pub checked_nothing: bool,
    pub reasons: Vec<String>, pub runs: Vec<Run>,
    /// accepted facts on Δ's keys that Δ displaces (supersede, retract, same-agent overlap)
    pub displaced: Vec<String>,
    /// what an admitted delta did to a block already in conflict ("resolved by retraction", "lowered") (GAMMA-ERASE)
    pub notes: Vec<String>,
    /// keys of Δ that no agree row judged
    pub unjudged_keys: Vec<(String, String)>,
    pub new_facts: usize, pub already_present: usize,
    /// subjects whose later change invalidates this certificate
    pub region: Vec<String>,
    #[serde(skip)] pub work: Work,
}
impl Certificate { pub fn body(&self) -> String { serde_json::to_string(self).unwrap() } }

pub fn delta_digest(delta: &[Fact]) -> String {
    let mut ids: Vec<String> = delta.iter().map(|f| f.content_id()).collect(); ids.sort(); ids.dedup();
    sheaf_graph::sha256_hex(ids.join(",").as_bytes())
}

fn add_work(w: &mut Work, a: &Work) { w.blocks += a.blocks; w.solved += a.solved; w.cache_hits += a.cache_hits; w.cg_iterations += a.cg_iterations; w.coords += a.coords; w.rows += a.rows; w.over_budget += a.over_budget; }

/// subjects of each block, from an audit
fn subjects_by_block(a: &AuditV2) -> BTreeMap<String, BTreeSet<String>> {
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (s, ks) in &a.blocks_of_subject { for k in ks { m.entry(k.clone()).or_default().insert(s.clone()); } }
    m
}
/// coordinates of each block, from an audit: predecessors are blocks that share a coordinate, never merely a node
/// (a node's coordinates can sit in different blocks; sharing a node is no evidence that two blocks are one)
fn coords_by_block(a: &AuditV2) -> BTreeMap<String, BTreeSet<String>> {
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (c, (k, _)) in &a.coord_block { m.entry(k.clone()).or_default().insert(c.clone()); }
    m
}
/// Is Δ's key (subject, attr) a coordinate some agree row constrains in this snapshot? (@rel: is the relationship a row;
/// @labels: does the subject carry any constrained coordinate)
fn key_judged(a: &AuditV2, g: &sheaf_graph::graph::Graph, s: &Schema, subject: &str, attr: &str) -> bool {
    match attr {
        "@rel" => a.blocks_of_subject.contains_key(subject),
        "@labels" => a.coord_block.keys().any(|c| c.rsplit_once('.').is_some_and(|(n, _)| n == subject)),
        _ => g.node(subject).and_then(|n| sheaf_graph::compile::stalk(s, &n.labels).ok())
              .is_some_and(|st| st.iter().any(|(k, c)| c.prop == attr && a.coord_block.contains_key(&sheaf_graph::compile::coord_id(subject, k)))),
    }
}
fn list(rec: &[(String, Option<serde_json::Value>)]) -> String { rec.iter().map(|(id, raw)| format!("{id} = {}", raw.as_ref().map(|v| v.to_string()).unwrap_or_default())).collect::<Vec<_>>().join(", ") }

pub fn gate(log: &Log, delta: &[Fact], s: &Schema, schema_text: &str, cache: &Cache, wall: i64) -> Result<Certificate, Vec<String>> {
    // GAMMA-PRINCIPAL: one agent per delta
    let agents: BTreeSet<&str> = delta.iter().map(|f| f.agent.as_str()).collect();
    if agents.len() > 1 { return Err(vec![format!("a delta speaks for one principal; this one mixes agents {:?}", agents)]); }
    let principal = agents.into_iter().next().unwrap_or("").to_string();
    let basis = log.head().cloned();
    let present: BTreeSet<String> = delta.iter().map(|f| f.content_id()).filter(|id| log.contains(id)).collect();
    let staged = log.stage(delta.to_vec(), wall)?;
    let head_after = staged.last().map(|f| f.stamp().clone()).or_else(|| basis.clone());
    // the base the delta is judged against never contains the delta (GAMMA-BASIS)
    let base_facts: Vec<Fact> = log.facts().iter().filter(|f| !present.contains(&f.id)).cloned().collect();
    let delta_facts: Vec<&Fact> = log.facts().iter().filter(|f| present.contains(&f.id)).chain(staged.iter()).collect();
    // the after-state judges every fact of Δ as if accepted, including facts already in the log (perhaps quarantined)
    let delta_accepted: Vec<Fact> = delta_facts.iter().map(|f| Fact { quarantined: false, ..(*f).clone() }).collect();
    let mut subj: BTreeSet<String> = BTreeSet::new();
    for f in &delta_facts { subj.insert(f.subject.clone());
        if f.attr == "@rel" { for k in ["start", "end"] { if let Some(x) = f.value.get(k).and_then(|x| x.as_str()) { subj.insert(x.to_string()); } } }
        if let Some(t) = f.target.as_ref().and_then(|t| log.get(t)) { subj.insert(t.subject.clone()); } }
    let reg = region(log.facts(), &staged, &subj);
    let tau = s.policy.tau;
    let mut reasons_global: Vec<String> = vec![];
    for f in &delta_facts { if let (Op::Retract | Op::Supersede, Some(t)) = (f.op, f.target.as_ref().and_then(|t| log.get(t))) {
        if t.agent != f.agent { reasons_global.push(format!("Q4 {} {:?}s fact {} of agent {} ({} {} = {}): another agent's evidence is never removed or replaced by a write", f.agent, f.op, t.id, t.agent, t.subject, t.attr, t.value)); } } }
    // met cells (GAMMA-CELLS)
    let accepted_in_region = base_facts.iter().filter(|f| !f.quarantined && reg.contains(&f.subject));
    let mut cuts: BTreeSet<i64> = breakpoints(accepted_in_region.chain(delta_facts.iter().copied())).into_iter().collect();
    let spans: Vec<(i64, i64)> = delta_facts.iter().map(|f| match f.target.as_ref().and_then(|t| log.get(t)) { Some(t) if f.op != Op::Assert => (f.vf.min(t.vf), f.vt.max(t.vt)), _ => (f.vf, f.vt) }).collect();
    for &(a, _) in &spans { cuts.insert(a); }
    let cuts: Vec<i64> = cuts.into_iter().collect();
    let mut met: Vec<(i64, i64)> = vec![];
    for (i, &a) in cuts.iter().enumerate() { let b = cuts.get(i + 1).cloned().unwrap_or(FOREVER); if a < b && spans.iter().any(|&(x, y)| a < y && x < b) { met.push((a, b)); } }
    let mut work = Work::default(); let mut displaced: BTreeSet<String> = BTreeSet::new();
    let mut cas_region: BTreeSet<String> = subj.clone(); let mut judged_keys: BTreeSet<(String, String)> = BTreeSet::new();
    let mut cells: Vec<(i64, i64, Vec<BlockCheck>, Vec<String>)> = vec![]; let mut notes: BTreeSet<String> = BTreeSet::new();
    for &(v, vto) in &met {
        let sb = as_of_region(&base_facts, &[], v, basis.as_ref(), View::Accepted, &reg);
        let sa = as_of_region(&base_facts, &delta_accepted, v, head_after.as_ref(), View::Accepted, &reg);
        let ab = audit(&sb, s, schema_text, cache)?; let aa = audit(&sa, s, schema_text, cache)?;
        add_work(&mut work, &ab.work); add_work(&mut work, &aa.work);
        let mut rs: Vec<String> = vec![]; let mut checks = vec![];
        // Q3 contests
        let old: BTreeSet<(String, String)> = sb.contested.iter().map(|c| (c.subject.clone(), c.attr.clone())).collect();
        for c in &sa.contested { if subj.contains(&c.subject) && !old.contains(&(c.subject.clone(), c.attr.clone())) {
            rs.push(format!("Q3 {} {}: agents disagree ({})", c.subject, c.attr, c.claims.iter().map(|k| format!("{} (fact {}, {}) says {}", k.agent, k.fact, k.source, k.value)).collect::<Vec<_>>().join("; "))); } }
        // Q5 unreadable values
        let old_ill: BTreeSet<(String, String)> = ab.illtyped.iter().map(|x| (x.node.clone(), x.coord.clone())).collect();
        for x in &aa.illtyped { if subj.contains(&x.node) || !old_ill.contains(&(x.node.clone(), x.coord.clone())) { rs.push(format!("Q5 {} {} = {} cannot be read ({})", x.node, x.prop, x.raw, x.why)); } }
        // per after-block (Q1, Q2, Q7)
        let (bb, ba) = (subjects_by_block(&ab), subjects_by_block(&aa));
        let (cb, ca) = (coords_by_block(&ab), coords_by_block(&aa));
        for f in &delta_facts { if key_judged(&aa, &sa.graph, s, &f.subject, &f.attr) || key_judged(&ab, &sb.graph, s, &f.subject, &f.attr) { judged_keys.insert((f.subject.clone(), f.attr.clone())); } }
        for (k, subs) in &ba {
            if !subs.iter().any(|x| subj.contains(x)) { continue; }
            cas_region.extend(subs.iter().cloned());
            let mine = ca.get(k).cloned().unwrap_or_default();
            let preds: Vec<String> = cb.iter().filter(|(_, c2)| !c2.is_disjoint(&mine)).map(|(k2, _)| k2.clone()).collect();
            for k2 in &preds { cas_region.extend(bb[k2].iter().cloned()); }
            let wb = preds.iter().map(|k2| ab.blocks[k2].0).fold(0.0, f64::max); let ob: f64 = preds.iter().map(|k2| ab.blocks[k2].1).sum();
            let (wa, oa, st) = aa.blocks[k];
            let tol = 1e-12 * wb.max(1.0);
            let wit = aa.conflicts.iter().find(|c| &c.block == k).map(|c| format!("; witness pair {:?} = {:?}; recorded values {}", c.witness, c.witness_raw, list(&c.recorded))).unwrap_or_default();
            let reason = if st != "ok" { Some(format!("Q7 block {} is over budget", &k[..12])) }
                else if wb * wb <= tau && wa * wa > tau { Some(format!("Q1 block {} was coherent (ω {:e}) and would be in conflict (ω {:e}){wit}", &k[..12], wb, wa)) }
                else if wb * wb > tau && !(wa < wb - tol) { Some(format!("Q2 block {} is already in conflict (ω {:e}); a write into it must lower ω (would be {:e}){wit}", &k[..12], wb, wa)) }
                else { None };
            if let Some(r) = &reason { rs.push(r.clone()); }
            else if wb * wb > tau { let how = if delta_facts.iter().any(|f| f.op == Op::Retract) { "resolved by retraction" } else if wa * wa <= tau { "resolved" } else { "lowered" };
                notes.insert(format!("valid from {v}: block {} was in conflict (ω {:e}); {how} (ω {:e})", &k[..12], wb, wa)); }
            checks.push(BlockCheck { after: k.clone(), before: preds, omega_before: wb, omega_after: wa, o_before: ob, o_after: oa, ok: reason.is_none(), reason });
        }
        // Q6 erasure under conflict: a before-block in conflict holding a subject of Δ whose witness values are both still
        // asserted, unchanged, but no longer meet in one after-block — the contradiction was hidden by removing structure,
        // not resolved by a supersede or retract of one side (GAMMA-ERASE)
        let prop_of = |g: &sheaf_graph::graph::Graph, cid: &str| -> Option<(String, String)> { let (node, coord) = cid.rsplit_once('.')?;
            let st = sheaf_graph::compile::stalk(s, &g.node(node)?.labels).ok()?; Some((node.to_string(), st.get(coord)?.prop.clone())) };
        for c in &ab.conflicts { let Some(subs) = bb.get(&c.block) else { continue };
            if !subs.iter().any(|x| subj.contains(x)) { continue; }
            let Some((wa_id, wb_id)) = c.witness.clone() else { continue };
            let same = |cid: &str| prop_of(&sb.graph, cid).is_some_and(|(nd, pr)| { let v0 = sb.graph.node(&nd).and_then(|n| n.props.get(&pr));
                v0.is_some() && sa.graph.node(&nd).and_then(|n| n.props.get(&pr)) == v0 });
            let together = ca.values().any(|cs| cs.contains(&wa_id) && cs.contains(&wb_id));
            if same(&wa_id) && same(&wb_id) && !together {
                rs.push(format!("Q6 block {} in conflict (ω {:e}) would be split or removed while both witness values stay asserted; conflicts are resolved by a supersede or retract of one side, not by removing structure; recorded values {}", &c.block[..12], c.omega, list(&c.recorded))); } }
        // displaced accepted facts on Δ's keys
        let keys: BTreeSet<(String, String)> = delta_facts.iter().map(|f| (f.subject.clone(), f.attr.clone())).collect();
        for k in &keys { if let Some(ids) = sb.provenance.get(k) { for id in ids { if !sa.provenance.get(k).is_some_and(|x| x.contains(id)) { displaced.insert(id.clone()); } } } }
        // CAS region: relationships incident to region nodes, with their other endpoint (GAMMA-CERT)
        for g in [&sb.graph, &sa.graph] { for r in &g.rels { if cas_region.contains(&r.start) || cas_region.contains(&r.end) || cas_region.contains(&r.id) {
            cas_region.insert(r.id.clone()); cas_region.insert(r.start.clone()); cas_region.insert(r.end.clone()); } } }
        cells.push((v, vto, checks, rs));
    }
    // runs: merge adjacent met cells with equal content
    let mut runs: Vec<Run> = vec![];
    for (v, vto, checks, rs) in cells {
        if let Some(last) = runs.last_mut() { if last.v_to == v && last.blocks == checks && last.reasons == rs { last.v_to = vto; continue; } }
        runs.push(Run { v_from: v, v_to: vto, blocks: checks, reasons: rs });
    }
    let mut reasons = reasons_global;
    for r in &runs { for x in &r.reasons { reasons.push(format!("valid [{}, {}): {x}", r.v_from, if r.v_to == FOREVER { "∞".to_string() } else { r.v_to.to_string() })); } }
    let same_agent_overlap = delta_facts.iter().any(|f| f.op == Op::Assert && base_facts.iter().any(|g| g.op != Op::Retract && !g.quarantined && g.subject == f.subject && g.attr == f.attr && g.agent == f.agent && g.overlaps(f.vf, f.vt) && g.value != f.value));
    let verdict = if !reasons.is_empty() { Verdict::Quarantine }
        else if !displaced.is_empty() || same_agent_overlap || delta_facts.iter().any(|f| f.op != Op::Assert) { Verdict::AdmitSuperseding } else { Verdict::Admit };
    let unjudged_keys: Vec<(String, String)> = delta_facts.iter().map(|f| (f.subject.clone(), f.attr.clone())).filter(|k| !judged_keys.contains(k)).collect::<BTreeSet<_>>().into_iter().collect();
    let touched_rows = !judged_keys.is_empty();
    Ok(Certificate { format: FORMAT, engine: ENGINE_VERSION, basis: basis.clone(), basis_digest: log.digest(basis.as_ref()), delta_digest: delta_digest(delta),
        schema_sha256: sheaf_graph::sha256_hex(schema_text.as_bytes()), tau, principal, verdict, checked_nothing: verdict != Verdict::Quarantine && !touched_rows,
        reasons, runs, displaced: displaced.into_iter().collect(), notes: notes.into_iter().collect(), unjudged_keys, new_facts: staged.len(), already_present: present.len(), region: cas_region.into_iter().collect(), work })
}

/// The printed decision (GAMMA-COVER).
pub fn decision(c: &Certificate) -> String {
    let w = serde_json::to_value(c.verdict).unwrap().as_str().unwrap().to_string();
    if c.checked_nothing { format!("{w} (CHECKED-NOTHING)") } else { w }
}

/// Compare-and-swap commit (GAMMA-CAS). Appends iff the delta digest matches, the prefix at the basis is unchanged,
/// and no fact stamped after the basis has its subject (or, for @rel, an endpoint) in the certified region.
/// A QUARANTINE appends the facts with quarantined = true (GAMMA-QUAR).
pub fn commit(log: &mut Log, delta: Vec<Fact>, cert: &Certificate, wall: i64) -> Result<Vec<String>, String> {
    if delta_digest(&delta) != cert.delta_digest { return Err("certificate is for a different delta".into()); }
    if log.digest(cert.basis.as_ref()) != cert.basis_digest { return Err("Stale: the log's prefix up to the certificate basis has changed".into()); }
    let region: BTreeSet<&str> = cert.region.iter().map(|s| s.as_str()).collect();
    for f in log.facts().iter().filter(|f| cert.basis.as_ref().map_or(true, |b| f.stamp() > b)) {
        let mut touches = region.contains(f.subject.as_str());
        if f.attr == "@rel" { for k in ["start", "end"] { if let Some(x) = f.value.get(k).and_then(|x| x.as_str()) { touches |= region.contains(x); } } }
        if touches { return Err(format!("Stale certificate: fact {} ({} {}) committed after the basis touches the certified region; re-gate", f.id, f.subject, f.attr)); }
    }
    log.append(delta, wall, cert.verdict == Verdict::Quarantine).map_err(|e| e.join("; "))
}
