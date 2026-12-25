# sheaf-neo4j

The product, specification, and verification repository built over the **unmodified** sibling `sheaf-core` engine.
It contains three Rust product runtimes (`sheaf-chrono`, `sheaf-graph`, `sheaf-audit`), a Python CLI + MCP tool surface
(`tool/`), Neo4j schemas/Cypher/specs/plugin (`neo4j/`), formal and property law layers (`bend/`, `haskell/`, `contracts/`),
planted-fault validation experiments (`experiments/`), and a report viewer (`studio/`).

## Repository layout

```
.github/       CI workflow (sheaf-chrono.yml) running fmt, clippy, release tests, and spec-check for sheaf-chrono and sheaf-graph
bend/          Bend 2 abstract layer: Sheaf.bend, LAWS.bend, PROOF.bend, PROOF.bendtt, OPEN.bend, ONTOLOGY.md, mutate.sh, lock.sh
contracts/     Product contract for Product 1 (contracts/memory-audit-v1/CONTRACT.md: claims C1–C9 and acceptance receipts)
experiments/   Planted-fault benchmarks (run_all.py -> results.json), exhaustive contract check, Bend-vs-Python differential check, corpora, sample reports
haskell/       Haskell QuickCheck correlate (Sheaf.hs, Laws.hs, Bridge.hs, run.sh) mirroring Bend laws and Bridge A output
neo4j/         v2 operadic spec (v2/spec.json, SPEC.md), adversarial ledger, Cypher scripts, live Neo4j RUNBOOK.md, fixtures, research atoms, Claude plugin, viewers
rust/          Rust product crates: sheaf-chrono (bitemporal memory core), sheaf-graph (Neo4j coherence + skill operads), sheaf-audit (Product 1 runtime)
scripts/       Repository maintenance utilities (readme_counts.py generates and verifies the spec/law counts table below)
studio/        index.html — Studio v0 browser viewer for frontier-sheaf/report-v1 JSON reports (sample embedded)
tests/         Python unittest regression suite (undetermined verdicts, documented MCP command, README/spec sync)
tool/          Python stdlib CLI + stdio MCP server over sheaf-core: sheaf_tool.py, adapters.py, mcp_server.py, memory_audit.py
```

Root metadata files: `ATOMS.md` (Product 1 atom pipeline status) and `interface.lock` (Touchstone lockfile written and
checked by `bend/lock.sh`).

## Products and runtimes

Which runtime is the product depends on the surface:

- **`rust/sheaf-chrono` (Rust library + CLI — primary bitemporal memory core)**: Append-only, content-addressed,
  bitemporal multi-agent memory engine (`import`, `audit`, `gate`, `commit`, `recall`, `spec-check`). Specified by
  `neo4j/v2/spec.json`; depends on `sheaf-graph` (which transitively links `../sheaf-core/crates/sheaf-cli` into the
  library/CLI), while `sheaf-chrono`'s own `src/` never calls `sheaf-cli` directly and declares it under
  `[dev-dependencies]` as a test oracle.
- **`rust/sheaf-graph` (Rust library + CLI — Neo4j coherence & composition runtime)**: Coherence auditing, write gating,
  Cypher writeback generation, and operadic skill composition (`audit`, `gate`, `constraints`, `check`, `compose`,
  `bridge`, `drift`, `skill-cypher`, `load-cypher`). Links `../sheaf-core/crates/sheaf-cli` directly as a library with
  no network I/O (see `neo4j/RUNBOOK.md` for live Neo4j steps).
- **`rust/sheaf-audit` (Rust library + CLI — Product 1 runtime)**: Deterministic Rust runtime for the Memory Integrity
  Auditor (`sheaf-audit run`), linking `../sheaf-core/crates/sheaf-cli` directly as a library without subprocesses.
  `tool/memory_audit.py` is the Python reference baseline CLI for the same workflow.
- **`tool/` (Python stdlib CLI + MCP server)**: Agent-facing tool surface over the unmodified `sheaf-core` binary
  (`SHEAF_BIN`): `tool.sheaf_tool` (`analyze`, `extend`, `explain`), `tool.adapters` (domain encoders),
  `tool.mcp_server` (JSON-RPC 2.0 MCP over stdio), and `tool.memory_audit` (reference Python baseline).
- **`neo4j/plugin/sheaf-neo4j` (Claude Code plugin)**: Cited Neo4j documentation engine and skills driving the
  `sheaf-chrono` CLI.
- **`studio/index.html` & `neo4j/{viewer,explainer}/`**: Static browser viewers for `frontier-sheaf/report-v1` reports
  and Neo4j coherence/bitemporal explainers.

## Specification and law counts

Generated from `neo4j/v2/spec.json` (plus `bend/LAWS.bend`, `bend/OPEN.bend`, and `haskell/Laws.hs`) via
`python3 scripts/readme_counts.py --write` and verified with `python3 scripts/readme_counts.py --check`.
`neo4j/v2/spec.json` is the single source of truth for `sheaf-chrono` specification counts (superseding earlier counts
cited in crate prose).

<!-- BEGIN:spec-counts -->
| Source | Metric | Count | Breakdown |
| --- | --- | ---: | --- |
| `neo4j/v2/spec.json` (v2.0) | Nodes | 55 | 36 executed, 19 target |
| `neo4j/v2/spec.json` | Edges | 29 | Sibling interface edges |
| `neo4j/v2/spec.json` | Laws | 171 | 122 executed-tier, 49 target-tier (R=69, X=15, S=3, C=6, P=29, B=7, TARGET=42); 87 R/X/S tests named |
| `neo4j/v2/spec.json` | Holes | 19 | Declared specification gaps |
| `neo4j/v2/spec.json` | Addressed P1 rows | 45 | Adversarial ledger P1 rows mapped to laws/holes |
| `bend/LAWS.bend` | Bend laws | 45 | Kernel-checked abstract laws (`bend/OPEN.bend`: 0 open) |
| `haskell/Laws.hs` | Haskell properties | 47 | QuickCheck properties mirroring Bend laws + H-only laws |
<!-- END:spec-counts -->

## Setup

- **Sibling `sheaf-core` checkout (read-only)**: Place `sheaf-core` beside `sheaf-neo4j` (`../sheaf-core`), because all
  three Rust crates reference `../../../sheaf-core/crates/sheaf-cli`. Build the CLI once for the Python tool layer:
  `(cd ../sheaf-core && cargo build --release -p sheaf-cli)` and export `SHEAF_BIN="$PWD/../sheaf-core/target/release/sheaf"`.
- **Python 3.10+** (stdlib only) for `tool/`, `experiments/`, `tests/`, and `scripts/`.
- **Rust toolchain** (`rustc` ≥ 1.85.1, `cargo`) for `rust/sheaf-chrono`, `rust/sheaf-graph`, and `rust/sheaf-audit`.
- **Optional formal/property toolchains**: Bend 2 + Lean 4.34.0 for `bend/` proofs and `experiments.differential`;
  GHC + QuickCheck for `haskell/run.sh`.

## Verification protocol

Each group below verifies a distinct layer. In particular, the Bend/Python steps do **not** test `rust/sheaf-chrono`,
`rust/sheaf-graph`, or `rust/sheaf-audit`—run the Rust commands in section B for those crates.

### A. Python tool layer, experiments, and README checks

Covers `tool/`, `tests/`, `scripts/`, and the Python-to-`sheaf-core` detection contract (`experiments/`). Does **not**
cover the Rust crates in `rust/` or the Bend/Haskell proof layers.

```sh
python3 -m unittest discover -s tests
python3 scripts/readme_counts.py --check
SHEAF_BIN=../sheaf-core/target/release/sheaf python3 -m experiments.contract_exhaustive
SHEAF_BIN=../sheaf-core/target/release/sheaf python3 -m experiments.run_all
```

### B. Rust product runtimes (`sheaf-chrono`, `sheaf-graph`, `sheaf-audit`)

Covers the shipped Rust libraries/CLIs and `neo4j/v2/spec.json` K1–K9 self-consistency (always use `--release`).
CI (`.github/workflows/sheaf-chrono.yml`) runs the `sheaf-chrono` and `sheaf-graph` checks below.

```sh
(cd rust/sheaf-chrono && cargo test --release)
(cd rust/sheaf-chrono && cargo run --release -- spec-check ../../neo4j/v2/spec.json ../../neo4j/ledger/ledger.jsonl tests ../../../sheaf-core)
(cd rust/sheaf-graph && cargo test --release)
(cd rust/sheaf-audit && cargo test --release)
```

### C. Formal & property layers (optional toolchains: `bend`, `lean`, `ghc`)

Covers the abstract data layer, encoders, and verdict decoder for Product 1 (`bend/`, `haskell/`). Does **not** cover
floating-point numerics, `rust/sheaf-chrono`, or `rust/sheaf-graph`.

```sh
bend bend/PROOF.bend                    # abstract Bend proofs (requires bend)
bend bend/PROOF.bend --verdict          # Lean kernel agreement (requires bend + lean)
python3 -m experiments.differential     # Python adapters match Bend encoders on concrete fixtures; Bend decoder matches raw experiment reports + 360 seeded random/boundary inputs (requires bend)
bash haskell/run.sh                     # Haskell law-id match, QuickCheck, Bridge A (requires ghc + QuickCheck + bend)
```

### D. Sibling `sheaf-core` oracle

Covers the unmodified numerical core in `../sheaf-core` (does **not** run tests in `sheaf-neo4j`):

```sh
(cd ../sheaf-core && cargo test --release --workspace)
```

## Product 1 baseline (repeatable memory audit)

Rust runtime (`rust/sheaf-audit`):

```sh
(cd rust/sheaf-audit && cargo run --release -- run ../../experiments/corpus/sample-wiki --out /tmp/sheaf-audit-rs --selftest)
```

Python reference CLI (`tool/memory_audit.py`; exits `2` when new flags appear vs `--baseline`):

```sh
SHEAF_BIN=../sheaf-core/target/release/sheaf python3 -m tool.memory_audit run experiments/corpus/sample-wiki --out /tmp/sheaf-audit-py --selftest
SHEAF_BIN=../sheaf-core/target/release/sheaf python3 -m tool.memory_audit run experiments/corpus/sample-wiki --out /tmp/sheaf-audit-py --baseline experiments/corpus/sample-wiki-baseline/audit.json
python -m unittest tests.test_memory_audit                        # a misspelt parent, "assertive: true", and the MCP tool against the auditor
```

## Use as a tool (CLI + MCP)

Run from the `sheaf-neo4j` repo root:

```sh
SHEAF_BIN=../sheaf-core/target/release/sheaf python3 -m tool.sheaf_tool analyze experiments/reports/uc2b_spec.json
SHEAF_BIN=../sheaf-core/target/release/sheaf python3 -m tool.sheaf_tool extend experiments/ontology-self-check/ontology-spec.json experiments/ontology-self-check/pins.json
python3 -m tool.sheaf_tool explain experiments/reports/uc2b_report.json
claude mcp add sheaf -- python3 -m tool.mcp_server   # run from the repo root
```

MCP tools exposed by `tool.mcp_server`: `sheaf_analyze`, `sheaf_extend`, `sheaf_explain`, `sheaf_memory_audit`,
`sheaf_reconcile`, `sheaf_agents_consensus`.

Wording carried everywhere: **certified residual, numerical policy — never "proof"** (sheaf-core ADR-008). The Bend
proofs cover the abstract data layer (structure, encoders, verdict), not the floating-point numerics.
