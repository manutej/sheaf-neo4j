//! sheaf-chrono — a bitemporal, parallel, content-addressed memory core for agent context (neo4j/v2/SPEC.md).
//!   fact   — attributed facts and the append-only log with HLC stamps (T0, T3)
//!   view   — as_of(V, T): the property graph as a derived view; contests and quarantine (T1, T2, T4, T5)
//!   engine — content-addressed blocks, scalar fast path, rayon across blocks, cache, canonical fold (LOC, P1, P2, DET, W1)
//!   audit  — length-free obstruction verdict, located flags, fills, recommendations (Θ3)
//!   gate   — the commit protocol: certificate over valid cells, per-block locality, quarantine, CAS commit (Γ)
//!   recall — the read path with provenance and a coherence tag
//!   spec   — the checker that makes the ontology's structural self-consistency a test
//! sheaf-core is never modified; it is the oracle the fast path is tested against (S1).
pub mod audit;
pub mod engine;
pub mod fact;
pub mod gate;
pub mod ingest;
pub mod overlay;
pub mod recall;
pub mod spec;
pub mod view;

/// Convert a property-graph snapshot (sheaf-graph JSONL) into facts by one agent, valid from `vf` (import path).
pub fn facts_from_graph(
    g: &sheaf_graph::graph::Graph,
    agent: &str,
    source: &str,
    vf: i64,
) -> Vec<fact::Fact> {
    let mut out = vec![];
    for n in &g.nodes {
        out.push(fact::assert(
            &n.id,
            "@labels",
            serde_json::json!(n.labels),
            vf,
            fact::FOREVER,
            agent,
            source,
        ));
        for (k, v) in &n.props {
            out.push(fact::assert(
                &n.id,
                k,
                v.clone(),
                vf,
                fact::FOREVER,
                agent,
                source,
            ));
        }
    }
    for r in &g.rels {
        out.push(fact::assert(
            &r.id,
            "@rel",
            serde_json::json!({"type": r.ty, "start": r.start, "end": r.end}),
            vf,
            fact::FOREVER,
            agent,
            source,
        ));
        for (k, v) in &r.props {
            out.push(fact::assert(
                &r.id,
                k,
                v.clone(),
                vf,
                fact::FOREVER,
                agent,
                source,
            ));
        }
    }
    out
}
