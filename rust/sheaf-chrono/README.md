# sheaf-chrono

A temporal, multi-agent memory core. Every fact an agent writes is kept with **when it was true** (valid time)
and **when it was written** (transaction time). Every write is **checked against what it touches before it is let in**,
and when two memories disagree the system names which two, who said them and since when. It is a Rust library and a CLI,
specified by an operadic law ontology (`neo4j/v2/spec.json`, 152 laws, depth ≤ 3) whose laws are named tests.

## Guarantees (each is a law with a test)

| Guarantee | Law(s) |
|---|---|
| Facts are never edited or deleted; ids are content addresses; replay in any order gives the same state | T0, FACT-ID, T3, LOG-SET |
| Any past state is readable as of (valid time, transaction time), and later writes never change it | T1, T4, AS-GRID |
| No agent can remove or replace another agent's evidence | VIS-AUTH, G-NOERASE |
| Two agents who disagree on a value form a contest; neither value is served | RES-CONTEST, G-NOFWW |
| A write that would create, keep or hide a contradiction is quarantined (kept, attributed, reported) | GAMMA-JUDGE (Q1–Q7), GAMMA-ERASE, GAMMA-NOCREDIT |
| Commits are compare-and-swap on the certified region; write skew is refused | GAMMA-CAS, GAMMA-ORDER |
| A filled (inferred) value is only ever a recommendation, never a recorded value | RC2, G-NOFAB |
| Results are identical across thread counts and cache states | P1, P2, DET |

Known limits are declared as holes in the spec, not hidden. The main ones: snapshot and compile are O(component)
per call (HOLE-COMPILE), echo-freeze (HOLE-RESOLVE), and the gate guards writers who use it, not code that links the
crate and writes the log directly (HOLE-API).

## Quickstart

```sh
cd rust/sheaf-chrono
cargo build --release
B=target/release/sheaf-chrono; F=../../neo4j/fixtures/loan

$B import $F/graph.jsonl --agent system --wall 100 --vf 0 --out log.jsonl        # a Neo4j export → fact log
$B audit  log.jsonl $F/schema.json --v 0                                         # conflicts, witness pairs, fills
$B gate   log.jsonl $F/delta-bad.jsonl $F/schema.json --agent agent-x --wall 200 # would this write be admitted?
$B commit log.jsonl $F/delta-fix.jsonl $F/schema.json --agent system --wall 300  # gate + CAS append, under a lock
$B recall log.jsonl $F/schema.json mem-5 annual_revenue --v 0                     # value + one of 5 tags + provenance
```

Exit codes: `0` coherent / admitted, `2` conflicts / quarantined / stale, `3` refused input (named), `1` usage.

## Formats

- **Fact** (one JSON per line): `subject, attr, value, vf, vt, agent, source, op (assert|supersede|retract), target`,
  plus `id` and `tx` once committed. Structure is facts too: `@labels` (list) and `@rel` (`{type, start, end}`).
- **Graph delta**: Neo4j-style JSONL (`{"type":"node"|"relationship",…}`), attributed with `--agent`.
- **Schema** (`sheaf-schema/v1`): per label, coordinates read from properties with an encoding; per relationship
  type, agree rows between coordinates with gains. τ is the conflict threshold (ω² > τ).

## Verify

```sh
cargo fmt --check && cargo clippy --release --all-targets -- -D warnings
cargo test --release                                   # 68 spec laws + review regressions
cargo run --release -- spec-check ../../neo4j/v2/spec.json ../../neo4j/ledger/ledger.jsonl tests ../../../sheaf-core
```

sheaf-core (beside this repo) is the numerical oracle for the tests only; the library never calls it.
