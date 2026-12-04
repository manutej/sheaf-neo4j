//! sheaf-graph — a coherence and composition layer for Neo4j context graphs, one module per node of
//! `neo4j/ONTOLOGY.md`:
//!   1.1 ingest (`graph`) · 1.2 type + 1.3.3 encode (`schema`) · 1.3 compile (`compile`) · 1.4 fill, 1.5 analyze,
//!   1.6 localize (`coherence`) · 1.7 gate (`gate`) · 1.8 operad (`operad`) · 1.9 skill-sheaf, 1.10 drift
//!   (`skillsheaf`) · 1.11 emit (`cypher`).
//! The sheaf mathematics is sheaf-core's (`sheaf_cli::v1`), called as a library and never modified.
pub mod graph;
pub mod schema;
pub mod compile;
pub mod coherence;
pub mod gate;
pub mod operad;
pub mod skillsheaf;
pub mod cypher;

/// Run the core on a JSON spec (+ optional boundary). The one place this crate touches sheaf-core.
pub fn core_analyze(spec: &serde_json::Value, boundary: Option<&serde_json::Value>) -> Result<sheaf_cli::report::Report, String> {
    use sheaf_cli::v1;
    let mut s = v1::parse(&spec.to_string()).map_err(|e| format!("core refused the spec: {e}"))?;
    if let Some(b) = boundary { s.boundary = Some(v1::parse_boundary(&b.to_string(), &s).map_err(|e| format!("core refused the boundary: {e}"))?); }
    Ok(v1::analyze(&s, None).0)
}

/// sha256 hex of bytes (provenance in reports).
pub fn sha256_hex(b: &[u8]) -> String { use sha2::{Digest, Sha256}; let h = Sha256::digest(b); h.iter().map(|x| format!("{x:02x}")).collect() }
