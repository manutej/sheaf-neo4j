# sheaf-products

The product layer over the **unmodified** `sheaf-core` binary: a tool surface for agents (CLI + MCP), one adapter per
use case, the experiments that validate them, a Bend 2 abstract layer with proven laws, and Studio v0.

```
tool/          sheaf_tool.py (analyze / extend / explain + verdict), adapters.py (5 encoders), mcp_server.py (MCP over stdio)
bend/          Sheaf.bend (data, encoders, decoder), LAWS.bend (7 laws), PROOF.bend (proofs + runnable witness), PROOF.bendtt
experiments/   run_all.py -> results.json (planted-fault experiments), differential.py (Bend == Python), reports/ (sample)
studio/        index.html — Studio v0, renders any frontier-sheaf/report-v1 (sample embedded)
```

## Setup

- Build sheaf-core once: `cargo build --release -p sheaf-cli` → `target/release/sheaf`; export `SHEAF_BIN=<that path>`.
- Python 3.10+ (stdlib only).
- Bend 2 (for the proofs): `curl -fsSL https://bend-lang.com/install.sh | sh`, or from source: clone
  https://github.com/bendlang/bend and alias `bend` to `bun <checkout>/bend2/main.ts`. `--verdict` needs Lean 4.34.0 on PATH.

## Verification protocol (run on every change)

1. `bend bend/PROOF.bend` — must print `ALL PROOFS CHECK` (no law open).
2. `bend bend/PROOF.bend --verdict` — the Lean-formalised kernel must agree.
3. `python -m experiments.contract_exhaustive` — the proven detection contract (L8–L10) equals the Rust core on all 210 cases.
4. `python -m experiments.differential` — the Python adapters match the proven Bend encoders on the concrete fixtures and match the Bend decoder on the raw experiment reports plus 360 seeded random/boundary inputs.
5. `python -m experiments.run_all` — every planted fault is still recalled; verdicts unchanged.
6. In sheaf-core: `cargo test --release --workspace` (70/70) and the contract hash `7128f2b4…6de` unchanged.

Status at delivery: 1–6 green (Bend 2.0.39, Lean 4.34.0, rustc 1.97).

## Product 1 baseline (repeatable memory audit)

```
python -m tool.memory_audit run experiments/corpus/sample-wiki --out out/ --selftest
python -m unittest tests.test_memory_audit                        # a misspelt parent, "assertive: true", and the MCP tool against the auditor
python -m tool.memory_audit run <corpus> --out out/ --baseline experiments/corpus/sample-wiki-baseline/audit.json   # exit 2 on new flags
```

## Use as a tool

```
python -m tool.sheaf_tool analyze spec.json          # core report + verdict
python -m tool.sheaf_tool extend spec.json b.json    # harmonic extension + uniqueness certificate
python -m tool.sheaf_tool explain report.json        # plain-language findings
claude mcp add sheaf -- python /abs/path/sheaf-products/tool/mcp_server.py
```

MCP tools: `sheaf_analyze`, `sheaf_extend`, `sheaf_explain`, `sheaf_memory_audit`, `sheaf_reconcile`, `sheaf_agents_consensus`.

Wording carried everywhere: **certified residual, numerical policy — never "proof"** (sheaf-core ADR-008). The Bend
proofs cover the abstract data layer (structure, encoders, verdict), not the floating-point numerics.
