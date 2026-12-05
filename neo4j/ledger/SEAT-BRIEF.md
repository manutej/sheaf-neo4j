# Adversarial ledger — seat brief (shared by all seats)

Target: a frontier context-memory and knowledge system for agents: operadic ontological spec, Rust core, temporal
(bitemporal), scaling in parallel with compute. Current state to attack (read before writing):
- /home/claude/sheaf-products/neo4j/ONTOLOGY.md (law ontology v1.2), REVIEW.md (independent review + re-check, HOLES)
- /home/claude/sheaf-products/rust/sheaf-graph/src/*.rs and tests/*.rs (runtime, 56 tests)
- /home/claude/sheaf-core (read-only Rust core on faer: crates/sheaf-cli/src/v1.rs, report.rs; docs/V1.md, DECISIONS.md, ROADMAP.md)
- /home/claude/sheaf-products/{bend/ONTOLOGY.md, rust/sheaf-audit} (sister product: memory integrity audit)
- /home/claude/sheaf-products/neo4j/RESEARCH/*.md (Neo4j docs + frontier prior-art digests)
Binary: /home/claude/sheaf-core/target/release/sheaf-graph. Build/test: `cd /home/claude/sheaf-products/rust/sheaf-graph && CARGO_TARGET_DIR=/home/claude/sheaf-core/target cargo test --release`.
Do NOT edit any repo file except your own seat files. Probes go under /home/claude/ledger-probes/<seat>/.

Method (adversarial): assume the current design is wrong or insufficient for the target. Find what breaks, what is
missing, and what would make it frontier. Every row must be falsifiable: give evidence you observed (file:line, a
probe you ran with its output, or a cited source URL you read) and a falsifier (the test that would show the row is
wrong or fixed). No row from vibes. Rank by severity: P1 (wrong result / blocks the target), P2 (material gap), P3.

Output (Write tool):
1. /home/claude/sheaf-products/neo4j/ledger/<seat>.jsonl — one JSON per line:
   {"id":"<SEAT>-NN","seat":"<seat>","element":"ontology node id or file:line","kind":"defect|gap|opportunity|law",
    "severity":"P1|P2|P3","claim":"one sentence","evidence":"what you observed / source","proposed":"the change, ideally as a law statement with tier (R/X/S/B)",
    "falsifier":"test that decides it","depends_on":["other ids"],"effort":"S|M|L"}
2. /home/claude/sheaf-products/neo4j/ledger/<seat>.md — short narrative: top 5 findings, the design move you
   recommend for your angle, and the laws you would put in the v2 ontology (global / interface / local).
Aim for 15–30 rows. Return a 10-line summary.
