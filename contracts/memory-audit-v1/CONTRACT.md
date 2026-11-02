# CONTRACT — memory-audit v1 (Product 1, repeatable baseline)   · status: DRAFT, NOT FROZEN · signed_by: (empty — human signs)

Scope: the Memory Integrity Auditor as a repeatable baseline over the unmodified sheaf-core binary, built through the
Touchstone atom pipeline (LAWS.bend signed → PROOF.bend → bridge A → Haskell correlate → bridge B → Rust/TS ship).
Language policy: no Python. Runtime glue in Rust (links sheaf-cli as a library, no subprocess) or TypeScript strict + Effect; Studio in TS.
Fence (writable paths): sheaf-products/{bend,haskell,rust,ts,contracts,experiments}/** — never sheaf-core/**, never contracts/*/contract.lock, never signed_by.
Base subject: sheaf-core @ 825a23b — pinned by hashes of crates/sheaf-cli/src/{v1,report}.rs, crates/sheaf-cohom/src/{relative,spectral,hodge_graph}.rs, crates/sheaf-cell/src/num/tol.rs (the m1 contract hash 7128f2b4…6de is NOT the product’s surface); Bend 2.0.39, Lean 4.34.0, GHC ≥ 9.14 (NOT on this base: every H oracle BLOCKED), rustc ≥ 1.85. Threads pinned to 1 for C5.
Budget (escrowed, proposed): 90 min / 4M tokens per convergence run; 3 runs per night; stop 06:00.

## Claims (each: oracle · tier · able-to-fail receipt)
| ID | Claim (observable outcome) | Oracle | Tier | Able-to-fail receipt |
| --- | --- | --- | --- | --- |
| C1 | L1–L17, I-1, Δ3–Δ5 hold on the abstract layer | `bend PROOF.bend` then `--verdict` | formal (Bend + Lean kernel) | bend/mutate.sh 19/19 killed, E1 equivalent survives — HOLDS today |
| C2 | Bridge A: Bend atoms ≡ Haskell correlate (detect, decode, encoders, diff) | exhaustive over Status×Status×Bool + generated Nat inputs | property | BLOCKED: no haskell/, no ghc on this base |
| C3 | Haskell laws L8–L17, D9, quantize hold as QuickCheck properties under the same IDs (exact Rational) | cabal test, ≥ 2000 cases | property | BLOCKED: no toolchain on this base |
| C4 | Bridge B: Haskell discord ≡ sheaf-core discord on every generated memory spec (abs diff ≤ 1e-9 — what the oracle checks; flags equal); lattice AND filled-topic cases | Rust conformance harness linking sheaf-cli | differential | BROKEN today: the only runnable oracle is Python (experiments/contract_exhaustive.py) and it never exercises a filled topic |
| C5 | Audit is deterministic on the same host with threads = 1: same corpus + seed → byte-identical report.json and audit.json ON DISK (no `_tool` field written) | rerun twice, sha256 of the files | differential | BROKEN today: report.json is written with `_tool.wall_s`; cross-host identity not derivable (v1 dense EVD under faer global parallelism) |
| C6 | Baseline diff gate: a corpus edit that creates a new flag exits 2; no edit exits 0 | fixture corpus + two edits | integration | remove the edit → exit 0 |
| C7 | Topics are filled before flagging on a 1-dim topic stalk; `unique` reported from relative H⁰ | report fields present; unique = true on sample | integration | isolated topic (no incident edge) → h0_relative ≥ 1, unique = false (the old receipt "pin only sources" cannot fail: claims are reached through claim_of) |
| C8 | Corpus validation refuses unknown status/kind/endpoint/self-loop/duplicate edge with the item named, on BOTH adapters (ingest must not mask it) | 5 fixture corpora (TO WRITE) | integration | each fixture must be refused; a valid corpus must pass |
| C9 | No Python in the shipped or verifier path | hook guard + `find sheaf-products -name "*.py"` = 0 over the WHOLE repo | lint | BROKEN today by construction (tool/, experiments/ are Python); receipt flips when the Rust runtime lands |

interface.lock (to be generated): law IDs L1–L13 · type hash of the Haskell correlate · effect signature of the audit (reads corpus, spawns nothing, writes out/) · Bend proof hash.

HOLES (known, recorded): Bend proves on unbounded Nat; the core computes f64 — discord equality is checked exhaustively on the finite status universe (C4), not proven. Floating-point behaviour of harmonic extension is outside the laws (certified residual only).

## Review ledger (2 Nov, three independent Fable checkers: operadic 9/9/2, Touchstone 8/9/4, math-fidelity 6/6/3)
Fixed in this pass (Bend): L14 endpoints in range, L15 levels pinned, L16 discord = gap², L17 threshold rows, Δ4/Δ5 diff laws; mutation gate now preconditions on typechecking and carries 19 non-equivalent + 1 signed-equivalent mutant (19/19 killed). Ontology v2: fill as a depth-3 subtree, `record` and `emit` nodes, interface laws on every edge, seven HOLEs recorded, R laws cited by test name, SPEC-inherited vs product-defined detection laws separated, G1 witness corrected (cross-host determinism not derivable from v1), G4/G5 marked OPEN.
Product-1 consequence of core A9: w := δx, so harmonic ≡ 0 and the verdict is binary (Consistent/Local); the four-way decoder serves the w-cochain products. H⁰ headline counts the unused assertiveness coordinates of non-claims (sample 7 = 1 + 6): report h0 − #non-claims.
Still open before freeze: Haskell correlate (C2/C3), Rust runtime + non-Python oracles (C4–C9), interface.lock (law IDs 1:1 per `law`, type hash, effect signature, Bend proof hash, v1 file hashes), Δ2 on a label-keyed Flag, D9 oracle for filled topics, five C8 fixtures.
