//! ingest: tables and extracted triples into attributed fact deltas (sheaf-mapping/v1, sheaf-triple/v1). Lane B owns this module (neo4j/v2/lanes/LANES.md, contract F1–F6).

/// CLI entry: `Ok((exit code, stdout))` or `Err((exit code, stderr))`.
pub fn cli(_args: &[String]) -> Result<(i32, String), (i32, String)> {
    Err((1, "not implemented".into()))
}
