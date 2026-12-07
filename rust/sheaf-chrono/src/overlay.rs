//! overlay: the sheaf overlay bundle (sheaf-overlay/v1), viewer and Cypher writeback. Lane A owns this module
//! (neo4j/v2/lanes/LANES.md, contract F1–F6).
//! - bundle  : per valid instant, the Accepted as-of graph and its audit embedded verbatim (AuditV2), plus every
//!             quarantined or contested claim from the Claims view with its fact id, agent, source and validity.
//! - viewer  : the bundle injected into `neo4j/viewer/template.html` at the `/*__OVERLAY__*/` marker (one offline file).
//! - cypher  : MERGE-only writeback of one frame as `Sheaf*` structure; the first statement removes the previous run.
//!   Every identifier passes `checked_ident`, every value `lit`/`lit_str`; user text is never spliced into a clause.
use crate::audit::{self, AuditV2};
use crate::engine::Cache;
use crate::fact::{Fact, Log, FOREVER};
use crate::view::{self, as_of, Claim, View};
use serde::Serialize;
use serde_json::{json, Value};
use sheaf_graph::cypher::{checked_ident, comment_safe, lit, lit_str};
use sheaf_graph::graph::Graph;
use sheaf_graph::schema::{self, Schema};
use std::collections::BTreeSet;
use std::fmt::Write;

pub const FORMAT: &str = "sheaf-overlay/v1";
/// The most instants a sweep renders (the slider's length).
pub const SWEEP_CAP: usize = 32;
/// The marker in the viewer template that the bundle replaces.
pub const MARKER: &str = "/*__OVERLAY__*/";
const TEMPLATE: &str = include_str!("../../../neo4j/viewer/template.html");

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GraphOut {
    pub nodes: Vec<Value>,
    pub rels: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frame {
    pub v: i64,
    pub graph: GraphOut,
    pub audit: AuditV2,
}

/// A claim of the Claims view with its key and validity (F5 `claims[]`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverlayClaim {
    #[serde(flatten)]
    pub claim: Claim,
    pub subject: String,
    pub attr: String,
    pub vf: i64,
    pub vt: i64,
    /// contested at some rendered instant in the Claims view
    pub contested: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Overlay {
    pub format: &'static str,
    pub schema_digest: String,
    pub log_digest: String,
    pub instants: Vec<i64>,
    pub frames: Vec<Frame>,
    pub claims: Vec<OverlayClaim>,
}

impl Overlay {
    pub fn body(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| format!("overlay does not serialize: {e}"))
    }
}

fn graph_out(g: &Graph) -> GraphOut {
    GraphOut {
        nodes: g
            .nodes
            .iter()
            .map(|n| json!({"id": n.id, "labels": n.labels, "props": n.props}))
            .collect(),
        rels: g
            .rels
            .iter()
            .map(|r| json!({"id": r.id, "type": r.ty, "start": r.start, "end": r.end, "props": r.props}))
            .collect(),
    }
}

/// The sweep's instants: the log's valid-time breakpoints, sorted, deduplicated, the first `SWEEP_CAP`.
pub fn sweep_instants(log: &Log) -> Vec<i64> {
    let mut b = view::breakpoints(log.facts().iter());
    b.truncate(SWEEP_CAP);
    b
}

/// One frame per instant (Accepted view at the log head, audited) and the quarantined/contested claims of the Claims view.
pub fn build(
    log: &Log,
    schema: &Schema,
    schema_text: &str,
    instants: &[i64],
) -> Result<Overlay, Vec<String>> {
    let set: BTreeSet<i64> = instants.iter().copied().collect();
    let instants: Vec<i64> = set.into_iter().collect();
    let cache = Cache::new();
    let mut frames = Vec::with_capacity(instants.len());
    let mut contested_ids: BTreeSet<String> = BTreeSet::new();
    for &v in &instants {
        let snap = as_of(log, v, log.head(), View::Accepted);
        let a = audit::audit(&snap, schema, schema_text, &cache)?;
        frames.push(Frame {
            v,
            graph: graph_out(&snap.graph),
            audit: a,
        });
        let claims_view = as_of(log, v, log.head(), View::Claims);
        for c in &claims_view.contested {
            contested_ids.extend(c.claims.iter().map(|x| x.fact.clone()));
        }
    }
    let claims = log
        .facts()
        .iter()
        .filter(|f| f.quarantined || contested_ids.contains(&f.id))
        .map(|f: &Fact| OverlayClaim {
            claim: view::claim(f),
            subject: f.subject.clone(),
            attr: f.attr.clone(),
            vf: f.vf,
            vt: f.vt,
            contested: contested_ids.contains(&f.id),
        })
        .collect();
    Ok(Overlay {
        format: FORMAT,
        schema_digest: sheaf_graph::sha256_hex(schema_text.as_bytes()),
        log_digest: log.digest(log.head()),
        instants,
        frames,
        claims,
    })
}

/// The node of the frame's graph that holds coordinate `coord` (`<node id>.<coordinate>`; the longest id wins).
fn node_of_coord<'a>(g: &'a GraphOut, coord: &str) -> Option<&'a str> {
    g.nodes
        .iter()
        .filter_map(|n| n.get("id").and_then(Value::as_str))
        .filter(|id| {
            coord
                .strip_prefix(id)
                .is_some_and(|rest| rest.starts_with('.'))
        })
        .max_by_key(|id| id.len())
}

/// MERGE-only writeback of the frame at `v`. Re-running it with the same arguments yields the same text and the same
/// database state: the first statements remove every `Sheaf*` overlay node and every `sheaf_*` overlay property.
pub fn cypher(o: &Overlay, v: i64, run_id: &str) -> Result<String, String> {
    let fr = o
        .frames
        .iter()
        .find(|f| f.v == v)
        .ok_or_else(|| format!("no frame at valid instant {v} (instants {:?})", o.instants))?;
    let a = &fr.audit;
    let (l_conf, l_claim, l_fill) = (
        checked_ident("SheafConflict")?,
        checked_ident("SheafClaim")?,
        checked_ident("SheafFill")?,
    );
    let (r_wit, r_claims, r_fills) = (
        checked_ident("SHEAF_WITNESS")?,
        checked_ident("SHEAF_CLAIMS")?,
        checked_ident("SHEAF_FILLS")?,
    );
    let run = lit_str(run_id);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "// sheaf-chrono overlay writeback . run {} . v {} . log {} . schema {}\n// MERGE/SET only; the first statements remove the previous overlay run. Generated - do not hand-edit.\n",
        comment_safe(run_id),
        v,
        o.log_digest,
        o.schema_digest
    );
    let _ = writeln!(
        out,
        "MATCH (x) WHERE x:{l_conf} OR x:{l_claim} OR x:{l_fill} DETACH DELETE x;\n"
    );
    let _ = writeln!(
        out,
        "MATCH (n) WHERE n.sheaf_overlay_run IS NOT NULL REMOVE n.sheaf_block, n.sheaf_status, n.sheaf_overlay_run;\n"
    );
    // block membership and status on domain nodes
    let conflicted: BTreeSet<&str> = a.conflicts.iter().map(|c| c.block.as_str()).collect();
    let contested: BTreeSet<&str> = a.contested.iter().map(|c| c.subject.as_str()).collect();
    let mut rows = vec![];
    for (subject, blocks) in &a.blocks_of_subject {
        let status = if blocks.iter().any(|b| conflicted.contains(b.as_str())) {
            "conflict"
        } else if contested.contains(subject.as_str()) {
            "contested"
        } else {
            blocks
                .iter()
                .filter_map(|b| a.blocks.get(b).map(|x| x.2))
                .find(|s| *s != "ok")
                .unwrap_or("ok")
        };
        rows.push(json!({"id": subject, "blocks": blocks, "status": status}));
    }
    if !rows.is_empty() {
        let _ = writeln!(
            out,
            "UNWIND {} AS row\nMATCH (n) WHERE coalesce(n.sg_id, elementId(n)) = row.id\nSET n.sheaf_block = row.blocks, n.sheaf_status = row.status, n.sheaf_overlay_run = {run};\n",
            lit(&Value::Array(rows))
        );
    }
    // conflicts and their witness pairs
    let rows: Vec<Value> = a
        .conflicts
        .iter()
        .filter_map(|c| {
            let (u, w) = c.witness.as_ref()?;
            let (nu, nw) = (node_of_coord(&fr.graph, u)?, node_of_coord(&fr.graph, w)?);
            Some(json!({"block": c.block, "kind": c.kind, "omega": c.omega, "u": u, "v": w, "nu": nu, "nv": nw,
                "facts": c.claims.iter().map(|x| x.fact.clone()).collect::<Vec<_>>()}))
        })
        .collect();
    if !rows.is_empty() {
        let _ = writeln!(
            out,
            "UNWIND {} AS row\nMERGE (c:{l_conf} {{run: {run}, block: row.block}})\nSET c.omega = row.omega, c.kind = row.kind, c.witness_u = row.u, c.witness_v = row.v, c.facts = row.facts\nWITH c, row\nMATCH (a) WHERE coalesce(a.sg_id, elementId(a)) = row.nu\nMATCH (b) WHERE coalesce(b.sg_id, elementId(b)) = row.nv\nMERGE (c)-[:{r_wit} {{side: \"u\"}}]->(a)\nMERGE (c)-[:{r_wit} {{side: \"v\"}}]->(b);\n",
            lit(&Value::Array(rows))
        );
    }
    // contested and quarantined claims valid at v
    let rows: Vec<Value> = o
        .claims
        .iter()
        .filter(|c| c.vf <= v && v < c.vt)
        .map(|c| {
            json!({"fact": c.claim.fact, "agent": c.claim.agent, "source": c.claim.source, "quarantined": c.claim.quarantined,
                "contested": c.contested, "subject": c.subject, "attr": c.attr, "value": c.claim.value.to_string(),
                "vf": c.vf, "vt": if c.vt == FOREVER { Value::Null } else { json!(c.vt) }})
        })
        .collect();
    if !rows.is_empty() {
        let _ = writeln!(
            out,
            "UNWIND {} AS row\nMERGE (k:{l_claim} {{run: {run}, fact: row.fact}})\nSET k.agent = row.agent, k.source = row.source, k.quarantined = row.quarantined, k.contested = row.contested, k.attr = row.attr, k.value = row.value, k.vf = row.vf, k.vt = row.vt\nWITH k, row\nMATCH (n) WHERE coalesce(n.sg_id, elementId(n)) = row.subject\nMERGE (k)-[:{r_claims}]->(n);\n",
            lit(&Value::Array(rows))
        );
    }
    // fills
    let rows: Vec<Value> = a
        .fills
        .iter()
        .map(|f| json!({"coord": f.coord, "node": f.node, "prop": f.prop, "value": f.value, "decoded": f.decoded.to_string(),
            "grounded": f.grounded, "unique": f.unique, "block": f.block}))
        .collect();
    if !rows.is_empty() {
        let _ = writeln!(
            out,
            "UNWIND {} AS row\nMERGE (f:{l_fill} {{run: {run}, coord: row.coord}})\nSET f.prop = row.prop, f.value = row.value, f.decoded = row.decoded, f.grounded = row.grounded, f.unique = row.unique, f.block = row.block\nWITH f, row\nMATCH (n) WHERE coalesce(n.sg_id, elementId(n)) = row.node\nMERGE (f)-[:{r_fills}]->(n);\n",
            lit(&Value::Array(rows))
        );
    }
    Ok(out)
}

/// The viewer: the template with the bundle injected at the marker (`</` escaped so no string can close the script).
pub fn html(o: &Overlay) -> Result<String, String> {
    if !TEMPLATE.contains(MARKER) {
        return Err(format!("viewer template has no {MARKER} marker"));
    }
    let body = o.body()?.replace("</", "<\\/");
    Ok(TEMPLATE.replacen(MARKER, &body, 1))
}

fn flag<'a>(a: &'a [String], f: &str) -> Result<Option<&'a str>, (i32, String)> {
    match a.iter().position(|x| x == f) {
        None => Ok(None),
        Some(i) => match a.get(i + 1) {
            Some(v) if !v.starts_with("--") => Ok(Some(v.as_str())),
            _ => Err((1, format!("{f} needs a value"))),
        },
    }
}

fn read(p: &str) -> Result<String, (i32, String)> {
    std::fs::read_to_string(p).map_err(|e| (3, format!("cannot read {p}: {e}")))
}

fn write(p: &str, body: &str) -> Result<(), (i32, String)> {
    std::fs::write(p, body).map_err(|e| (3, format!("cannot write {p}: {e}")))
}

const USAGE: &str = "overlay <log.jsonl> <schema.json> [--v V | --sweep] --out overlay.json [--cypher out.cypher] [--html out.html]";

/// CLI entry: `Ok((exit code, stdout))` or `Err((exit code, stderr))`.
pub fn cli(args: &[String]) -> Result<(i32, String), (i32, String)> {
    let mut pos = vec![];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--sweep" => i += 1,
            x if x.starts_with("--") => i += 2,
            x => {
                pos.push(x);
                i += 1
            }
        }
    }
    if pos.len() != 2 {
        return Err((1, USAGE.into()));
    }
    let out = flag(args, "--out")?.ok_or_else(|| (1, format!("--out is required\n{USAGE}")))?;
    let v = flag(args, "--v")?
        .map(|s| {
            s.parse::<i64>()
                .map_err(|_| (1, "--v must be an integer".to_string()))
        })
        .transpose()?;
    let sweep = args.iter().any(|a| a == "--sweep");
    if v.is_some() && sweep {
        return Err((1, format!("--v and --sweep exclude each other\n{USAGE}")));
    }
    let facts: Vec<Fact> = read(pos[0])?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(n, l)| {
            serde_json::from_str(l).map_err(|e| (3, format!("{} line {}: {e}", pos[0], n + 1)))
        })
        .collect::<Result<_, _>>()?;
    let log = Log::from_facts(facts).map_err(|e| (3, e))?;
    let schema_text = read(pos[1])?;
    let s = schema::load(&schema_text).map_err(|e| (3, e.join("\n")))?;
    let instants = match v {
        Some(v) => vec![v],
        None => sweep_instants(&log),
    };
    let o = build(&log, &s, &schema_text, &instants).map_err(|e| (3, e.join("\n")))?;
    write(out, &(o.body().map_err(|e| (3, e))? + "\n"))?;
    let mut report = format!(
        "{} instant(s), {} claim(s) ({} quarantined) -> {out}\n",
        o.instants.len(),
        o.claims.len(),
        o.claims.iter().filter(|c| c.claim.quarantined).count()
    );
    if let Some(p) = flag(args, "--cypher")? {
        let last = o
            .instants
            .last()
            .copied()
            .ok_or_else(|| (3, "the overlay has no instant to write back".to_string()))?;
        write(p, &cypher(&o, last, &o.log_digest).map_err(|e| (3, e))?)?;
        let _ = writeln!(report, "cypher (v {last}) -> {p}");
    }
    if let Some(p) = flag(args, "--html")? {
        write(p, &html(&o).map_err(|e| (3, e))?)?;
        let _ = writeln!(report, "viewer -> {p}");
    }
    Ok((0, report))
}
