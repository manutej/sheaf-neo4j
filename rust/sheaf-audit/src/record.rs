//! 1.8 record : Flags × Verdict × Report × CorpusHash × Extension → Audit. The baseline record. R2: carries the format,
//! the corpus sha256 and the rule hash (sha256 of LAWS.bend as compiled in) so Δ6 can refuse a diff across rules. R3:
//! nothing in here or in report.json depends on the clock or the host (no wall time, no paths).
use crate::detect::Flags;
use crate::fill::FillRecord;
use crate::types::*;
use crate::verdict::VerdictRecord;
use serde::Serialize;
use sheaf_cli::report::Report;

pub const FORMAT: &str = "sheaf-memory-audit/v2";
pub const FORMAT_V1: &str = "sheaf-memory-audit/v1";

#[derive(Debug, Clone, Serialize)]
pub struct Audit {
    pub format: &'static str,
    pub rule_hash: String,
    pub corpus_sha256: String,
    pub seed: u64,
    pub nodes: usize,
    pub edges: usize,
    pub topics: usize,
    pub ingest_errors: Vec<String>,
    pub h0: usize,
    /// H⁰ counts the unused assertiveness coordinate of every non-claim (ONTOLOGY, abstract shadows): the
    /// status-only count is h0 − #non-claims, reported alongside so the headline is not misread
    pub h0_status_only: i64,
    pub h0_ambiguous: bool,
    pub energy: Option<f64>,
    pub verdict: VerdictRecord,
    pub flags: Flags,
    pub fill: Option<FillRecord>,
    pub topics_filled_before_flagging: bool,
    pub rule: &'static str,
}

pub fn corpus_sha256(c: &Corpus) -> String {
    // canonical: serde_json::Value sorts object keys; nodes and edges are already in N2 order
    let v = serde_json::to_value(c).expect("corpus serialises");
    crate::sha256_hex(v.to_string().as_bytes())
}

pub fn record(c: &Corpus, seed: u64, rep: &Report, flags: Flags, verdict: VerdictRecord, fill: Option<FillRecord>) -> Audit {
    let non_claims = c.nodes.iter().filter(|n| n.kind != Kind::Claim).count() as i64;
    Audit {
        format: FORMAT, rule_hash: crate::rule_hash(), corpus_sha256: corpus_sha256(c), seed,
        nodes: c.nodes.len(), edges: c.edges.len(), topics: c.topics(), ingest_errors: c.ingest_errors.clone(),
        h0: rep.h0.dim, h0_status_only: rep.h0.dim as i64 - non_claims, h0_ambiguous: rep.h0.largest_counted_zero.as_ref().map(|p| p.value > rep.h0.zero_tol_min).unwrap_or(false),
        energy: rep.energy_xlx, verdict, flags, topics_filled_before_flagging: fill.is_some(), fill,
        rule: "flag iff discord > 0.5 (LAWS.bend L8–L10: iff statuses differ / iff level(source) != assert_level(claim)); topic edges: 16·(Δs)² > 0.5 on the filled s (D9)",
    }
}

/// The subset of an audit a diff needs (what we read back from a baseline audit.json).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct AuditHead {
    pub format: String,
    #[serde(default)]
    pub rule_hash: Option<String>,
    pub corpus_sha256: String,
    pub h0: usize,
    pub flags: Flags,
}

pub fn read_baseline(path: &std::path::Path) -> Result<AuditHead, String> {
    let t = std::fs::read_to_string(path).map_err(|e| format!("read baseline {}: {e}", path.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("baseline {}: {e}", path.display()))
}
