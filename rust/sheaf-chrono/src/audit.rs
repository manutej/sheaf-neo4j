//! audit : Snapshot × Schema → AuditV2 (SPEC 1.4).
//! - Conflict ⇔ ω² > τ on a block (OBS-THR): intensive, length-free, never diluted; it names its witness pair and every
//!   recorded value of the block; a non-trivial-holonomy block is reported with kind "holonomy" (a schema finding).
//! - Flags: a relationship whose largest squared row residual exceeds τ — located evidence read by no verdict (FLAG-LOC).
//! - Fills: published only from blocks that are ok (not over budget); recommendations for contested properties.
//! - Verdict: coherent ⇔ no conflict ∧ no over-budget block ∧ no ill-typed value ∧ no contested or challenged key.
//! - lifetime: the (valid, tx) cells in which a subject is contested or in a conflicted block (T6).
use crate::engine::{self, BlockResult, Cache, Totals, Work};
use crate::fact::{Log, Stamp};
use crate::view::{as_of, Claim, Contest, Snapshot, View};
use serde::Serialize;
use serde_json::Value;
use sheaf_graph::compile::{compile, IllTyped};
use sheaf_graph::schema::Schema;
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "sheaf-chrono/audit-v2";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flag {
    pub rel: String,
    pub ty: String,
    pub start: String,
    pub end: String,
    pub max_row_discord: f64,
    pub inferred: bool,
    pub block: String,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Conflict {
    pub block: String,
    pub kind: &'static str,
    pub omega: f64,
    pub obstruction: f64,
    pub energy: f64,
    pub witness: Option<(String, String)>,
    pub witness_raw: Option<(Option<Value>, Option<Value>)>,
    pub recorded: Vec<(String, Option<Value>)>,
    pub rels: Vec<String>,
    /// the claims behind every recorded value of the block (PR1)
    pub claims: Vec<Claim>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fill {
    pub coord: String,
    pub node: String,
    pub prop: String,
    pub value: f64,
    pub decoded: Value,
    pub grounded: bool,
    pub unique: bool,
    pub block: String,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recommendation {
    pub subject: String,
    pub attr: String,
    pub structure_favours: Value,
    pub nearest_claim: Option<Claim>,
    pub claims: Vec<Claim>,
    pub note: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditV2 {
    pub format: &'static str,
    pub engine: &'static str,
    pub v: i64,
    pub t: Option<Stamp>,
    pub view: View,
    pub schema_sha256: String,
    pub verdict: &'static str,
    pub tau: f64,
    pub totals: Totals,
    pub conflicts: Vec<Conflict>,
    pub over_budget: Vec<String>,
    pub flags: Vec<Flag>,
    pub fills: Vec<Fill>,
    pub illtyped: Vec<IllTyped>,
    pub contested: Vec<Contest>,
    pub recommendations: Vec<Recommendation>,
    pub challenged: Vec<(String, String, usize)>,
    pub warnings: Vec<String>,
    /// per block key: (ω, O, status) — the gate compares these
    pub blocks: BTreeMap<String, (f64, f64, &'static str)>,
    /// subject → block keys that hold one of its coordinates or rows (the gate's locality map)
    pub blocks_of_subject: BTreeMap<String, Vec<String>>,
    /// coordinate id → (block key, recorded?) for every coordinate in a row
    pub coord_block: BTreeMap<String, (String, bool)>,
    /// counters live outside every byte-equality law
    #[serde(skip)]
    pub work: Work,
}
impl AuditV2 {
    pub fn body(&self) -> String {
        serde_json::to_string(self).unwrap()
    }
}

pub fn salt(schema_text: &str, s: &Schema) -> String {
    format!(
        "{}|tau={:016x}",
        sheaf_graph::sha256_hex(schema_text.as_bytes()),
        s.policy.tau.to_bits()
    )
}

pub fn audit(
    snap: &Snapshot,
    s: &Schema,
    schema_text: &str,
    cache: &Cache,
) -> Result<AuditV2, Vec<String>> {
    audit_full(snap, s, schema_text, cache).map(|x| x.0)
}

/// The audit together with its blocks and their results (the gate judges blocks, not reports).
pub fn audit_full(
    snap: &Snapshot,
    s: &Schema,
    schema_text: &str,
    cache: &Cache,
) -> Result<(AuditV2, Vec<engine::Block>, Vec<BlockResult>), Vec<String>> {
    let cs = compile(&snap.graph, s)?;
    let blocks = engine::blocks(&cs, &salt(schema_text, s));
    let (res, work) = engine::run(&blocks, cache);
    let tau = s.policy.tau;
    let mut x = vec![0.0; cs.nodes.len()];
    let mut row_d = vec![0.0; cs.rows.len()];
    let mut block_of_row = vec![0usize; cs.rows.len()];
    let mut block_of_node = vec![0usize; cs.nodes.len()];
    for (k, (b, r)) in blocks.iter().zip(&res).enumerate() {
        for (a, &i) in b.global_nodes.iter().enumerate() {
            x[i] = r.x[a];
            block_of_node[i] = k;
        }
        for (a, &j) in b.global_rows.iter().enumerate() {
            row_d[j] = r.row_discord[a];
            block_of_row[j] = k;
        }
    }
    let mut warnings = cs.warnings.clone();
    warnings.extend(snap.warnings.iter().cloned());
    // flags (FLAG-LOC): largest squared row residual per relationship
    let mut by_rel: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (j, r) in cs.rows.iter().enumerate() {
        by_rel.entry(&r.rel).or_default().push(j);
    }
    let rels: BTreeMap<&str, &sheaf_graph::graph::Rel> =
        snap.graph.rels.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut flags = vec![];
    for (rel, js) in &by_rel {
        let d = js.iter().map(|&j| row_d[j]).fold(0.0, f64::max);
        if d > tau {
            let r = rels[rel];
            flags.push(Flag {
                rel: rel.to_string(),
                ty: r.ty.clone(),
                start: r.start.clone(),
                end: r.end.clone(),
                max_row_discord: d,
                inferred: js.iter().any(|&j| {
                    cs.nodes[cs.rows[j].u].value.is_none() || cs.nodes[cs.rows[j].v].value.is_none()
                }),
                block: res[block_of_row[js[0]]].key.clone(),
            });
        }
    }
    flags.sort_by(|a, b| {
        b.max_row_discord
            .total_cmp(&a.max_row_discord)
            .then(a.rel.cmp(&b.rel))
    });
    // conflicts (OBS-THR)
    let raw_of = |b: &engine::Block, id: &str| {
        b.nodes
            .iter()
            .find(|n| n.id == id)
            .and_then(|n| n.raw.clone())
    };
    let conflicts: Vec<Conflict> = blocks
        .iter()
        .zip(&res)
        .filter(|(_, r)| r.omega * r.omega > tau)
        .map(|(b, r)| {
            let rs: BTreeSet<String> = b.rows.iter().map(|w| w.rel.clone()).collect();
            Conflict {
                block: r.key.clone(),
                kind: r.kind,
                omega: r.omega,
                obstruction: r.obstruction,
                energy: r.energy,
                rels: rs.into_iter().collect(),
                witness: r.witness.clone(),
                witness_raw: r
                    .witness
                    .as_ref()
                    .map(|(a, c)| (raw_of(b, a), raw_of(b, c))),
                recorded: b
                    .nodes
                    .iter()
                    .filter(|n| n.value.is_some())
                    .map(|n| (n.id.clone(), n.raw.clone()))
                    .collect(),
                claims: b
                    .nodes
                    .iter()
                    .filter(|n| n.value.is_some())
                    .flat_map(|n| {
                        snap.supporting
                            .get(&(n.node.clone(), n.prop.clone()))
                            .cloned()
                            .unwrap_or_default()
                    })
                    .collect(),
            }
        })
        .collect();
    let over_budget: Vec<String> = res
        .iter()
        .filter(|r| r.status != "ok")
        .map(|r| r.key.clone())
        .collect();
    for r in res.iter().filter(|r| r.status != "ok") {
        warnings.push(format!(
            "block {} is over budget ({} CG iterations): no fill is published from it",
            &r.key[..12],
            r.iterations
        ));
    }
    // fills, only from ok blocks
    let enc_of = |node: &str, coord: &str| {
        snap.graph
            .node(node)
            .and_then(|n| sheaf_graph::compile::stalk(s, &n.labels).ok())
            .and_then(|st| st.get(coord).map(|c| c.encode.clone()))
    };
    let fills: Vec<Fill> = (0..cs.nodes.len())
        .filter(|&i| cs.nodes[i].value.is_none() && res[block_of_node[i]].status == "ok")
        .map(|i| {
            let c = &cs.nodes[i];
            let r = &res[block_of_node[i]];
            let grounded = r.recorded > 0;
            let decoded = if grounded {
                enc_of(&c.node, &c.coord)
                    .map(|e| sheaf_graph::schema::decode(&e, x[i]))
                    .unwrap_or(Value::Null)
            } else {
                Value::Null
            };
            Fill {
                coord: c.id.clone(),
                node: c.node.clone(),
                prop: c.prop.clone(),
                value: x[i],
                decoded,
                grounded,
                unique: r.unique,
                block: r.key.clone(),
            }
        })
        .collect();
    // recommendations for contested properties (FILL-REC): never applied
    let mut recommendations = vec![];
    for ct in &snap.contested {
        if ct.attr.starts_with('@') {
            continue;
        }
        let Some(f) = fills
            .iter()
            .find(|f| f.node == ct.subject && f.prop == ct.attr)
        else {
            continue;
        };
        let enc = snap
            .graph
            .node(&ct.subject)
            .and_then(|n| sheaf_graph::compile::stalk(s, &n.labels).ok())
            .and_then(|st| {
                st.values()
                    .find(|c| c.prop == ct.attr)
                    .map(|c| c.encode.clone())
            });
        let nearest = if f.grounded {
            enc.and_then(|e| {
                ct.claims
                    .iter()
                    .filter_map(
                        |cl| match sheaf_graph::schema::encode(&e, Some(&cl.value)) {
                            sheaf_graph::schema::Enc::Value(v) => {
                                Some(((v - f.value).abs(), cl.clone()))
                            }
                            _ => None,
                        },
                    )
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.fact.cmp(&b.1.fact)))
                    .map(|p| p.1)
            })
        } else {
            None
        };
        recommendations.push(Recommendation { subject: ct.subject.clone(), attr: ct.attr.clone(), structure_favours: f.decoded.clone(), nearest_claim: nearest,
            claims: ct.claims.clone(), note: "recommendation from the surrounding structure; a contest is resolved only by a supersede or retract" });
    }
    let mut blocks_of_subject: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut coord_block = BTreeMap::new();
    for (b, r) in blocks.iter().zip(&res) {
        for n in &b.nodes {
            let e = blocks_of_subject.entry(n.node.clone()).or_default();
            if !e.contains(&r.key) {
                e.push(r.key.clone());
            }
            coord_block.insert(n.id.clone(), (r.key.clone(), n.value.is_some()));
        }
        for w in &b.rows {
            let e = blocks_of_subject.entry(w.rel.clone()).or_default();
            if !e.contains(&r.key) {
                e.push(r.key.clone());
            }
        }
    }
    for v in blocks_of_subject.values_mut() {
        v.sort();
    }
    let challenged: Vec<(String, String, usize)> = snap
        .challengers
        .iter()
        .map(|((s, a), c)| (s.clone(), a.clone(), c.len()))
        .collect();
    let verdict = if !conflicts.is_empty() {
        "conflicts"
    } else if !over_budget.is_empty() {
        "over-budget"
    } else if !cs.illtyped.is_empty() {
        "illtyped"
    } else if !snap.contested.is_empty() || !challenged.is_empty() {
        "contested"
    } else {
        "coherent"
    };
    let a = AuditV2 {
        format: FORMAT,
        engine: engine::ENGINE_VERSION,
        v: snap.v,
        t: snap.t.clone(),
        view: snap.view,
        schema_sha256: sheaf_graph::sha256_hex(schema_text.as_bytes()),
        verdict,
        tau,
        totals: engine::fold(&res),
        conflicts,
        over_budget,
        flags,
        fills,
        illtyped: cs.illtyped.clone(),
        contested: snap.contested.clone(),
        recommendations,
        challenged,
        warnings,
        blocks: res
            .iter()
            .map(|r| (r.key.clone(), (r.omega, r.obstruction, r.status)))
            .collect(),
        blocks_of_subject,
        coord_block,
        work,
    };
    Ok((a, blocks, res))
}

/// Helper: the block results of a snapshot.
pub fn block_results(
    snap: &Snapshot,
    s: &Schema,
    schema_text: &str,
    cache: &Cache,
) -> Result<Vec<BlockResult>, Vec<String>> {
    let cs = compile(&snap.graph, s)?;
    Ok(engine::run(&engine::blocks(&cs, &salt(schema_text, s)), cache).0)
}

/// A cell of the bitemporal grid: valid interval [v_from, v_to) × transaction interval [t_from, next stamp), with what
/// holds there for the subject ("conflict" outranks "contested").
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct GridCell {
    pub t_from: Stamp,
    pub v_from: i64,
    pub v_to: i64,
    pub status: &'static str,
}

/// T6 / LIFE-SWEEP: the cells (Claims view) where `subject` has a contested key or lies in a block in conflict, sorted
/// by (t_from, v_from), adjacent valid cells of equal status merged. One audit per cell corner (|breakpoints| × |stamps|
/// audits: declared in HOLE-COMPILE); the set is computed from the log, never remembered.
pub fn lifetime(
    log: &Log,
    s: &Schema,
    schema_text: &str,
    subject: &str,
    cache: &Cache,
) -> Result<Vec<GridCell>, Vec<String>> {
    let vb = crate::view::breakpoints(log.facts().iter());
    let mut vcuts: Vec<i64> = vec![i64::MIN];
    vcuts.extend(vb.iter().cloned());
    let stamps: Vec<Stamp> = log.facts().iter().map(|f| f.stamp().clone()).collect();
    let mut out: Vec<GridCell> = vec![];
    for t in &stamps {
        for (i, &vf) in vcuts.iter().enumerate() {
            let vt = vcuts.get(i + 1).cloned().unwrap_or(crate::fact::FOREVER);
            let snap = as_of(log, vf, Some(t), View::Claims);
            let a = audit(&snap, s, schema_text, cache)?;
            let contested = a.contested.iter().any(|c| c.subject == subject);
            let conflicted = a.blocks_of_subject.get(subject).is_some_and(|ks| {
                ks.iter().any(|k| {
                    let (w, _, _) = a.blocks[k];
                    w * w > s.policy.tau
                })
            });
            let status = if conflicted {
                "conflict"
            } else if contested {
                "contested"
            } else {
                continue;
            };
            match out.last_mut() {
                Some(c) if c.t_from == *t && c.v_to == vf && c.status == status => c.v_to = vt,
                _ => out.push(GridCell {
                    t_from: t.clone(),
                    v_from: vf,
                    v_to: vt,
                    status,
                }),
            }
        }
    }
    Ok(out)
}
