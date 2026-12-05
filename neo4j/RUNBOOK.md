# sheaf-graph — live Neo4j runbook (for the Mac)

The build workspace could not run Neo4j (no Docker daemon; Maven Central and Neo4j downloads blocked), so the live
round-trip is this runbook (HOLE-N3). Everything below is plain Docker + `curl` + `jq` + `cypher-shell`; `sheaf-graph`
itself never opens a network connection (G4).

## 0. Build

```sh
cd sheaf-products/rust/sheaf-graph
cargo build --release            # links ../../../sheaf-core/crates/sheaf-cli (core read-only)
cargo test --release             # 49 law + regression tests: ~20 s
alias sg=$PWD/target/release/sheaf-graph
```

## 1. Start Neo4j (Community is enough for everything except property-type constraints)

```sh
docker run -d --name sg-neo4j -p 7474:7474 -p 7687:7687 \
  -e NEO4J_AUTH=neo4j/sheafgraph1 neo4j:2026.10.0      # tag per RESEARCH/04 (inferred; check Docker Hub)
export PW=sheafgraph1
```

## 2. Load the loan-approval demo graph (skip for your own graph)

```sh
docker exec -i sg-neo4j cypher-shell -u neo4j -p $PW < ../../neo4j/cypher/load-loan.cypher
```

## 3. Export → audit → write back

```sh
curl -s -u neo4j:$PW -H 'Content-Type: application/json' \
  -d "$(jq -Rs '{statement: .}' ../../neo4j/cypher/export.cypher)" \
  http://localhost:7474/db/neo4j/query/v2 | jq -c '.data.values[][0]' > /tmp/graph.jsonl

sg audit /tmp/graph.jsonl ../../neo4j/fixtures/loan/schema.json --out /tmp/audit --run loan-live-1
# expect: conflicts: 4 conflicts (4 observed), 4 fills, energy 0.667700
# exit codes: 0 coherent · 2 anything else (conflicts, inferred-only, ill-typed values) · 3 invalid input · 1 usage

docker exec -i sg-neo4j cypher-shell -u neo4j -p $PW < /tmp/audit/writeback.cypher
```

Then in Neo4j Browser / Explore:

```cypher
MATCH (run:SheafRun)-[:FOUND]->(o:SheafObstruction)-[:WITNESS]->(n) RETURN run, o, n;
MATCH ()-[r {sheaf_flagged: true}]->() RETURN type(r), r.sheaf_discord ORDER BY r.sheaf_discord DESC;
```

Run the writeback twice and compare `MATCH (n) RETURN count(n)` — E2 (idempotence) is verified live only here.

## 4. Gate a proposed agent write

```sh
sg gate /tmp/graph.jsonl ../../neo4j/fixtures/loan/delta-bad.jsonl ../../neo4j/fixtures/loan/schema.json
# REJECT — r-95 (dec-8 -[APPLIED_POLICY]-> pol-1): max_risk = 0.75 disagrees with max_risk = 0.6
```

Wire it in front of the agent's write tool: the agent proposes a delta (JSONL), the gate answers ADMIT (exit 0) or
REJECT (exit 2) with named witnesses, and only ADMIT deltas reach `write-cypher`.

## 5. Skills: compose, persist, check a run

```sh
S=../../neo4j/fixtures/loan
sg check $S/skills.json
sg compose $S/skills.json loan_approval risk_model risk_pipeline --out /tmp/composite.json
sg bridge  $S/skills.json loan_approval risk_model risk_pipeline     # K2 holds
sg skill-cypher $S/skills.json /tmp/composite.json | docker exec -i sg-neo4j cypher-shell -u neo4j -p $PW
sg drift $S/skills.json /tmp/composite.json $S/run-drift.json        # drift at risk_model/tierize.tier -> decide.tier
```

A run file maps port ends to recorded values: `src:<step>.<port>` (what a step emitted), `tgt:<step>.<port>` (what a
step consumed), `$in` / `$out` for the skill interface. From `neo4j-agent-memory` traces, one `:ReasoningStep` with
`step`, `port`, `role` ('in'|'out') and `value` properties maps to one entry (role 'out' → `src:`, 'in' → `tgt:`).

## 6. Enterprise / Aura only (numeric coordinates get `IS :: INTEGER | FLOAT`; verify your version accepts type unions)

```sh
sg constraints ../../neo4j/fixtures/loan/schema.json | docker exec -i sg-neo4j cypher-shell -u neo4j -p $PW
```

## Next (not built)
- CDC consumer: `db.cdc.query` batches as gate deltas (Enterprise/Aura; RESEARCH/04).
- GDS Pregel port of the fill: scalar stalks fit Pregel's double messages (RESEARCH/02); needs a plugin jar, not AuraDS.
- Edge-cochain mode (`w`): relationships that assert differences, so the Hodge split's harmonic part reports
  contradictions no single node can fix (multi-agent consensus).
- Bend proofs of O2–O6 and K2 in general (HOLE-N1), Haskell cross-checks.
