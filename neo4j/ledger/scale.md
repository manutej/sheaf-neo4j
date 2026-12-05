# SCALE seat — does it scale with compute, and what must change

Rows: `scale.jsonl` (23: 7 P1, 13 P2, 3 P3). Probe crate: `/home/claude/ledger-probes/scale/` (binary
`/home/claude/sheaf-core/target/release/scale-probe <phases|par|fast|gate|mem|blocks|spec> <sparse|ring|star> K m miss`),
raw output in `/home/claude/ledger-probes/scale/out/*.jsonl`. No repo file was edited.

Host: 2 cores, 7 GB, release build, faer 0.24.4, rayon 1.12. Synthetic graphs: one label, one scalar coordinate,
unit gains; `sparse` = path plus m/2 random chords (mean degree 3), `ring` = cycle; K components of m coordinates;
`miss` = fraction of values absent. **Speedup beyond 2 cores was not measured** — the 4- and 8-thread runs are
oversubscribed and only show that results stay identical and time stays flat.

## Answer

No. Today the engine uses one core, recomputes everything on every write, and its cost and memory per coordinate are
set by copies and by a spectral stage whose output the product discards. The mathematics is not the obstacle: the
sheaf Laplacian is block-diagonal over components, and recorded values cut components further. The engine does not
use either fact.

## Numbers

**Audit, whole pipeline (ms; peak RSS)**

| graph | coords | no missing | 30% missing | peak RSS |
|---|---|---|---|---|
| 1000 × 10 | 10,000 | 356 | 676 | 117–137 MB |
| 5000 × 10 | 50,000 | 3,323 | 5,836 | 581–682 MB |
| 250 × 200 | 50,000 | 5,794 | 6,683 | 612–711 MB |
| 1 × 10,000 sparse | 10,000 | 4,261 | 15,037 | 129–147 MB |
| 1 × 50,000 sparse | 50,000 | 28,791 | 53,707 | 637–737 MB |
| 1 × 4,000 ring | 4,000 | 8,468 | — | 45 MB |

Ring: 1,000 → 210 ms, 2,000 → 2,348 ms, 4,000 → 8,468 ms (cost follows diameter, not size).

**Where the time goes** (50,000 coords)

| phase | 5000 × 10, no missing | 1 × 50,000, 30% missing |
|---|---|---|
| ingest | 144 | 164 |
| compile | 217 | 250 |
| fill (a full core analysis + extension) | 8 | 27,530 |
| spec → JSON string → core parse | 536 | 527 |
| core analyze | 917 (spectral 318) | 25,345 (spectral ≈ 25,000) |
| localize + report + digest (remainder) | ≈ 1,650 | within run-to-run noise |
| audit (compile onward; ingest is outside it) | 3,323 | 53,707 |

**Cores.** Whole-graph fill + analyze at 1 vs 2 threads: 3,154 / 2,762 ms, 5,974 / 6,150 ms, 21,223 / 19,479 ms.
One core call per component under rayon, same core, same inputs:

| graph (30% missing) | 1 thread | 2 threads | speedup | 4 | 8 | digest equal at 1/2/4/8 and serial |
|---|---|---|---|---|---|---|
| 5000 × 10 | 1,936 | 1,106 | 1.75× | 1,027 | 1,130 | yes |
| 250 × 200 | 4,717 | 2,280 | 2.07× | 2,450 | 2,591 | yes |
| 40 × 1000 | 21,365 | 10,415 | 2.05× | 9,995 | 11,148 | yes |

**Without the core's spectral stage** (probe `solve_fast`: holonomy for H⁰, one pass for discord, per-component CG
fill), 2 threads: 5000 × 10 → 14.6 ms; 40 × 1000 → 40 ms (core: 10,415); 1 × 50,000 → 109 ms (core: 52,875);
1 × 200,000 → 545 ms; 20,000 × 10 → 55 ms. Agreement with the core: max |Δx| 1.0e-12, max |Δdiscord| ≤ 1.1e-14,
H⁰/H¹ equal. Its limit: ring of 50,000 with 99% missing takes 3,057 ms (CG on a long chain).

**Gate, delta = 1 node + 1 relationship**

| base | gate today | dirty component | solve dirty only | verdict size |
|---|---|---|---|---|
| 5000 × 10 (50,001 coords) | 7,596 ms | 1 of 5,000 (11 coords) | 1.1 ms | 48.7 MB |
| 250 × 200 | 14,411 ms | 1 of 250 (201 coords) | 41 ms | 54.2 MB |
| 1 × 10,000 | 20,103 ms | 1 of 1 (all) | 19,872 ms | 10.9 MB |

Hashing all 5,000 components: 19–28 ms. Without persistent state, merge + compile + split of both sides is 960 ms.

**Memory** (50,000 coords): text 13.4 MB → Graph +55 → CoordSheaf +65 → spec Value +184 → spec string +8 → core Spec
+79 = 407 MB before any solve. Per-component path peak: 146 MB.

**Giant component** (one component, 50,000 coords): interior blocks after cutting at recorded values —
10% missing: 4,242 blocks, largest 10 · 30%: 8,307, largest 44 · 50%: largest 11,248 · 70%: 30,450 · 90%: 44,504.

## Top 5 findings

1. **SCALE-01 (P1, wrong result).** The same write is REJECTed on a clean base and ADMITted when an unrelated old
   conflict of energy 4e6 sits elsewhere in the graph. Γ2 subtracts two global energies that the core has rounded to
   12 significant digits; ε is absolute. Reproduce: `out/eps/{clean,dirty,delta}.jsonl`.
2. **SCALE-04 (P1).** A component's filled values depend on unrelated components (69 fills and 150 discords differ in
   bits at 200 × 10; up to 6.5e-11 at 5000 × 10). The core solves the fill over the whole graph and picks its route
   from the total missing count. Until this is fixed, incremental cannot equal full byte for byte.
3. **SCALE-02 (P1).** Each audit runs the full core analysis twice and reads five numbers from it; the spectral stage
   it discards is about 95% of the time on a large component. Removing it is worth 250–490× here.
4. **SCALE-03 + SCALE-05 (P1).** The gate re-audits everything twice per write, and a second core buys at most 14%.
   Per-component dispatch gave 1.75–2.07× on 2 cores with bit-identical output at every thread count.
5. **SCALE-07 (P2).** The core's own v1 report changes bytes with thread count on dense components (three hashes at
   1, 2, 8 threads); ADR-017 fixed m1 only. The product report is stable only because it does not read those fields.

Also measured: quadratic time in the number of ungrounded components (SCALE-08: 32,000 components 14.5 s vs 3.8 s
control); a 1,500-coordinate cliff where the uniqueness certificate disappears (SCALE-18).

## Recommended design move

Make the **content-addressed block** the unit of everything: compute, cache, parallel task, shard, version.

```
ingest (streaming, schema-projected, columnar)
  → partition: components, then interior blocks cut at recorded values     (union-find, kept as state)
  → key(block) = sha256(engine ‖ schema ‖ policy ‖ ids ‖ value bits ‖ rows)
  → solve(block): pure, sequential, route chosen from the block alone      (scalar fast path; core as oracle)
  → store: key → BlockResult                                               (cache = incremental = as-of versions)
  → fold in canonical key order with a fixed summation tree                (report; verdict from dirty blocks only)
```

- Rows between two recorded values need no solve: a parallel map (49% of rows at 30% missing).
- Parallelism lives across blocks, never inside a block's arithmetic that reaches a report.
- A write marks the blocks it touches dirty; the gate compares before/after for those blocks only.
- A shard is a set of blocks; the coordinator only folds.
- One giant block (past the percolation point, or behind an unrecorded hub) is the hard case: warm start with a
  certified residual, then a deterministic separator cut with a Schur complement. Byte identity is promised per fixed
  decomposition, not across decompositions.

Order of work: SCALE-01 and SCALE-08 are small fixes with tests today. SCALE-04 → SCALE-05 (per-component, parallel)
is the first structural step and already works through the unmodified core. SCALE-02 (fast path) and SCALE-12
(block store) follow; SCALE-13/14/17 build on them.

## Laws for the v2 ontology

**Global**
- **DET** — report = canonical_fold(sorted by key, BlockResult(key)). Byte identity for one engine version on one
  target and CPU feature level; integers, verdicts and witness sets equal everywhere; declared rounding otherwise.
  Replaces G1.
- **P1 parallel == serial** — report bytes do not depend on thread count or schedule. (R; measured on 3 configs at
  1/2/4/8 threads.)
- **P2 incremental == full** — report(apply(state(base), Δ)) is byte-identical to report(full(base ∪ Δ)), and
  blocks solved = blocks whose key changed. (S, then X on a bounded domain.)
- **P5 shard invariance** — report bytes do not depend on shard count or placement. (R)
- **T-INC** — audit(as-of t) equals a full audit of the snapshot at t; work bounded by blocks that differ from the
  nearest cached version. (R)

**Interface**
- **LOC** (partition → solve) — a block's result is a function of the block alone; the solver route is chosen from
  the block's own size. P1, P2, P5 reduce to LOC + the fixed fold.
- **C-KEY** (solve → store) — equal keys ⇒ byte-equal results.
- **ADD** (store → fold) — H⁰, H¹ are exact integer sums; energy is defined as the fixed-order sum of block energies.
- **Γ-LOC** (store → gate) — the energy rule is Σ over dirty blocks of (after − before); a disjoint component never
  changes a verdict.
- **I1** (product → core) — typed entry and JSON entry give the same core Report.
- **N-STREAM** (ingest) — streaming and batch ingest give the same canonical digest and errors; resident memory is
  independent of non-schema properties.
- **O1** (gate → caller) — |verdict| = O(|Δ| + witnesses).

**Local**
- **S1** (solve) — scalar fast path agrees with the core: H⁰, H¹ exactly, values to 1e-9. (X on the C3 domain + S)
- **B1** (partition) — fill(block) depends only on its rows and the recorded values on its rim.
- **P3 cost bound** (solve) — work(block) ≤ c·(rows + coords)·log(coords) counted operations; over budget returns an
  `over-budget` verdict for that block, never a silent long run or a warning.
- **P3-MEM** (dispatch) — concurrent memory ≤ budget, admitted before dispatch.
- **M1** (compile) — resident bytes ≤ 64·coords + 32·rows + string arena.
- **D1** (solve) — every number that reaches a report is computed sequentially inside a block.
- **SEP** (giant block) — separator solve equals the unsplit solve within the certified residual; the separator is a
  deterministic function of the block.
- **W1** (report) — work counters (blocks, solved, cache hits, route histogram, iterations) are part of the report,
  so P2 and P3 are asserted by counting, not by timing.
