# Atom pipeline for Product 1 (per Touchstone §9b) — replaces the Python layer

| Atom | Laws | Bend (proven) | Haskell correlate | Ship | Status |
| --- | --- | --- | --- | --- | --- |
| memory-detect | L8–L13 | Sheaf.bend: Status, level, related_discord, claim_discord, flag | `MemoryDetect.hs` + QuickCheck (same IDs) | Rust: already computed by sheaf-core; bridge B harness | Bend ✓ (10/10 mutants); Haskell/bridges: to build |
| memory-encode | L1, L3 | memory_encode / Edges.ok | `MemoryEncode.hs` | Rust encoder in `sheaf-audit` (links sheaf-cli) | Bend ✓; rest to build |
| verdict | L4–L7 | decode | `Verdict.hs` | Rust / TS | Bend ✓; rest to build |
| audit-runtime (glue) | — (effect signature in interface.lock) | — | — | Rust `sheaf-audit` binary: ingest (JSON, Markdown), fill, flag, baseline diff, exit codes; MCP server in TS strict + Effect | to build; `tool/*.py` is reference only and is deleted once C4–C9 hold |

Verification loop (convergence, after the contract is signed): V = unmet claims C1–C9, must strictly decrease within 3 iterations, cap 12.
