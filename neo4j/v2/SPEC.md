# Sheaf Chrono — operadic ontological specification v2.0 · 5 Dec 2026

A bitemporal, attributed, content-addressed memory core. Rust crate `rust/sheaf-chrono` (depends on `sheaf-graph` for
schema, encoders and compile; uses the unmodified sheaf-core, `sheaf_cli::v1`, only as a test oracle).
Machine-readable twin: `spec.json` (checked by `sheaf-chrono spec-check`, rules K1–K9). Sections 5–8 of this file are
generated from `spec.json`.

This version answers the adversarial ledger (`../ledger/LEDGER.md`, 126 rows, 45 P1). The four moves the panel converged
on are the four executed subtrees: **the fact log is the primitive** (1.1), **the property graph is a derived as-of view**
(1.2), **the content-addressed block is the unit of compute, cache and parallelism** (1.3, 1.4), **the gate is a commit
protocol over the log** (1.5). A read path (1.6) and provenance (1.7) complete the executed scope. Everything else in the
ledger is specified as TARGET with laws and acceptance tests (1.8–1.10 and three target leaves), so the roadmap is part of
the ontology.

```
chrono : Log × Schema × (V, T) × Δ → Recall × Audit × Certificate
```

**Tiers.** R = a named Rust test · X = exhaustive on a stated bounded domain · S = seeded sample (says nothing about inputs
it did not draw) · C = inherited sheaf-core test, cited by name · P = policy or by-construction statement (stated, not
tested) · B / H = Bend proof / Haskell QuickCheck, TARGET · TARGET = specified, not built · HOLE = recorded gap.
Wording carried from sheaf-core ADR-008: floats give *certified residuals under a numerical policy — never "proof"*.

## 1. Definitions

### 1.1 Time, facts, log

- **Valid time** `V = i64`. A valid interval is half-open `[vf, vt)`, `vf < vt`; `vt = i64::MAX` is +∞.
- **Transaction time** is a hybrid-logical-clock **stamp** `(wall: i64, counter: u32, agent)`, ordered lexicographically:
  a total order. Stamps are assigned by the log at append and strictly increase (CLK-TICK). `T` is a stamp, or `None` = head.
- **Fact** `= (id, subject, attr, value, [vf, vt), tx, agent, source, op, target, quarantined)`.
  `op ∈ {assert, supersede(target), retract(target)}`. `attr` is a property name or a reserved structural attribute:
  `@labels` (value: list of labels; asserts that the node exists) or `@rel` (value: `{type, start, end}`).
  `id` is a content address of the nine claim fields (FACT-ID); `tx` and `quarantined` are set by the log.
  The **key** of a fact is `(subject, attr)`. A fact names one key and changes nothing else (FACT-WF).
- **Log** = a set of stamped facts, kept in `(stamp, id)` order, append-only (T0, LOG-SET). `L|≤T` is the prefix with
  `stamp ≤ T`; prefixes are the order T1 speaks about.
- **Views.** *Claims view*: every visible fact. *Accepted view*: visible facts with `quarantined = false`. The Claims view
  is a function of the fact set alone (AS-VIEW); it is what a reader is told. The Accepted view is the gate's reference and
  the only source of fill boundaries.

### 1.2 The as-of snapshot

`as_of(L, V, T, view) → Snapshot`. Per key, in this order:

1. **visible**: facts of the view with `stamp ≤ T`.
2. **authority**: a retract or supersede acts on its target only when both are by the same agent; otherwise it is inert
   on the target (VIS-AUTH).
3. **withdrawn**: the target of an effective retract is gone at every V; the target `f` of an effective supersede `g` is
   closed from `g.vf` on (hidden at every `V ≥ g.vf`) — supersession truncates (T5).
4. **per (key, agent)**: among the remaining facts valid at V, the greatest `(stamp, id)` speaks for that agent (T2).
   So a same-agent later assert wins on the overlap only.
5. **across agents**: one value ⇒ the key has that value, with provenance. Different values ⇒ the key is **CONTESTED**:
   a property is omitted from the graph and every claim is listed; a structural key keeps the incumbent (earliest stamp)
   so a contest can never erase a node, a label or a row (RES-CONTEST, MAT-STRUCT).
6. **materialize**: a canonical v1 `Graph`; anything that cannot be placed is listed in `warnings`, never dropped (MAT-TOTAL).

`assert`, `supersede`, `retract` — the table that keeps them apart (agent a, `f = assert v0 on [0, ∞)` at t1, then at t2):

| op at t2 | V = 5 | V = 15 | V = 25 | any V, T < t2 |
|---|---|---|---|---|
| assert v1 on [10, 20) | v0 | v1 | v0 | v0 |
| supersede(f) v1 on [10, 20) | v0 | v1 | — | v0 |
| retract(f) | — | — | — | v0 |

A *correction* ("we were wrong") is `supersede` with `g.vf ≤ f.vf`.

### 1.3 The bitemporal object

Let `P = V × T`. The breakpoints of a log (every `vf`, every finite `vt`, every stamp) cut `P` into finitely many
**cells**; the snapshot is constant on each cell (AS-GRID). The object the laws speak about is

```
G_L : Rect(P)ᵒᵖ → Graph-with-sheaf        G_L(R) = the claims that hold at every point of R = ⋂_{cells c meeting R} G_L(c)
```

contravariant in R (a smaller rectangle keeps more facts, has fewer global sections and a higher obstruction), determined
by its values on cells, with the sheaf on `G_L(R)` obtained by `sheaf_graph::compile` under the schema. **Executed today:**
the point functor `as_of` and its constancy on cells (T1, AS-GRID), which is all the audit, gate, recall and lifetime need.
**Target:** the functor laws on general rectangles and the antitone obstruction (AS-RECT, 1.2.4), and the schema as a
fact of the log (SCH-ASOF, 1.2.5).

Supersession is a new section over a later interval, not a restriction map: it changes later cells and leaves earlier
cells untouched (T4, T5). Time is always an argument, never a clock read.

### 1.4 Block, key, result

`sheaf_graph::compile(snapshot.graph, schema)` gives a coordinate sheaf: one scalar coordinate per (node, schema
coordinate) that takes part in a row; one row per (relationship, agree pair) with `(δx)_row = g_v·x_v − g_u·x_u`.

- **Block** = a connected component of that coordinate graph, in canonical local order (PART-COMP). It is the unit of
  compute, cache, parallel task and — later — shard. Coordinates in no row belong to no block.
- **Key** `= sha256(engine version ‖ schema sha256 ‖ τ ‖ canonical block bytes)` (ENG-KEY).
- **BlockResult** — a function of the block's bytes alone (LOC): `H⁰`, `H¹`, the free section φ (log-magnitude, sign),
  the filled vector, per-row discord, min fill energy `E`, obstruction `O`, intensive obstruction `ω`, witness pair,
  recorded / missing counts, uniqueness, iterations, status.
- **Interior block** (target, 1.3.4): missing coordinates connected through missing coordinates, plus their recorded rim.

### 1.5 Obstruction

For a block with recorded coordinates `B`, recorded vector `x_B` and section space `H⁰` (scalar stalks: `span φ` if the
holonomy is trivial, `{0}` otherwise):

```
O = dist₂²(x_B, res_B H⁰)   = ‖x_B‖² − ⟨x_B, φ_B⟩² / ‖φ_B‖²      (‖x_B‖² when the holonomy is non-trivial)
ω = dist_∞(x_B, res_B H⁰)   = max_{a,b ∈ B} |x_a − ρ_ab·x_b| / (1 + |ρ_ab|),   ρ_ab = φ_a / φ_b      (max_b |x_b| when non-trivial)
ω² ≤ O ≤ |B|·ω²        O = 0 ⇔ ω = 0 ⇔ the recorded values extend to a global section
```

Both are **length-free**: they depend on the recorded values and on gain products along paths, not on how many missing
values lie between them (two records 0 and 1 through n missing values: `O = ω = 0.5` for every n, while fill energy is
`1/(n+1)`) (OBS-LEN). Both are **monotone in evidence** (OBS-MONO). Only `ω` is **intensive**: it does not grow with the
number of recorded values under bounded noise, is not diluted by adding agreeing records, and is the same whether a
relationship carries k pairs or k relationships carry one each (THR-INT). The pair attaining `ω` is the **witness pair** —
the two records that disagree most after transport.

**Thresholds.** One tolerance, `τ` (the schema's policy field; `σ = √τ` is a radius on the encoded scale):

| quantity | role |
|---|---|
| `ω² > τ` | the block is **in conflict** — the only verdict threshold (OBS-THR) |
| max squared row residual of a relationship `> τ` | the relationship is **flagged** — located evidence, read by no verdict (FLAG-LOC) |
| `O`, `E`, totals | reported beside them, never thresholded |

### 1.6 Certificate and commit

`gate(L, Δ, schema) → Certificate`. The basis is `head(L)`. The after-state is the Accepted view of `L|≤basis` plus Δ.

- **Met cells**: elementary valid intervals (breakpoints of all accepted facts at the basis and of Δ) that intersect the
  valid interval of a Δ fact or of a fact it retracts or supersedes. Each is judged at its left end (GAMMA-CELLS).
- **Verdict** ∈ {ADMIT, ADMIT-SUPERSEDING, QUARANTINE}, by the rule Q1–Q7 of GAMMA-JUDGE on the touched blocks of each
  met cell. Budget = `ω² ≤ τ` on the after-state, absolute (GAMMA-NORATCHET).
- **Certificate** `= (format, basis stamp, basis prefix digest, delta digest, schema sha256, τ, engine version,
  principal, verdict, checked_nothing, reasons, cells as maximal runs [v_from, v_to) with per-block (after key, before
  keys, ω and O before/after, reason), region, work)` (GAMMA-CERT). `work` is outside every equality law.
- **Region** = the subjects whose later change invalidates the certificate.
- **Commit** = compare-and-swap: append Δ iff no fact stamped after the basis touches the region (GAMMA-CAS). An ADMIT
  appends accepted facts; a **QUARANTINE appends the same facts with `quarantined = true`**: kept, attributed, reported,
  in the Claims view, never in the Accepted view (GAMMA-QUAR). Nothing is rejected into oblivion.
- An ADMIT that no agree row judged is printed `ADMIT (CHECKED-NOTHING)` (GAMMA-COVER).

### 1.7 Recall

`recall(L, schema, subject, attr, V, T, trust) → (value, tag, claims, provenance, recommendation, witness, checked)`.
Recorded values and tags are computed on the **Claims view** — so they do not depend on which claim the gate saw first
(G-NOFWW); the fill behind a recommendation comes from the **Accepted view**.

| tag | when | value |
|---|---|---|
| `clean` | one claimed value; its block not in conflict; at least one accepted supporter | the claim's value (`checked = false` if no row constrains it) |
| `flagged` | one claimed value, but its block is in conflict, or it is unreadable, or every supporter is quarantined | the claim's value, with the witness pair / reason |
| `contested` | agents claim different values | null; all claims; the structure's recommendation, labelled as such |
| `filled-recommendation` | no claim; a grounded fill in an accepted block that is neither in conflict nor over budget | null; the fill in `recommendation` |
| `unknown` | none of the above | null |

Trust (agent → rank) orders the claims and breaks a silent structure's tie. It is not an input of anything else (G-TRUST).

## 2. The tree (depth ≤ 3)

```
1  chrono                                                                    executed
├─ 1.1  log            : Fact* → Log
│   ├─ 1.1.1 fact        well-formedness, content id
│   ├─ 1.1.2 clock       hybrid logical clock, total order
│   └─ 1.1.3 append      append-only, set semantics
├─ 1.2  as_of          : Log × V × T × View → Snapshot
│   ├─ 1.2.1 visible     prefix ≤ T, authority
│   ├─ 1.2.2 resolve     one claim per (key, agent); contests
│   ├─ 1.2.3 materialize graph, contested, warnings; the grid
│   ├─ 1.2.4 rect        Rect(V×T)ᵒᵖ → Graph                                 TARGET
│   └─ 1.2.5 schema-as-of                                                    TARGET
├─ 1.3  engine         : CoordSheaf × Salt × Cache → BlockResult* × Work
│   ├─ 1.3.1 partition   blocks, keys
│   ├─ 1.3.2 solve       holonomy, fill, discord, O, ω (scalar fast path; the core is the oracle)
│   ├─ 1.3.3 store       cache, rayon across blocks, fold, counters, budget
│   └─ 1.3.4 interior-block  rim cuts, Schur gluing, separators, two-sided bounds   TARGET
├─ 1.4  audit          : Snapshot × Schema → Audit
│   ├─ 1.4.1 obstruct    conflict ⇔ ω² > τ, witness pair
│   ├─ 1.4.2 flags       located evidence
│   ├─ 1.4.3 fills       fills, recommendations for contested keys
│   └─ 1.4.4 lifetime    (valid, tx) cells of a contradiction
├─ 1.5  gate           : Log × Δ → Certificate ; commit
│   ├─ 1.5.1 judge       verdict per met valid cell and touched block
│   ├─ 1.5.2 certify     certificate, coverage, work
│   └─ 1.5.3 commit      compare-and-swap, quarantine
├─ 1.6  recall         : … → value × tag × claims × provenance × recommendation
├─ 1.7  provenance     : agent, source, stamp on every claim; trust names only
├─ 1.8  operad-with-content   (step relations · region gluing · time spans)  TARGET
├─ 1.9  surface               (extract · mcp · bench · resolve)              TARGET
└─ 1.10 operations            (erase · shard · stream · writeback · authority · ledger)   TARGET
```

Edges (interface laws) join siblings only; they are listed in §5.3. A global law's *compose witness* is the list of
local and interface laws it is derived from; the witness graph is acyclic (K5).

## 3. Bounded domains of the X-tier laws

- **D_LOG** — a preamble (subject `n1` labelled by agent `s`), then logs of 0–3 facts on key `(n1, x)` appended one per
  batch at walls 1, 2, 3. Each fact: agent ∈ {a, b}; value ∈ {0, 1}; valid ∈ {[0,10), [5,15), [0,∞), [10,∞)};
  op ∈ {assert, supersede(any earlier fact), retract(any earlier fact, by either agent)}.
  By construction 1 + 16 + 16·34 + 16·34·52 = 28,849 logs. Probes: V ∈ {−1, 0, 5, 10, 15, 20}; T ∈ every stamp and None;
  both views. T6 adds a second subject `n2` joined to `n1` by one unit-gain agree row.
- **D_SHEAF** — coordinate sheaves built directly: 2 coordinates, one row; 3 coordinates, every non-empty set of the 3
  pairs; 4 coordinates in the shapes path, star, 4-cycle, 4-cycle + chord; `g_u = 1`, `g_v ∈ {1, 2, −1}` on every row;
  each coordinate missing or recorded with a value in {0, 1, 3} (4 coordinates: {0, 1}).
  By construction 48 + 4,032 + 30,618 = 34,698 cases.
- **D_GATE** — a base of two disjoint blocks A = (a1 — a2), B = (b1 — b2), unit gains, all four values recorded 0 by
  agent `s`; deltas on A by agent `p`: assert `a1.x ∈ {0, 1}` valid on {[0,∞), [10,∞)} (4 deltas); on B by agent `q`
  likewise.

Every X test asserts the number of cases it ran. None of these counts has been run by the author of this file.

## 4. Executed versus target — the honest boundary

**Executed** (must pass as tiers R / X / S / C, or is stated as P): the log with HLC stamps and content ids; both views
of as-of with authority, truncating supersession and contests; the per-block scalar engine with cache, rayon across
blocks and key-order fold; `O`, `ω`, witness pairs and the single intensive threshold; flags as evidence; fills and
recommendations; lifetime over cells; the gate with certificate, runs, region, CAS commit and quarantine; recall with
five tags; provenance on every claim.

**What the executed laws do not give you** — stated here so nobody reads more into them:

1. *No arbitration* (HOLE-RESOLVE). A wrong claim that arrives first stays in the Accepted view; the truth that follows is
   quarantined. Both are then read as `contested` / `flagged`, symmetrically, and neither is served as clean — but the
   system does not decide who is right. Resolution by authority is a target (RS1).
2. *No authentication* (HOLE-AUTHN). The principal is an argument.
3. *An agent can withdraw its own evidence* (HOLE-SELF-RETRACT). It is labelled and stays visible as-of earlier stamps.
4. *Scaling is in solves, not in bookkeeping* (HOLE-COMPILE, HOLE-GIANT). A gate call still builds and compiles whole
   snapshots; one giant block is sequential with a cap that ends in an over-budget verdict. The cost law that is executed
   is the weak one (P3: a counted cap and a verdict); the n·log n bound is a target.
5. *Policy, not theorem*: τ; exact equality across agents on one key (HOLE-TOL); "later stamp wins on the overlap" for one
   agent; "incumbent structure stays" (HOLE-STRUCT-INCUMBENT); "a write into a conflicted block must strictly lower ω".
6. *Floats* (HOLE-FLOAT) and near-trivial holonomy (HOLE-FRAGILE).
7. *No benchmark, no text, no erasure, no MCP, no shards, no streaming, no Neo4j writeback v2*: all TARGET.

**Minimal operad content now?** No. The executed scope uses only the two degenerate instances of black-boxing — disjoint
union of blocks (LOC) and constancy on cells (AS-GRID). Step relations, Schur gluing and their commutation (COMP) are
specified as targets with acceptance tests; building a half version now would add a law with no test that can fail.

### 4.1 Where the crate, as read at 01:04 on 5 Dec, departs from this spec

The builder was ahead of this file. These are the points where its code must move to meet the laws (each is small):

| # | code today | spec | law |
|---|---|---|---|
| 1 | block in conflict ⇔ `O > τ` (extensive in the number of records) | ⇔ `ω² > τ`; report `O` beside it; name the witness pair | OBS-PAIR, OBS-THR, THR-INT |
| 2 | relationship flagged ⇔ sum of its rows' discord `> τ` | ⇔ max row discord `> τ` | FLAG-LOC |
| 3 | a supersede hides its target only where the superseder is valid; no agent check | hides the target at every `V ≥ g.vf`; same agent only; cross-agent ops inert in both views | T5, VIS-AUTH |
| 4 | gate breakpoints taken from the delta's own subjects | from all accepted facts (a neighbour in the block may change inside Δ's interval) | GAMMA-CELLS |
| 5 | certificate cells are instants | maximal runs `[v_from, v_to)`; add schema sha, engine version, principal | GAMMA-CERT, GAMMA-LOC |
| 6 | region = subjects of touched blocks | plus every relationship incident to those nodes and its other endpoint | GAMMA-CERT, GAMMA-CAS |
| 7 | non-converged CG is a warning | status over-budget; no fill published; never ADMIT; `solve_capped(block, cap)` | P3 |
| 8 | a retract is plain ADMIT | ADMIT-SUPERSEDING with displaced ids | GAMMA-ERASE |
| 9 | recall reads the Accepted view; tags clean / conflicted / contested / challenged / filled / absent | values and tags from the Claims view; tags clean / flagged / contested / filled-recommendation / unknown; `trust` argument | RC-TAG, G-NOFWW, G-TRUST |
| 10 | a property on a subject with no visible structure is dropped silently | listed in `warnings` | MAT-TOTAL |
| 11 | `source` may be empty; any `@…` attr accepted; mixed-agent deltas accepted | refused by name | FACT-WF, GAMMA-PRINCIPAL |
| 12 | contested claims sorted by stamp | sorted by (agent, fact id) | RES-CONTEST, RES-SYM |
| 13 | no lifetime function; `Work` has no `over_budget` | `lifetime(log, schema, subject)`; counter added | T6, W1 |

## 5. Law catalogue (generated from spec.json — the two cannot drift)

Tier after each id; the test function, where one is named, is the exact Rust `fn` the builder writes in `rust/sheaf-chrono/tests/`. Ledger rows in brackets.

### 5.1 Global laws — root (executed)

- **T1** (X `law_t1_as_of_monotone`) — As-of is a monotone, idempotent restriction along the log's prefix order. For every log L, view, valid instant V and stamps T ≤ T': (a) prefix: as_of(L, V, T) = as_of(L|≤T, V, T); (b) monotone: L|≤T ⊆ L|≤T' (the visible fact set grows; the snapshot itself need not, because facts end); (c) idempotent: (L|≤T)|≤T' = L|≤T and as_of(L|≤T, V, T') = as_of(L, V, T). Domain D_LOG, both views, probes V ∈ {−1,0,5,10,15,20}, T ∈ every stamp of L and None. *Compose witness:* VIS-PREFIX, LOG-CANON, AS-PURE, IF-LOG-ASOF. [TIME-20, MATH-08, MATH-09]
- **T3** (X `law_t3_replay_determinism`) — Replay determinism. Every snapshot, audit body and recall is a function of the log as a SET of stamped facts: for every permutation and every duplication of the committed facts of L, Log::from_facts gives a log equal to L, and as_of, audit (body) and recall are byte-identical. Arrival order and batching never enter except through the stamps that commit assigned. Domain D_LOG (all 6 permutations of 3 facts, plus each fact duplicated). *Compose witness:* LOG-SET, FACT-ID, CLK-TOTAL, AS-PURE, ENG-PURE, DET. [TIME-22, TIME-03, TIME-12]
- **T4** (X `law_t4_audit_ignores_later_facts`) — The past is not rewritten. For every L, V, T and every continuation M appended after T (so every fact of M has tx > T): as_of(L ++ M, V, T) = as_of(L, V, T), and the audit body and recall at (V, T) are byte-identical. Because commit stamps strictly after the head (CLK-TICK), this holds for every T ≤ head at the time of asking: an as-of answer is final once given. Domain D_LOG prefixes: L = first k facts, M = the rest, k ∈ {0..3}. *Compose witness:* T1, IF-ASOF-ENG, ENG-PURE, IF-ENG-AUDIT, CLK-TICK. [TIME-23, FRONT-02, ADV-20, MATH-03]
- **T6** (X `law_t6_lifetime_equals_pointwise_audit`) — Every contradiction has a lifetime that is computed, not remembered. lifetime(L, schema, subject) is a set of cells (valid cell × tx cell) of the finite grid cut at L's breakpoints; a cell belongs to it iff, in the Claims view at any point (V, T) of the cell, the subject has a contested key or lies in a block in conflict. Law: membership computed by the sweep (one audit per cell corner) equals a fresh pointwise audit at every probe point of the cell (corner and one interior point per cell). 'Began' = least tx of the set, 'ended' = the tx at which the last cell closes; both are read off the set. Domain: D_LOG extended with a second subject n2 linked to n1 by one unit-gain agree row. *Compose witness:* AS-GRID, T4, LIFE-SWEEP, OBS-THR, AS-VIEW. [TIME-25, MATH-11, TIME-09]
- **DET** (R `law_det_canonical_fold`) — Determinism contract (replaces v1 G1). audit.body = canonical_fold(block results in ascending key order): integer totals are exact sums, float totals are summed sequentially in key order, every list is sorted by a stated key. Same (snapshot, schema text, engine version) ⇒ byte-identical body, for any input line order, any cache state and any thread count. Scope of the promise: one engine version, one target triple and CPU feature level; across targets integers, verdicts, tags and witness sets are equal and floats are equal to the last bit only where the platform's f64 arithmetic is IEEE-identical (stated, not tested). *Compose witness:* DET-FOLD, SOL-SEQ, ENG-KEY, AUD-BODY. [SCALE-20, MATH-15, SCALE-07, FRONT-23]
- **P1** (R `law_p1_parallel_equals_serial`) — Parallel == serial, in bytes. engine::run under rayon pools of 1, 2, 4 and 8 threads and engine::run_serial return identical BlockResult vectors, and the audit bodies are byte-identical. Fixtures: ≥ 200 blocks of mixed size (2–400 coordinates), 30 % missing values, including blocks that take the CG route. *Compose witness:* LOC, SOL-SEQ, DET-FOLD. [SCALE-05, SCALE-06, FRONT-19]
- **P2** (S `law_p2_incremental_equals_full`) — Incremental == full. For a base log and a delta Δ: the audit of the after-snapshot computed with the cache left warm by the base audit has a body byte-identical to the audit computed with an empty cache, and work.solved (warm) equals the number of after-block keys that were not in the cache — i.e. only blocks whose content changed are solved. Seeded sample: 200 (base, Δ) pairs, seed stated in the test; says nothing about inputs it did not draw. *Compose witness:* LOC, C-KEY, DET-FOLD, W1. [SCALE-03, SCALE-12, FRONT-09, SCALE-22]
- **GAMMA-LOC** (X `law_gamma_loc_disjoint_base_never_changes_verdict`) — Γ-LOC. The certificate of a delta depends only on the blocks it touches: for every base L, delta Δ and every set U of facts (tx ≤ basis) none of whose subjects lies in the certificate's region, gate(L ∪ U, Δ) and gate(L, Δ) have the same verdict, checked_nothing, reasons, cells (runs) and region. In particular an unrelated conflict of any size elsewhere never switches a rule off or on. Domain D_GATE: 4 deltas on block A × U ∈ {∅, a coherent block, a block in conflict, a block in conflict at scale 4e6 with breakpoints inside Δ's interval}. *Compose witness:* LOC, IF-AUDIT-GATE, OBS-THR, THR-INT, GAMMA-CERT, GAMMA-CELLS. [SCALE-01, ADV-10, ADV-25, MATH-02, ADV-05]
- **GAMMA-ORDER** (X `law_gamma_order_disjoint_deltas_commute`) — Γ-ORDER. Deltas with disjoint regions commute. If Δ1 and Δ2 are gated at the same basis and no subject of one lies in the region of the other, then both commits succeed in either order under CAS without re-gating; the two resulting logs hold the same fact ids with the same quarantined flags; the certificates are equal; and the audits at the head are equal after erasing stamps. Deltas whose regions meet are serialised by GAMMA-CAS: the second commit is Stale and must be re-gated. Domain D_GATE: all 16 pairs (Δ on block A, Δ' on block B), both orders. *Compose witness:* GAMMA-LOC, GAMMA-CAS, LOG-SET, FACT-ID. [ADV-25, MATH-02, ADV-07, TIME-05, ADV-01]
- **GAMMA-CLOSED** (S `law_gamma_closed_admitted_sequences_stay_within_budget`) — Γ-CLOSED. Admission is closed under composition. Starting from a log whose Accepted view has no block in conflict at any valid cell, after ANY sequence of gate + commit steps under CAS (whatever the verdicts, including stale retries) the Accepted view still has no block in conflict at any valid cell: ADMIT and ADMIT-SUPERSEDING deltas keep every touched block within budget (ω² ≤ τ, an absolute bound), and QUARANTINE deltas never enter the Accepted view. On a base that already holds conflicts, the ω of every block in conflict is non-increasing along admitted commits. Seeded sample: 100 sequences of 30 random deltas from 3 agents on a 12-node fixture; the final Accepted audit at every breakpoint is checked. *Compose witness:* GAMMA-JUDGE, GAMMA-CAS, GAMMA-QUAR, OBS-THR, GAMMA-NORATCHET, GAMMA-CELLS. [ADV-25, ADV-08, MATH-21, MATH-02, TIME-05]
- **GAMMA-BASIS** (R `law_gamma_basis_verdict_is_replay_stable`) — A verdict is bound to its basis. gate(L, Δ) reads L only as the prefix ≤ basis = head(L) and records (basis stamp, prefix digest, delta digest, schema digest, τ, engine version). Re-running gate on the same prefix and delta gives the same certificate body whatever was appended afterwards (gate(L|≤basis, Δ) on a longer log). A delta already in the log is never judged against a base that contains it: its facts are skipped as duplicates by content id, the certificate says so (zero new facts), and the fixture's rejected write fed back as post-commit CDC is QUARANTINE, not ADMIT. *Compose witness:* T4, GAMMA-PURE, GAMMA-CERT, FACT-ID. [TIME-04, TIME-26, ADV-20, ADV-07]
- **G-NOFWW** (R `law_g_nofww_reading_is_symmetric_in_arrival`) — No first-writer-wins in what is read. For two disagreeing claims by different agents — on the same key (direct), or on two keys joined by an agree row (indirect) — committed through the gate in either order: recall of both keys returns the same tag (contested, resp. flagged), the same claims and the same witness pair in both orders, after erasing each claim's stamp and quarantined flag. The gate's verdict labels and the Accepted view do depend on order (the second delta is the one quarantined); what a reader is told is true does not: neither value is served as clean. *Compose witness:* RES-SYM, AS-VIEW, RC-SYM, CR1, GAMMA-QUAR. [ADV-01, FRONT-10, ADV-25]
- **G-NOFAB** (R `law_g_nofab_no_unasserted_value_is_served`) — No fabricated memory. recall.value is either null or, verbatim, the value of a visible claim on that key. A filled value is returned only in recall.recommendation with tag filled-recommendation, only from a block of the Accepted view that is not in conflict and not over budget, and then lies within the band of that block's recorded values (FILL-BAND). Fixture: three versions 200k / 400k / 900k of one fact by three agents never yield 500k anywhere as a value; the key is contested and the recommendation names one of the three claims. *Compose witness:* RC2, FILL-BAND, FILL-REC, IF-ASOF-ENG, OBS-THR. [FRONT-06, TIME-18, FRONT-23]
- **G-TRUST** (R `law_g_trust_never_mutes_a_disagreement`) — Trust names, it never mutes. For every trust map (including rank 0 and maps that rank the attacker highest): certificates, audit bodies, contested sets, conflict sets, witness pairs and recall tags are identical; only the order of recall.claims and the fallback recommendation (used when the structure is silent) may differ. Trust is not an input of as_of, engine, audit or gate and is absent from the cache key. *Compose witness:* PR2, ENG-KEY, IF-PROV-RECALL, GAMMA-PURE. [ADV-19, TIME-14]
- **G-NOERASE** (R `law_g_noerase_no_agent_erases_anothers_evidence`) — No agent can remove another agent's evidence, and no removal is silent. (a) No API removes or edits a fact (T0). (b) A retract or supersede aimed at another agent's fact is inert on its target in both views and quarantines its delta (VIS-AUTH). (c) A cross-agent structural claim (labels: [], a rule-less relationship type, different endpoints) cannot remove a node, a label or a row that another agent asserted: the incumbent structure stays and the contest is reported (MAT-STRUCT). (d) An agent's withdrawal of its OWN claim or structure is ADMIT-SUPERSEDING with the displaced fact ids listed, never bare ADMIT, and is QUARANTINE when it makes a block in conflict vanish (GAMMA-ERASE). The v1 probes — delta-bad with pol-1 re-sent as labels [], re-sending org-5/app-5 without revenue, an op 'd' line — are each QUARANTINE or have no effect on the other agent's rows. *Compose witness:* T0, VIS-AUTH, MAT-STRUCT, GAMMA-ERASE, FACT-WF. [ADV-02, ADV-03, MATH-03, TIME-02, TIME-06]

### 5.2 Global laws held in target subtrees (promoted to the root when executed)

- **COMP** · scope 1.8 operad-with-content (B) — TARGET (becomes a root law when executed). Black-boxing is functorial, and the three compositions commute. A skill, a memory region and a time span are each an open object with a boundary; what is reported about it — the relation on its outer ports, the boundary quadratic form, the fact set that holds throughout — composes exactly: bb(X ∘ Y) = bb(X) ∘ bb(Y) for substitution at a hole (K2P), gluing along shared coordinates (REG-BB) and concatenation of rectangles (SPAN-CAT); and composing in space then in time equals composing in time then in space (COMP-X). Today's executed instances are the degenerate ones: disjoint union of blocks (LOC) and constancy on grid cells (AS-GRID). Acceptance: the three exhaustive runs named in the witnesses, then a Bend proof of the shared statement. *Compose witness:* K2P, REG-BB, SPAN-CAT, COMP-X, STEP-REL. [MATH-25, MATH-07, MATH-17, MATH-08, FRONT-22]
- **EV-CLAIM** · scope 1.9 surface (TARGET) — TARGET. The only frontier claim this system may make is 'best published conflict resolution with located witnesses, at non-inferior update and temporal accuracy', and only when EV1, EV2, EV3 and EV-OWN hold with their protocol records (EV-G8). Nothing about overall memory quality is claimed from them. *Compose witness:* EV1, EV2, EV3, EV-OWN, EV-G8. [FRONT-20, FRONT-05, FRONT-14, FRONT-21]
- **G-ERASE** · scope 1.10 operations (TARGET) — TARGET. After erase(subject) no stored byte decodes to the subject's values at any (V, T), in the log or in any derived record, and every past certificate still verifies. Acceptance: erase on the fixture, then a byte scan of the store and re-verification of every earlier certificate. *Compose witness:* ERASE-KEY, ERASE-TOMB, WB-OFFUSER. [ADV-18, TIME-15, FRONT-13]
- **P5** · scope 1.10 operations (TARGET) — TARGET. Shard invariance: the audit body does not depend on shard count or placement. Follows from LOC and the key-order fold once a shard is a set of blocks. Acceptance: 1, 2 and 8 simulated shards give byte-identical bodies. *Compose witness:* SHARD-FOLD, LOC, DET-FOLD. [SCALE-17, SCALE-20]
- **G-SYBIL** · scope 1.10 operations (TARGET) — TARGET. Should trust ever weight a fill, fills and verdicts are invariant under k mutually consistent records from one principal (weights are normalised per principal and strictly positive), and flags stay on unweighted residuals. Acceptance: 400 consistent low-trust nodes do not move a fill pinned by one full-trust record. *Compose witness:* AUTH-PRINCIPAL, TRUST-FACT. [ADV-19]

### 5.3 Interface laws (one or more on every edge)


`1.1.2 clock → 1.1.1 fact`
- **IF-CLOCK-FACT** (P) — A committed fact carries exactly one stamp, assigned by the log at append from (head, wall, the fact's own agent); a writer-supplied stamp is ignored. The order used everywhere is (stamp, id). [TIME-16]

`1.1.1 fact → 1.1.3 append`
- **IF-FACT-APPEND** (R `law_if_fact_append_is_atomic`) — Append is all-or-nothing per batch: if any fact is malformed, or a target is neither in the log nor earlier in the batch, or a target is about another key, nothing is appended and every error is returned by name. A batch may hold several facts for one key; they are stamped in batch order. [TIME-12, TIME-06]

`1.2.1 visible → 1.2.2 resolve`
- **IF-VIS-RES** (P) — resolve sees only visible facts of the chosen view; targets of inert operations are untouched. [TIME-23]

`1.2.2 resolve → 1.2.3 materialize`
- **IF-RES-MAT** (P) — materialize receives at most one claim per (key, agent) (T2), so a key that is not contested is single-valued and the snapshot is a property graph. [TIME-21]

`1.2.4 rect → 1.2.5 schema-as-of`  (target)
- **IF-RECT-SCHEMA** (TARGET) — TARGET. Schema facts add breakpoints to the tx axis only; the schema is constant on every cell, so AS1–AS3 hold cell by cell. [MATH-13]

`1.3.1 partition → 1.3.2 solve`
- **LOC** (R `law_loc_block_result_ignores_other_blocks`) — Locality. A block's result is a function of the block's canonical bytes alone: solving it alone, or inside any snapshot with any other blocks added, removed or reordered, gives a byte-identical BlockResult. Fixture: 200 × 10 with 30 % missing, each block solved alone and in the whole; plus one block placed beside a block with 5,000 missing values. [SCALE-04, MATH-15, SCALE-13, MATH-17]

`1.3.2 solve → 1.3.3 store`
- **IF-SOLVE-STORE** (P) — Only whole BlockResults enter the store, under their key; the store never holds a partial or per-snapshot quantity. [SCALE-12]

`1.4.1 obstruct → 1.4.2 flags`
- **IF-OBS-FLAG** (P) — The verdict is fixed before flags are computed; flags read block results and never write to them. [MATH-22]

`1.4.1 obstruct → 1.4.3 fills`
- **IF-OBS-FILL** (P) — Fills of a block that is over budget are not published; fills of a block in conflict are published in the audit as evidence and never served by recall. [FRONT-06, SCALE-23]

`1.4.1 obstruct → 1.4.4 lifetime`
- **IF-OBS-LIFE** (P) — lifetime reads only the status of blocks and the contested list of each cell's audit. [TIME-25]

`1.5.1 judge → 1.5.2 certify`
- **IF-JUDGE-CERT** (P) — Every QUARANTINE has at least one reason, every reason belongs to a run, and the certificate's verdict is QUARANTINE iff some run has a reason. [FRONT-23]

`1.5.2 certify → 1.5.3 commit`
- **IF-CERT-COMMIT** (P) — commit trusts nothing but the certificate's digests, basis, region and verdict; a certificate read from a file is re-derived (the CLI gates and commits in one step). [ADV-07, ADV-22]

`1.1 log → 1.2 as_of`
- **IF-LOG-ASOF** (P) — as_of reads the log only through facts() in (stamp, id) order and the prefix ≤ T; it never reads arrival order, batch boundaries or the wall clock. [TIME-19, TIME-22]

`1.2 as_of → 1.3 engine`
- **IF-ASOF-ENG** (R `law_if_asof_eng_contested_value_never_enters_a_boundary`) — The engine sees a snapshot only as sheaf_graph::compile(snapshot.graph, schema). A contested property and a quarantined claim (in the Accepted view) are missing coordinates there: neither is ever a fixed boundary value of a fill, and neither is averaged with anything. [FRONT-06, ADV-01, TIME-23]

`1.3 engine → 1.4 audit`
- **IF-ENG-AUDIT** (P) — The audit reads block results only (by key, in key order) plus the snapshot's contested, challengers and warnings; it recomputes no number the engine produced. [SCALE-02, MATH-15]

`1.4 audit → 1.5 gate`
- **IF-AUDIT-GATE** (P) — The gate reads two audits per judged cell (Accepted before, Accepted after) and, from them, only the blocks that hold a subject of Δ and their predecessors; no global sum enters a verdict. [SCALE-01, ADV-10, ADV-05]

`1.5 gate → 1.1 log`
- **IF-GATE-LOG** (P) — commit appends exactly the facts of Δ (minus content-id duplicates), all with one quarantined flag taken from the certificate's verdict, stamped after the head; it writes nothing else to the log. [TIME-19, ADV-22]

`1.4 audit → 1.6 recall`
- **IF-AUDIT-RECALL** (R `law_if_audit_recall_tag_is_a_projection_of_the_audit`) — For every key of the fixture and every probe (V, T), recall's tag, witness and recommendation are the projection of the two audits at (V, T) (Claims and Accepted): recall decides nothing the audits do not contain. [FRONT-03, FRONT-18]

`1.2 as_of → 1.6 recall`
- **IF-ASOF-RECALL** (P) — recall's claims are exactly resolve's surviving claims for the key in the Claims view. [FRONT-03]

`1.1 log → 1.7 provenance`
- **IF-LOG-PROV** (P) — Provenance is read from the fact itself (agent, source, stamp); nothing downstream can add, drop or rewrite it. [ADV-19, FRONT-11]

`1.7 provenance → 1.6 recall`
- **IF-PROV-RECALL** (P) — Trust reaches recall as an argument and nothing else; recall's tag is computed before trust is consulted. [ADV-19]

`1.8.1 step → 1.8.2 region`  (target)
- **IF-STEP-REGION** (TARGET) — TARGET. A run of a skill is a region whose boundary is the skill's outer ports: ext(skill) equals the kernel of bb(region) on those ports. [MATH-25]

`1.8.2 region → 1.8.3 span`  (target)
- **COMP-X** (B) — TARGET. Space and time decompositions commute: gluing regions inside a rectangle then concatenating rectangles equals concatenating then gluing. Acceptance: exhaustive on D_LOG × two regions. [MATH-25]

`1.9.1 extract → 1.9.2 mcp`  (target)
- **IF-EXT-MCP** (TARGET) — TARGET. remember(episode) = extract ; gate ; commit, returning the certificate; remember(facts) skips extract. [FRONT-15]

`1.9.2 mcp → 1.9.3 bench`  (target)
- **IF-MCP-BENCH** (TARGET) — TARGET. Benchmarks drive the same MCP tools an agent uses; no benchmark-only code path. [FRONT-21]

`1.10.3 stream → 1.10.2 shard`  (target)
- **IF-STREAM-SHARD** (TARGET) — TARGET. The partition state names blocks by key; shard assignment is a function of the key. [SCALE-17]

`1.10.1 erase → 1.10.4 writeback`  (target)
- **IF-ERASE-WB** (TARGET) — TARGET. Erasure scrubs every written-back record that copied the erased payload, in the same transaction that writes the tombstone. [ADV-18]

`1.8 operad-with-content → 1.9 surface`  (target)
- **IF-OPERAD-SURF** (TARGET) — TARGET. Skills exposed on the surface compose only by the laws of 1.8; a persisted skill is versioned behind a 'current' pointer so a removed step is gone. [ADV-23]

`1.9 surface → 1.10 operations`  (target)
- **IF-SURF-OPS** (TARGET) — TARGET. forget(mode = retract) is the retract op through the gate; forget(mode = erase) is 1.10.1; both leave a ledger record. [FRONT-13, ADV-18]

### 5.4 Local laws, node by node


**1 chrono** — `Log × Schema × (V, T) × Δ → Recall × Audit × Certificate`
- **ROOT-FENCE** (R `law_root_fence_no_network_and_core_is_oracle_only`) — Fence. No source file of sheaf-chrono names a network API (std::net, tokio, reqwest, hyper, ureq, TcpStream, UdpSocket), and no file under src/ other than tests calls sheaf_cli (the core is linked only as the test oracle and is never modified). [FRONT-23]

**1.1 log** — `Fact* → Log`
- **LOG-CANON** (P) — Canonical log. Log::facts() is ordered by (stamp, id); stamps are unique and strictly increasing in that order; digest(T) is sha256 over the (stamp, id, quarantined) triples of the prefix ≤ T, so it is a function of the prefix as a set. [TIME-19]

**1.1.1 fact** — `Fields → Fact | Refusal`
- **FACT-WF** (R `law_fact_wf_refuses_malformed_by_name`) — Well-formed facts, refused by name otherwise. subject, attr, agent and source are non-empty; vf < vt (vt = i64::MAX is +∞); assert has no target, supersede and retract name one; a retract carries value null; an attr that starts with '@' is '@labels' (value: list of strings) or '@rel' (value: {type, start, end} strings); unknown JSON fields are errors. A fact names exactly one key (subject, attr): a write changes what it names and nothing else — there is no whole-node replacement and no delete line (a v1 line with op 'd' or a node re-sent with fewer properties has no fact-level meaning and is refused at parse). [TIME-02, TIME-06, ADV-02, ADV-17]
- **FACT-ID** (R `law_fact_id_is_content_address`) — Fact identity is a content address computed by the log, never supplied by the writer: id = first 20 hex digits of sha256(canonical JSON [subject, attr, value, vf, vt, agent, source, op, target]). The stamp is not part of the id, so a retry or a replay of the same claim is the same fact (append skips it). Any change to one of the nine fields changes the id. [ADV-17, TIME-19, TIME-22]

**1.1.2 clock** — `Head × Wall × Agent → Stamp`
- **CLK-TOTAL** (X `law_clk_total_order`) — Stamps (wall: i64, counter: u32, agent) are totally ordered lexicographically: for all a, b, c in the domain exactly one of a < b, a = b, a > b holds, and < is transitive. Domain: wall ∈ {0,1,2}, counter ∈ {0,1}, agent ∈ {a,b} (12 stamps, all triples). [TIME-16]
- **CLK-TICK** (R `law_clk_tick_strictly_increases`) — Hybrid logical clock. next_stamp(head, wall, agent) > head for every wall, including a wall clock that runs backwards or stalls (the counter absorbs skew); hence stamps are unique and strictly increase in append order, and 'later' never depends on two agents' wall clocks agreeing. [TIME-16, TIME-03]

**1.1.3 append** — `Log × Fact* × Wall × Flag → Log | Refusal`
- **T0** (R `law_t0_append_only`) — Append-only. After any sequence of append calls (accepted or refused), every fact that was in the log is still there with every field unchanged, at the same position; the API has no remove, no edit and no re-stamp. The only mutable thing is the growing end. [TIME-19, MATH-03, FRONT-02, ADV-20, ADV-02, FRONT-13]
- **LOG-SET** (X `law_log_set_union_is_commutative_and_idempotent`) — The log is a set of stamped facts. Log::from_facts is invariant under permutation and duplication of its input, and appending a batch whose facts are already present changes nothing (same digest). Two facts with one stamp and different ids are refused. Domain D_LOG. [TIME-22, ADV-25, TIME-12]

**1.2 as_of** — `Log × V × T × View → Snapshot (Graph × Contested × Provenance × Challengers × Warnings)`
- **AS-PURE** (P) — as_of is a pure function of (log, V, T, view): it reads no clock and no global state; time is an argument. [TIME-20]
- **AS-VIEW** (R `law_as_view_claims_view_ignores_quarantine_flags`) — Two views of one log. Claims view: every visible fact. Accepted view: visible facts whose quarantined flag is false. The Claims view is unchanged by flipping any quarantined flag (it is a function of the fact set alone); the Accepted view of a log with no quarantined fact equals its Claims view; quarantined claims valid at V on keys of the Accepted view are listed as challengers. [ADV-01, FRONT-10]

**1.2.1 visible** — `Log × T × View → Fact*`
- **VIS-PREFIX** (P) — visible(L, T) = {f ∈ L : stamp(f) ≤ T}; T = None means the head. Nothing with a later stamp is read. [TIME-20, TIME-23]
- **VIS-AUTH** (R `law_vis_auth_cross_agent_ops_are_inert`) — Authority. A retract or supersede acts on its target only if both are by the same agent. A cross-agent retract has no effect in either view; a cross-agent supersede hides nothing and counts only as its own agent's claim (so it contests the key). Both are listed in snapshot.warnings. [ADV-02, TIME-06, MATH-03]

**1.2.2 resolve** — `Fact* × V → (Key × Agent ⇀ Claim)`
- **T2** (X `law_t2_one_claim_per_key_agent`) — Per (key, agent), at most one claim survives at any (V, T), so each agent's surviving claims have pairwise disjoint effective valid intervals. Rule: among visible facts of that key and agent that are not retracted, not truncated at V by a same-agent supersede (a supersede g of f hides f at every V ≥ g.vf) and valid at V, the one with the greatest (stamp, id) speaks. A later same-agent assert therefore wins on the overlap only, and a late-arriving fact about an earlier interval splits, never erases, the neighbouring intervals. Domain D_LOG, both views, all probes. [TIME-21, TIME-03, TIME-01, FRONT-01, MATH-10]
- **T5** (R `law_t5_ops_are_distinct`) — assert, supersede and retract have three different as-of tables. Agent a, key k, f = assert v0 on [0, ∞) at stamp t1; then at t2 one of: (A) assert v1 on [10, 20): V=5 ↦ v0, V=15 ↦ v1, V=25 ↦ v0. (S) supersede(f) v1 on [10, 20): 5 ↦ v0, 15 ↦ v1, 25 ↦ nothing (the world changed at 10; f is closed from 10 on). (R) retract(f): nothing at 5, 15, 25. In all three, every answer at T < t2 is v0 at every V ≥ 0. A correction ('we were wrong') is supersede with g.vf ≤ f.vf: it replaces f on all of f's interval from t2 on, and as-of before t2 still returns f. [TIME-24, MATH-03, MATH-10, TIME-06, ADV-20]
- **RES-CONTEST** (R `law_res_contest_omits_value_keeps_claims`) — Across agents: if every agent's surviving claim on a key has the same JSON value, the key has that value and its provenance lists a supporting fact; if two agents' values differ, the key is CONTESTED: a property is left out of the graph (it becomes a missing coordinate, so the fill can say which claim the structure favours), every claim is kept in snapshot.contested with fact id, agent, source and stamp, sorted by (agent, fact id). Equality is exact JSON equality (HOLE-TOL). [ADV-01, FRONT-06, FRONT-10, TIME-14]
- **RES-SYM** (X `law_res_sym_contest_ignores_tx_order`) — A contest is symmetric. In the Claims view, whether a key is contested, and its claim list, do not depend on which agent's claim has the earlier stamp: for every pair of asserts by two different agents in D_LOG, committed in either order (and followed by any third fact of D_LOG), the contested keys and the claims are the same after erasing stamps. [ADV-01, ADV-25]

**1.2.3 materialize** — `Claims → Graph × Contested × Warnings`
- **MAT-TOTAL** (R `law_mat_total_nothing_dropped_silently`) — Materialisation is total and loud. Every surviving claim ends in exactly one place: the graph (node labels, relationship, property), snapshot.contested, or snapshot.warnings (a property on a subject with no visible '@labels' or '@rel'; a relationship with an endpoint that is not a node at this point). The graph is a canonical v1 Graph (nodes and relationships sorted by id, endpoints closed), so sheaf_graph::compile applies unchanged. [TIME-02, FRONT-23]
- **MAT-STRUCT** (R `law_mat_struct_contest_never_erases_structure`) — A contest never erases structure. If agents disagree on '@labels' or '@rel' of a subject, the incumbent (earliest stamp) claim stays in the graph and the contest is reported; the node, its labels, the relationship and every agree row they carry are still compiled. Fixture: pol-1 re-sent by another agent with labels [] and the checking relationship re-typed to a rule-less type leave rows(before) = rows(after). [ADV-03, ADV-02]
- **AS-GRID** (X `law_as_grid_piecewise_constant`) — The bitemporal plane is a finite grid. as_of(L, V, T) changes in V only at the vf / finite vt of L's facts and in T only at L's stamps: for two points in the same cell (between consecutive breakpoints on both axes) the snapshots are equal. Domain D_LOG; probes: both ends and the middle of every cell. [TIME-20, MATH-08, TIME-25]

**1.2.4 rect** — `Rect(V × T)ᵒᵖ → Graph` — TARGET
- **AS-RECT** (B) — TARGET. G(R) = the claims that hold at every point of the rectangle R = [v0,v1) × [t0,t1). AS1 functor: R' ⊆ R ⇒ G(R) ⊆ G(R') and inclusions compose (G : Rect(V×T)ᵒᵖ → Graph^incl, the sheaf on G(R) is the pullback). AS2 point determinacy: G(R) = ⋂ of the finitely many cell snapshots meeting R, hence G(R1 ∪ R2) = G(R1) ∩ G(R2). AS3 obstruction is antitone: R' ⊆ R ⇒ O and ω on G(R') ≥ on G(R) blockwise. Acceptance: exhaustive on D_LOG for all rectangles with corners on the grid, then a Bend proof on finite logs. [MATH-08, TIME-27]

**1.2.5 schema-as-of** — `Log × T → Schema` — TARGET
- **SCH-ASOF** (TARGET) — TARGET. The schema (coordinates, encoders, agree rules, τ) is itself a fact in the log on the reserved subject '@schema'; schema_as_of(L, T) is the latest visible one, and audit(L, V, T) uses schema_as_of(L, T), so auditing an old slice never uses today's schema. Acceptance: change τ at stamp t2; audits at T < t2 keep their bodies byte for byte. Executed today: the schema text digest and τ are pinned in every cache key and certificate (ENG-KEY, GAMMA-CERT), so a schema change can never silently reuse an old result or an old verdict. [MATH-13, TIME-17, FRONT-24, ADV-12]

**1.3 engine** — `CoordSheaf × Salt × Cache → BlockResult* × Work`
- **ENG-PURE** (P) — The engine is a pure function of (blocks, salt): no clock, no random number, no dependence on the cache's content (the cache changes work, never results). [SCALE-20]

**1.3.1 partition** — `CoordSheaf × Salt → Block* (keyed)`
- **PART-COMP** (P) — A block is one connected component of the coordinate graph (coordinates joined by agree rows), in canonical local order: coordinates sorted by id, rows sorted by label. Coordinates in no row belong to no block and carry no consistency claim. [MATH-15, MATH-16]
- **ENG-KEY** (R `law_eng_key_binds_engine_schema_policy_content`) — Content address. key = sha256(ENGINE_VERSION ‖ schema-text sha256 ‖ τ bits ‖ canonical block bytes), where the block bytes are, in canonical order, each coordinate id with its recorded value's f64 bits (or 'missing') and each row's label, local endpoints and gain bits. Changing the engine version, one schema byte, τ, a value bit, a gain, an id or a row changes the key; reordering input lines, or anything outside the block, does not. Trust, agents, stamps and other blocks are not in the key. [SCALE-12, MATH-13, ADV-12, ADV-24]

**1.3.2 solve** — `Block → BlockResult (H⁰, H¹, φ, fill, discord, energy, O, ω, witness)`
- **S1** (X `law_s1_fast_path_equals_core`) — Scalar fast path == core. For scalar stalks with non-zero gains the engine never calls the core's spectral stage: H⁰ = 1 if the block's holonomy is trivial else 0; H¹ = rows − coordinates + H⁰; fill by a sequential preconditioned CG on the block's missing coordinates only; one pass for per-row discord. Against the oracle (sheaf_cli::v1 through sheaf_graph, same CoordSheaf): Σ H⁰ and Σ H¹ are equal exactly, every filled value and every recorded value agree to 1e-9, per-row discord to 1e-9. Domain D_SHEAF (34,698 cases by construction; the test asserts the count it ran). [SCALE-02, SCALE-11, SCALE-19]
- **SOL-HOL** (R `law_sol_hol_log_space_holonomy`) — Holonomy is computed in log-magnitude and sign from the gains as given: trivial iff around every cycle the summed log|gain| ratio is 0 within 1e-9 (relative) and the sign parity is even. No overflow or underflow on chains of 20,000 rows with gains 2 or 0.5. The free section φ (φ_root = 1 propagated along rows) is kept as (log|φ|, sign) per coordinate. [MATH-05, SCALE-18]
- **SOL-FILL** (R `law_sol_fill_boundary_fixed_and_grounding`) — Fill. Recorded values are returned bit for bit; missing values minimise Σ rows (g_v x_v − g_u x_u)² with the recorded values fixed; a block with nothing missing does no solve (0 iterations); a block with nothing recorded is ungrounded: its values are 0, grounded = false, and unique iff the holonomy is non-trivial. A block with a recorded value has a unique fill. [SCALE-04, SCALE-08]
- **SOL-SEQ** (P) — Every number that reaches a report is computed sequentially inside one block, in one fixed order of operations; parallelism exists only across blocks. The solver route and its iteration cap depend on the block's own size only. [SCALE-04, SCALE-07]
- **OBS-DEF** (X `law_obs_def_distance_to_sections`) — Obstruction. For a block with recorded coordinates B and recorded vector x_B: O = dist²(x_B, res_B H⁰) = min over global sections s of ‖x_B − s|_B‖². Scalar stalks: trivial holonomy ⇒ O = ‖x_B‖² − ⟨x_B, φ_B⟩² / ‖φ_B‖² (projection onto span φ_B, with φ_B rescaled so max |φ_B| = 1); non-trivial holonomy ⇒ H⁰ = 0 and O = ‖x_B‖²; B = ∅ ⇒ O = 0. O = 0 iff the recorded values extend to a global section. The test's oracle minimises over c on the exact rational candidates of D_SHEAF. [MATH-01, MATH-20]
- **OBS-PAIR** (X `law_obs_pair_omega_is_chebyshev_distance`) — Intensive obstruction. ω = dist_∞(x_B, res_B H⁰) = min_c max_{b∈B} |x_b − c·φ_b|, and it equals the largest pairwise transported half-disagreement: ω = max_{a,b∈B} |x_a − ρ_ab·x_b| / (1 + |ρ_ab|), ρ_ab = φ_a / φ_b (computed in log space with |ρ_ab| ≤ 1 by choice of orientation). Non-trivial holonomy: ω = max_b |x_b|. |B| ≤ 1 with trivial holonomy: ω = 0. The pair attaining the maximum (ties: smallest coordinate ids) is the block's witness pair. Sandwich: ω² ≤ O ≤ |B|·ω², so ω = 0 ⇔ O = 0. With unit-magnitude gains ω = (max − min)/2 of the sign-transported values and is found in one pass. [MATH-20, MATH-01, FRONT-14]
- **OBS-LEN** (R `law_obs_len_length_free`) — Length-free. Two recorded values 0 and 1 joined through n missing values (unit gains) have O = 0.5 and ω = 0.5 for every n ∈ {0, 1, 30, 1,000, 100,000}, while the minimum fill energy 1/(n+1) falls below any fixed threshold. A contradiction cannot be diluted by distance. [MATH-01, ADV-05]
- **OBS-MONO** (X `law_obs_mono_insertions_never_lower`) — Obstruction is monotone in evidence. Under an insert-only step inside one snapshot (record a missing value, add a row, add a coordinate with a row — possibly merging blocks), O(after block) ≥ Σ O(predecessor blocks) and ω(after) ≥ max ω(predecessors), up to 1e-12 relative. So a conflict is born only at an assertion and ends only at a retraction or supersession; per-relationship flags have no such property and are never used as witnesses of change. Domain D_SHEAF: every single insertion from every case. [MATH-11, MATH-22]
- **C-EXT** (C `extension_minimises_energy`) — Inherited (sheaf-solve tests/harmonic.rs): the harmonic extension minimises energy with the boundary fixed — the definition SOL-FILL is tested against.
- **C-H0** (C `h0_policy_is_per_component_in_cohomology0`) — Inherited (sheaf-cohom tests/known.rs): H⁰ is decided per connected component — the reason a block is a sound unit.
- **C-HOL** (C `holonomy_kills_h0_and_k4_keeps_loop_space`) — Inherited (sheaf-cohom tests/known.rs): non-trivial holonomy kills H⁰ — the rule SOL-HOL applies in closed form.
- **C-RANK** (C `rank_nullity_and_euler`) — Inherited (sheaf-cohom tests/props.rs): rank–nullity and the Euler characteristic — H¹ = rows − coordinates + H⁰ per block.
- **C-CG** (C `sparse_cg_matches_dense_and_scales`) — Inherited (sheaf-cohom tests/known.rs): the core's sparse CG path agrees with its dense path — the oracle S1 compares against is route-independent on the test domain.
- **C-PROJ** (C `nearest_section_is_the_h0_projection`) — Inherited (sheaf-cohom tests/relative.rs): the nearest section is the H⁰ projection — the definition of O in OBS-DEF.

**1.3.3 store** — `Key ⇀ BlockResult ; fold : BlockResult* → Totals × Work`
- **C-KEY** (R `law_c_key_equal_keys_equal_results`) — Equal keys ⇒ byte-equal results. A cache hit returns exactly what a fresh solve of that block returns; two blocks with equal canonical bytes in different snapshots, valid cells or logs share one result. [SCALE-12, SCALE-22]
- **DET-FOLD** (P) — Blocks and results are in ascending key order; totals (H⁰, H¹ exact integer sums; energy and O sequential float sums in key order) are folded in that order and in no other. [MATH-15, SCALE-20]
- **W1** (R `law_w1_work_counters`) — Work is counted and reported: blocks, solved, cache_hits, cg_iterations, coords, rows, over_budget, with solved + cache_hits = blocks. Scaling laws (P2, GAMMA-WORK, P3) are asserted on these counters, never on wall-clock time. Counters live in `work`, outside every byte-equality law. [SCALE-21, SCALE-02]
- **P3** (R `law_p3_counted_budget_over_budget_verdict`) — Counted cost bound, executed in its weak form. A block's solve does at most cap = 20·coords + 200 CG iterations, i.e. at most cap·rows row visits, a function of the block alone. A block that has not converged at the cap has status over-budget: its fill is not published, the audit verdict is not coherent, recall serves no recommendation from it, and the gate never ADMITs a delta that touches it. It is a verdict, never a warning and never a silent long run. Tested with solve_capped(block, cap = 1). [ADV-13, SCALE-09, SCALE-23, ADV-21]

**1.3.4 interior-block** — `Block → (InteriorBlock × Rim)* ; Schur` — TARGET
- **B1** (TARGET) — TARGET. Interior blocks. Cutting a component at its recorded coordinates gives interior blocks (missing coordinates connected through missing coordinates) plus a recorded rim; fill(interior block) depends only on its rows and rim values; rows between two recorded values are a pure map. Acceptance: block-wise fill equals the component fill to 1e-12 on D_SHEAF and on the 1 × 50,000 sparse family; work.solved counts interior blocks. [SCALE-13]
- **DD1** (B) — TARGET. Schur gluing. bb(region) = (S_∂, r_∂), S_∂ = L_∂∂ − L_∂I L_II⁺ L_I∂; bb(A ∪_Γ B) = Schur_Γ(bb(A) ⊕ bb(B)), associative and independent of the separator tree. Acceptance: exhaustive on paths and grids ≤ 12 nodes with gains {1, 2, −1}; Haskell QuickCheck beyond; Bend proof of the quotient property. [MATH-17]
- **DD2** (TARGET) — TARGET. The gluing of DD1 is exact iff each piece has H⁰(Ω, ∂Ω; F) = 0 (every piece is pinned by its boundary); otherwise the piece's free section is carried as an extra boundary coordinate. Acceptance: a two-region chain with an unpinned piece. [MATH-17]
- **SEP** (TARGET) — TARGET. A block too large for one core is split by a separator that is a deterministic function of the block; the separator solve equals the unsplit solve within the certified residual; byte identity is promised per fixed decomposition. Acceptance: ring of 50,000 with 99 % missing, split into 8. [SCALE-14, MATH-16]
- **CERT1** (TARGET) — TARGET. Two-sided bounds. Every thresholded number that comes from an iterative solve is an interval [lo, hi]; a verdict is conflict / clear / undecided. Not needed for today's verdicts: ω and O are closed-form in the recorded values and φ and use no iterative solve (only fills and energy do). Acceptance: a block whose CG stops early yields 'undecided' for any energy-based claim. [MATH-18]
- **P3-ASYM** (TARGET) — TARGET. Cost bound in strong form: work(block) ≤ c·(rows + coords)·log(coords) counted operations with interior blocks and separators; memory ≤ 64·coords + 32·rows + string arena; concurrent memory admitted before dispatch. Acceptance: counters on the SCALE families, including the long ring. [SCALE-09, SCALE-10, ADV-13, SCALE-18]

**1.4 audit** — `Snapshot × Schema → Audit (body × work)`
- **AUD-BODY** (P) — An audit is body + work. The body carries (format, V, T, schema sha256, τ, verdict, totals, conflicts with witness pairs, flags, fills, ill-typed values, contested keys, recommendations, challenged keys, warnings, per-block O and ω, subject → block keys); verdict = coherent ⇔ no block in conflict ∧ no block over budget ∧ no ill-typed value ∧ no contested or challenged key. Total energy and total O are reported and never thresholded. [MATH-20, MATH-19, ADV-21]

**1.4.1 obstruct** — `BlockResult × τ → Status × WitnessPair`
- **OBS-THR** (R `law_obs_thr_conflict_iff_omega_squared_exceeds_tau`) — The only threshold on a block is intensive: a block is in conflict ⇔ ω² > τ (σ = √τ is a tolerance radius on the encoded scale: no global section passes within σ of all its recorded values). O and energy are printed beside it. A conflict names its witness pair (the two recorded values that disagree most after transport) and all recorded values of the block. A block with non-trivial holonomy and a recorded value beyond σ is reported with kind 'holonomy' (a schema finding: MATH-24), not as a disagreement between two records. [MATH-01, MATH-20, SCALE-01, ADV-10, MATH-24]
- **THR-INT** (R `law_thr_int_verdict_is_intensive`) — The audit's conflict set is invariant under (i) adding any number of disjoint coherent blocks, (ii) adding a disjoint block in conflict at any scale (4e6), (iii) replacing one relationship that carries k agree pairs by k relationships with one pair each, (iv) lengthening a path of missing values, (v) adding more recorded values that agree with one side of a conflict (no dilution: ω does not fall). Under noise of size η on every recorded value, ω ≤ η whatever the block's size, so 'coherent' is reachable at scale. [MATH-20, SCALE-01, ADV-10, MATH-01, FRONT-16]
- **CR1** (R `law_cr1_planted_contradiction_is_located`) — Located contradiction. On a coherent fixture with one planted disagreement between facts a and b (direct neighbours or joined through missing values), exactly one block is in conflict, its witness pair is {a, b}, and no fact of any other block is named: precision and recall are 1 on the planted set. Repeated for 50 seeded plantings on the loan fixture. [FRONT-14, FRONT-11, FRONT-23]

**1.4.2 flags** — `Rows × discord × τ → Flag*`
- **FLAG-LOC** (R `law_flag_loc_flags_are_evidence_only`) — Flags are located evidence, nothing more. A relationship is flagged ⇔ the largest squared residual among its rows exceeds τ (per row, so k pairs flag no sooner than one; a residual norm against σ, never a sum of squares); a flag is 'inferred' if a row touches a filled value. No verdict, tag or gate rule reads a flag: deleting the flag computation changes no verdict. [MATH-20, MATH-22, MATH-04, ADV-05]

**1.4.3 fills** — `BlockResult × Contested → Fill* × Recommendation*`
- **FILL-BAND** (S `law_fill_band_fills_stay_in_boundary_band`) — Maximum principle. With equal gains on each row, every grounded filled value lies in [min, max] of its block's recorded values; so in a block that is not in conflict every fill lies within 2σ of every recorded value — a fill is never a blend of values that disagree. Seeded sample: 256 graphs with cycles and multi-edges. [FRONT-06, TIME-18]
- **FILL-REC** (R `law_fill_rec_contested_gets_recommendation_not_value`) — For a contested property the audit gives a recommendation, never a resolution: what the structure favours (the fill at that coordinate, when grounded), the nearest claim to it (ties: smallest fact id) and all claims. It is computed on the snapshot in which the contested value is absent, is labelled a recommendation, and changes no graph, verdict or tag. [FRONT-06, ADV-19, MATH-14]

**1.4.4 lifetime** — `Log × Schema × Subject → (ValidCell × TxCell)*`
- **LIFE-SWEEP** (P) — lifetime sweeps the grid of (valid breakpoints × stamps) of the log in the Claims view, one audit per cell corner through the shared cache; cells are listed sorted by (t_from, v_from) with adjacent valid cells of equal status merged; a cell's status is 'contested' or 'conflict'. Work is bounded by the number of distinct block keys across cells (W1). [TIME-25, TIME-09, SCALE-22]

**1.5 gate** — `Log × Δ × Schema → Certificate ; Log × Δ × Certificate → Log | Stale`
- **GAMMA-PURE** (P) — gate is a pure function of (log prefix ≤ basis, Δ, schema text): no clock (the wall time is an argument used only to stamp the trial append), no trust, no global state; commit is the only operation that changes a gated log. [TIME-26, ADV-07]

**1.5.1 judge** — `Audit(before) × Audit(after) × Δ → Verdict × Reasons, per valid cell`
- **GAMMA-JUDGE** (R `law_gamma_judge_verdict_table`) — Verdict rule, per valid cell the delta meets, on the Accepted view before (basis) and after (basis + Δ). For each after-block k holding a subject of Δ, with predecessors = before-blocks sharing a subject with k, ω_b = max ω(predecessors) (0 if none), ω_a = ω(k). Reasons for QUARANTINE: Q1 new conflict (ω_b² ≤ τ < ω_a²); Q2 unresolved conflict (ω_b² > τ and not ω_a < ω_b − tol, tol = 1e-12·max(1, ω_b)); Q3 a key of Δ's subjects is contested after and was not before (property or structure); Q4 Δ retracts or supersedes another agent's fact; Q5 an unreadable value on a subject of Δ, or one new to the snapshot; Q6 erasure under conflict (GAMMA-ERASE); Q7 a touched block is over budget. No reason in any cell: ADMIT-SUPERSEDING if Δ displaces a previously surviving fact (supersede, retract, or a same-agent overlapping assert with another value), else ADMIT. Fixture table: a 2026 revenue valid from 2026 beside a 2025 one is ADMIT (an update is not a contradiction); a same-agent correction is ADMIT-SUPERSEDING; a second agent's different value is QUARANTINE (Q3); the shipped delta-bad is QUARANTINE (Q1); empty Δ is ADMIT. [TIME-01, FRONT-01, ADV-01, TIME-26, FRONT-10, TIME-11]
- **GAMMA-CELLS** (R `law_gamma_cells_every_met_valid_cell_is_judged`) — Every valid cell the delta meets is judged. Cells are the elementary intervals of the breakpoints (vf, finite vt) of ALL accepted facts at the basis and of Δ; a cell is met iff it intersects the valid interval of a Δ fact or of a fact Δ retracts or supersedes. Each met cell is judged at its left end. Fixture: a neighbour in the same block changes value at V = 50; a delta valid on [0, ∞) that agrees before 50 and disagrees after is QUARANTINE with the reason at cell 50 — also when it is back-dated (valid interval wholly in the past). [MATH-12, TIME-26, TIME-01]
- **GAMMA-ERASE** (R `law_gamma_erase_removal_is_judged_and_named`) — Structural erasure and evidence removal are operations that must themselves pass the gate. A delta under which a before-block in conflict that holds one of its subjects has no successor block (its rows or coordinates vanish) is QUARANTINE (Q6) and names the block's recorded values. A delta that removes one of its agent's own recorded values or structure otherwise is ADMIT-SUPERSEDING and lists every displaced fact id ('resolved by retraction' when ω falls) — never bare ADMIT. [ADV-03, ADV-02, TIME-02, MATH-03]
- **GAMMA-NORATCHET** (R `law_gamma_noratchet_budget_is_absolute`) — No ε-ratchet. The budget is ω² ≤ τ on the after-state, against the pinned τ of the certificate — never a difference to the moving base. Sixty consecutive same-agent supersedes that walk a value in small steps are admitted exactly as long as a single write of the same value would be; the first step whose one-shot equivalent is QUARANTINE is QUARANTINE; the verdict of the end state does not depend on the path. [MATH-21, ADV-08]
- **GAMMA-NOCOVER** (R `law_gamma_nocover_conflict_is_not_cover`) — An existing conflict is not cover. A write into a block already in conflict is admitted only if it strictly lowers that block's ω; moving a value on a conflicted block to any other value that keeps or raises the disagreement (1,200,000 → −240,000) is QUARANTINE (Q2). [ADV-06, MATH-22]
- **GAMMA-NOCREDIT** (R `law_gamma_nocredit_no_credit_between_blocks`) — No credit between blocks, and no blind spot behind a fill. Each touched block is judged on its own ω; a delta that creates a new disagreement through a chain of missing values (0.9 vs 0.6 joined by filled coordinates) is QUARANTINE even when the same delta removes a disagreement or lowers energy in another block, and even when the block already carries a flag. [ADV-05, SCALE-01, MATH-01]

**1.5.2 certify** — `Judgements → Certificate (basis, digests, runs, region, coverage, work)`
- **GAMMA-CERT** (R `law_gamma_cert_certificate_is_complete_and_canonical`) — A verdict is a certificate: (format, basis stamp, basis prefix digest, delta digest = sha256 of the sorted content ids, schema sha256, τ, engine version, principal, verdict, checked_nothing, reasons, cells, region, work). cells are maximal runs [v_from, v_to) of adjacent met cells with identical content; each run lists, per touched block, (after key, before keys, ω and O before and after, ok, reason) and its reasons; every QUARANTINE reason names what it is about — fact ids, agents and raw values for a contest, the witness pair and recorded values for a conflict. region = Δ's subjects, their targets' subjects and relationship endpoints, every subject of every touched block before and after, and every relationship incident to those nodes with its other endpoint. The certificate minus `work` is a deterministic function of gate's inputs; its size is O(|Δ| + touched blocks + witnesses), never O(graph). [ADV-07, ADV-21, SCALE-15, TIME-09, ADV-12, ADV-24, FRONT-23]
- **GAMMA-COVER** (R `law_gamma_cover_checked_nothing_is_labelled`) — An ADMIT that checked nothing says so. checked_nothing = true iff the verdict is not QUARANTINE and no touched block had an agree row at any met cell (a misspelt label or property, a rule-less relationship type, a subject outside the schema). The printed decision is then 'ADMIT (CHECKED-NOTHING)', never the bare word, and the certificate lists the delta's keys that no row judged. [ADV-04, ADV-03, ADV-09]
- **GAMMA-WORK** (R `law_gamma_work_cost_follows_the_touched_blocks`) — Gate cost in solves follows the write, not the memory. With the cache warm for the base, gate's work.solved ≤ the number of distinct after-block keys the delta touches across its runs, whatever the size of the rest of the graph: a 1-node delta on a base of 5,000 blocks solves at most the blocks it changes. (Snapshot and compile are still O(graph) per judged cell in this build: HOLE-COMPILE.) [SCALE-03, ADV-13, FRONT-09, SCALE-12]

**1.5.3 commit** — `Log × Δ × Certificate → Log | Stale`
- **GAMMA-CAS** (R `law_gamma_cas_stale_basis_is_refused`) — Commit is compare-and-swap on the certified region. commit(log, Δ, cert) appends iff the delta digest matches, the prefix digest at the basis is unchanged, and no fact stamped after the basis has its subject (or, for '@rel', an endpoint) in cert.region; otherwise it returns Stale and appends nothing. Write skew: two agents gated on the same basis whose deltas are each ADMIT and jointly a contradiction — the first commit succeeds, the second is Stale, and its re-gate is QUARANTINE. [ADV-07, TIME-05, MATH-02, TIME-04]
- **GAMMA-QUAR** (R `law_gamma_quar_quarantine_keeps_and_reports`) — QUARANTINE keeps, it does not reject. Committing a QUARANTINE certificate appends every fact of Δ with quarantined = true: the facts are in the log and in the Claims view, are listed as challengers, are returned by recall with their provenance, and are absent from the Accepted view (so they never enter a fill boundary and never raise an accepted block's ω). Nothing is dropped; release is a later supersede or retract by an agent with authority, then a fresh gate. [ADV-01, FRONT-10, ADV-25]
- **GAMMA-PRINCIPAL** (R `law_gamma_principal_one_agent_per_delta`) — A delta speaks for one principal: all its facts carry the same agent, recorded as certificate.principal; a mixed delta is refused by name. Ids and stamps in a submitted delta are ignored and recomputed by the log. (That the caller IS that agent is outside this crate: HOLE-AUTHN.) [ADV-19, ADV-17, TIME-14]

**1.6 recall** — `Log × Schema × Subject × Attr × V × T × Trust → Recall (value, tag, claims, provenance, recommendation)`
- **RC1** (R `law_rc1_recall_respects_valid_and_tx_time`) — Every claim recall returns is visible at T (stamp ≤ T) and valid at V after supersession; a fact that has expired, been superseded at V or been retracted grounds nothing and is not returned. [FRONT-03, TIME-18, TIME-07]
- **RC2** (R `law_rc2_filled_is_never_served_as_recorded`) — recall.value is non-null only for tags clean and flagged and is then the verbatim value of a returned claim; for contested, filled-recommendation and unknown it is null. A fill appears only in recall.recommendation. [FRONT-03, FRONT-06, FRONT-18]
- **RC-TAG** (R `law_rc_tag_five_outcomes_on_the_fixture`) — Coherence tag, one of five. With claims = the key's surviving claims in the Claims view at (V, T): no claim and a grounded fill in an Accepted block that is neither in conflict nor over budget ⇒ filled-recommendation; no claim otherwise ⇒ unknown; two different values ⇒ contested (value null, all claims, the structure's recommendation if grounded); one value ⇒ flagged if its block in the Claims view is in conflict (reason names the witness pair), or the value is unreadable, or every supporting claim is quarantined (reason 'held'); else clean, with checked = false when no agree row constrains the coordinate. Each of the five outcomes is exhibited on the loan fixture. [FRONT-03, FRONT-18, FRONT-10, ADV-04]
- **RC-SYM** (P) — Recorded values and tags come from the Claims view, which ignores quarantined flags (AS-VIEW); only the fill behind a filled-recommendation comes from the Accepted view. Hence what recall says about a recorded key does not depend on which claim the gate happened to see first. [ADV-01]
- **RC3** (P) — recall is a pure function of (log, schema text, subject, attr, V, T, trust); it shares the engine cache and adds no state. [FRONT-03]

**1.7 provenance** — `Fact → Agent × Source × Stamp ; Trust : Agent → Rank`
- **PR1** (R `law_pr1_every_claim_is_attributed`) — Every fact has a non-empty agent and source, and every claim that leaves the system — in a snapshot's contested list and provenance map, an audit's conflicts and recommendations, a certificate's reasons, a recall — carries (fact id, agent, source, stamp, quarantined). 'Which two memories disagree and where did each come from' is answerable from any conflict. [ADV-19, FRONT-11, TIME-14]
- **PR2** (P) — Trust is a map agent → rank supplied to recall only. It orders recall.claims (rank descending, then agent, then fact id) and picks the fallback recommendation when the structure is silent. It is not a weight on any row or value, so low trust cannot mute a disagreement and many low-trust records cannot outvote one record. [ADV-19]

**1.8 operad-with-content** — `Skill × Hole × Skill → Skill ; Region ∪_Γ Region ; Span ∘ Span` — TARGET
- **OP-CARRY** (TARGET) — TARGET. The v1 operad laws O1–O6 (check, closure, interface, unit, associativity, interchange) are carried unchanged from sheaf-graph and re-run on skills whose steps carry relations. Acceptance: the v1 exhaustive domain (498 skills) with a relation on every step. [FRONT-22, ADV-23]

**1.8.1 step** — `Step → LinearRelation(in, out)` — TARGET
- **STEP-REL** (TARGET) — TARGET. A step relates its inputs to its outputs by a linear relation R_s = {(x_in, x_out) : A_s x_in = B_s x_out} (a function is B = I; a hole is zero rows; a validator is rows on inputs only; affine = one extra coordinate pinned to 1; opaque steps contribute no rows and are listed 'not checked'). The skill sheaf gets one constraint cell per step with restriction maps (A_s, B_s). Matrix agree rules (total = a + b, unit conversion with offset) use the same cell. Acceptance: cohomology of a composite depends on what is substituted (typed (1,1) vs (0,0) on the MATH probe I). [MATH-07, MATH-23]
- **K2P** (B) — TARGET. K2′ bridge with content: ext(f ∘_h g) = ext(f[h := ext(g)]), where ext is the relation on outer ports (the image of H⁰); in dimensions, the Mayer–Vietoris sequence of the gluing at h. Replaces the v1 counting identity. Acceptance: exhaustive over the operad domain with scalar step laws; the run can fail on H¹. [MATH-07, FRONT-22]
- **G5P** (TARGET) — TARGET. Drift composes on residual norms: if runs of f and g have per-wire residuals ≤ σ_f, σ_g and agree on h's interface, every wire of the glued run has residual ≤ σ_f + σ_g (with step Lipschitz constants L, the path sum Σ (Π L) σ). 'faithful ⇒ faithful' holds only at τ = 0. Acceptance: exhaustive over the operad domain × a value grid; the v1 counter-example (0.0049 + 0.0049 → 0.0196) is a fixture. [MATH-04]

**1.8.2 region** — `OpenSheaf → BoundaryForm (Schur complement)` — TARGET
- **REG-BB** (B) — TARGET. A memory region is an open sheaf (region, boundary coordinates); bb(region) is its Schur complement and affine term (DD1, DD2 of 1.3.4); gluing regions adds forms and eliminates the shared coordinates, associatively. Scopes (user, session, agent, tenant) are a cover whose overlaps are checked restriction maps. Acceptance: DD1's domain, plus a two-scope fixture. [MATH-17, FRONT-17]

**1.8.3 span** — `Rect × Rect → Rect (concatenation in valid and tx time)` — TARGET
- **SPAN-CAT** (B) — TARGET. Time composes by concatenating rectangles: G(R1 ∪ R2) = G(R1) ∩ G(R2) for adjacent rectangles (AS2), and a persistence edge along valid time, where declared, is an ordinary agree row whose discord is the recorded change. Acceptance: AS-RECT's domain. [MATH-08, TIME-27, MATH-10]

**1.9 surface** — `Episode | Query | ToolCall → Δ | Recall | Report` — TARGET
- **SURF-ONE** (TARGET) — TARGET. One code path: CLI, MCP and benchmark harness call the same library functions; every write on any surface goes through gate + commit; every read is a recall. Acceptance: a test that greps the surface crates for direct Log::append. [FRONT-15, ADV-22]

**1.9.1 extract** — `Episode × Schema → Δ × Spans` — TARGET
- **EXT-X1** (TARGET) — TARGET. extract : Episode × Schema → Δ × Spans sits outside the trusted core; every delta fact names its episode id and character span in `source`. Acceptance: round-trip on 20 scripted episodes. [FRONT-04, FRONT-11]
- **EXT-X2** (TARGET) — TARGET. Extractor output is only ever applied through gate + commit, as a principal of its own. Acceptance: SURF-ONE's grep plus an end-to-end test where a contradicting extraction is QUARANTINE. [FRONT-04]
- **EXT-X3** (TARGET) — TARGET (policy). A field the extractor cannot ground is emitted as missing, never guessed; it then becomes interior for the fill and reads as filled-recommendation. Text and categorical stalks, entity-resolution candidates and embeddings stay behind this boundary. [FRONT-04, FRONT-07, FRONT-08]

**1.9.2 mcp** — `ToolCall → Certificate | Recall | Status` — TARGET
- **MCP-SURF** (TARGET) — TARGET. Rust MCP server with eight tools — remember, gate_write, recall, explain_conflict, supersede, consolidate, forget, status — each a thin wrapper of a library function, returning the same JSON as the CLI. Acceptance: for every tool, output equals the CLI's on the fixture; gate p95 ≤ 10 ms at 10⁶ facts with a warm store (counted work, then timed). [FRONT-15, FRONT-12]

**1.9.3 bench** — `Dataset × Protocol → BenchRecord` — TARGET
- **EV1** (TARGET) — TARGET. Primary: MemoryAgentBench FactConsolidation at the longest published context, gpt-4o-mini answering: single-hop ≥ 75 and multi-hop ≥ 30 (baselines 54.0 / 5.0). Thresholds are the FRONTIER seat's proposal. [FRONT-20, FRONT-14]
- **EV2** (TARGET) — TARGET. Ablation: the same pipeline with supersession and coherence tags switched off loses ≥ 15 points single-hop; otherwise the sheaf layer is not the cause and no claim is made. [FRONT-20]
- **EV3** (TARGET) — TARGET. Secondary and guard: BEAM contradiction resolution ≥ 0.30 and knowledge update ≥ 0.75 at 100K and 1M; LongMemEval_S knowledge-update ≥ 83.3 and temporal-reasoning ≥ 62.4 with gpt-4o; own full-context and file-search baselines on the same model; LoCoMo is not headlined. [FRONT-20, TIME-28]
- **EV-OWN** (TARGET) — TARGET. Own metric at scale: planted-conflict witness precision = recall = 1.0 on 10⁴ plantings in a 10⁶-fact log (CR1 at scale). [FRONT-14]
- **EV-G8** (TARGET) — TARGET (policy). No external claim ships without a benchmark record {dataset sha, split, answer model, judge model, tokens per query, score, ablation score, engine version, schema sha} written by the same deterministic emitter as the audit. [FRONT-05, FRONT-21]

**1.9.4 resolve** — `Contest × Authority → Supersede | Retract` — TARGET
- **RS1** (TARGET) — TARGET. Resolution of a contest or a conflict is an explicit, attributed operation by a principal with declared authority over the key: the winner is a recorded claim (never a blend), the losers are superseded or retracted and stay in the log; the order of preference is a declared total preorder (valid time, then transaction time, then source rank). Consolidation is a background principal that proposes such resolutions through the gate. Acceptance: resolving the three-version fixture leaves one clean value and three retrievable claims. [FRONT-06, FRONT-12, ADV-09, FRONT-13]

**1.10 operations** — `Log × Store × Machines → Log × Store` — TARGET
- **OPS-DERIVED** (TARGET) — TARGET. Every derived artefact (audit, certificate, writeback, shard result) carries (log prefix digest, V, T, schema sha, engine version, format) and can be re-derived from the log; output directories are written atomically with a manifest. [ADV-15, ADV-24, TIME-09]

**1.10.1 erase** — `Log × Subject → Log (payload destroyed, tombstone kept)` — TARGET
- **ERASE-KEY** (TARGET) — TARGET. Raw values live encrypted under per-subject keys; digests and content ids are over commitments, not plaintext; erasure is key destruction. [ADV-18, TIME-15]
- **ERASE-TOMB** (TARGET) — TARGET. erase is the one operation that touches stored bytes: it replaces a payload by a tombstone at every (V, T), keeps the fact's id, stamp and op so the log's order and every digest are unchanged, and marks derived records for scrubbing. [TIME-15, FRONT-13]

**1.10.2 shard** — `Block* × Machines → BlockResult* (coordinator folds)` — TARGET
- **SHARD-FOLD** (TARGET) — TARGET. A shard is a set of blocks; workers return BlockResults by key; the coordinator only folds in key order. A block larger than a machine is the SEP case. [SCALE-17, SCALE-14]

**1.10.3 stream** — `Fact stream → Log × PartitionState` — TARGET
- **N-STREAM** (TARGET) — TARGET. Streaming and batch ingest give the same log digest and the same errors; a partition state (union-find over coordinates, block keys) is maintained per commit so a gate call costs O(touched blocks), not O(graph); resident memory is independent of properties outside the schema. Acceptance: digest equality on a 10⁷-fact stream; gate work counters independent of base size including compile. [SCALE-16, SCALE-10, SCALE-03, ADV-13]

**1.10.4 writeback** — `Audit × Certificate → Cypher (Neo4j writeback v2)` — TARGET
- **WB-ATOMIC** (TARGET) — TARGET. Neo4j writeback v2 is one transaction with a completion marker and a store-digest precondition; export(apply(Δ)) = merge(export(store), Δ) on canonical JSONL, so what the gate judged is what is written. [ADV-14, ADV-22, ADV-15]
- **WB-OFFUSER** (TARGET) — TARGET. Derived data never lives on user nodes or relationships: obstructions, flags and fills are tool-owned nodes keyed by (witness fact ids, V cell, tx interval), closed by tx when the conflict ends; a CDC loop cannot feed itself. Acceptance: live round-trip on the Mac runbook. [TIME-13, ADV-16, TIME-08, ADV-23]

**1.10.5 authority** — `Caller → Principal ; Trust as bitemporal facts` — TARGET
- **AUTH-PRINCIPAL** (TARGET) — TARGET. agent and source are set by the gate from the authenticated caller, never from the delta's own fields; element identity is unique and not agent-writable; retraction of a claim under conflict needs declared authority. [ADV-19, ADV-17, ADV-02]
- **TRUST-FACT** (TARGET) — TARGET. Trust levels, key / cardinality / anchor declarations and per-coordinate τ with a ceiling are bitemporal facts, so changing one later never re-judges an old admit, and an operator can see which policy produced a verdict. [ADV-19, ADV-09, ADV-12, ADV-11]

**1.10.6 ledger** — `Certificate → DecisionRecord (hash-chained)` — TARGET
- **LEDGER** (TARGET) — TARGET. Every gate call, whatever its verdict, appends one hash-chained decision record (certificate id, basis, delta digest, verdict, principal) as a fact by the reserved agent '@gate'; warnings and over-budget verdicts are in it. Acceptance: replaying the ledger reproduces every verdict. [ADV-21, TIME-26, TIME-09]

## 6. Holes

- **HOLE-BH** — Bend proofs and Haskell QuickCheck cross-checks are TARGETS: neither toolchain runs in the build workspace. Tier X covers its stated bounded domain only; tier S says nothing about inputs it did not draw. [FRONT-23]
- **HOLE-RESOLVE** — There is no arbitration. A wrong claim that arrives first stays in the Accepted view until its agent (or, later, an authority: RS1) withdraws it; the true claim that follows is quarantined and both read as contested / flagged. The system reports symmetrically; it does not decide who is right. [ADV-01, FRONT-10, ADV-09]
- **HOLE-AUTHN** — The principal is an argument. Nothing authenticates the caller, so an agent can write under another agent's name; authority rules (VIS-AUTH, GAMMA-PRINCIPAL) are only as strong as the caller's honesty about who it is. [ADV-19, ADV-17]
- **HOLE-SELF-RETRACT** — An agent may withdraw its own claim or its own structure even while it is one side of a conflict; this is labelled (ADMIT-SUPERSEDING, displaced ids, or QUARANTINE when a conflicted block vanishes) and remains visible as-of earlier stamps, but it is not blocked. [ADV-02, MATH-03, ADV-03]
- **HOLE-REASSERT** — The content id excludes the stamp, so re-asserting a claim identical in all nine fields after it was retracted is skipped as a duplicate; the writer must vary `source` (or the interval). A nonce or a per-agent sequence number in the id would remove this. [TIME-22]
- **HOLE-TOL** — Cross-agent agreement on one key is exact JSON equality: 480,000 vs 480,900 by two agents is a contest even though the pair is within σ. Across keys the tolerance σ applies. A per-coordinate tolerance in property units is TRUST-FACT's job. [FRONT-16, ADV-12]
- **HOLE-FRAGILE** — Holonomy within about 1e-9 … 1e-6 of trivial is classified by a fixed tolerance; the three-valued uniqueness (free / forced-fragile / forced-robust) with a stated gap is not implemented, and the core's numerical rank can disagree with the closed form there. S1's domain has no such case. [MATH-05]
- **HOLE-GAIN** — A gain pair carries a constraint (its ratio) and a weight (its magnitude). ω and O depend on ratios only, but fills, energy and per-row flags still change when one constraint is written at another magnitude. [MATH-06]
- **HOLE-AFFINE** — The sheaf is linear with a distinguished origin: a block with non-trivial holonomy forces the value 0, which is a statement about the encoder's origin. It is reported as kind 'holonomy'; the affine sheaf that would state it properly is not built. [MATH-24, ADV-11]
- **HOLE-GIANT** — One giant block is solved sequentially on one core, with a fixed iteration cap that turns into an over-budget verdict; interior blocks, separators and Schur gluing (1.3.4) are targets. Speed-up beyond 2 cores has not been measured on this host. [SCALE-13, SCALE-14, ADV-13, SCALE-05, MATH-16]
- **HOLE-COMPILE** — A gate call still materialises and compiles the whole snapshot for every judged cell (twice: before and after), and the number of cells a long-lived fact meets is not bounded; the cache removes the solves, not this bookkeeping. Incremental partition state is N-STREAM. [SCALE-03, SCALE-12, FRONT-09, SCALE-19, SCALE-08]
- **HOLE-FLOAT** — Floats are certified residuals under a numerical policy, never proofs. Fill values and energy come from CG stopped at a relative residual of 1e-14 (one-sided: CERT1 is a target); ω and O are closed-form but still floating point. [MATH-18]
- **HOLE-N8** — Carried from v1: the skill bridge law K2 is a counting identity until steps carry relations (STEP-REL, K2P), and v1's G5 is false for τ > 0 in sheaf-graph's drift (G5P). sheaf-chrono does not use either. [MATH-07, MATH-04, FRONT-22]
- **HOLE-BENCH** — No result on any external benchmark exists; 'frontier' is a target with a falsifiable plan (1.9.3), not a claim. [FRONT-05, FRONT-20, TIME-28]
- **HOLE-EXTRACT** — Input is typed facts. There is no path from dialogue or documents to facts, no entity resolution and no text or categorical stalk. [FRONT-04, FRONT-07, FRONT-08]
- **HOLE-ERASE** — The log is append-only with content ids over plaintext: an erasure request cannot be honoured until 1.10.1 exists, and this design makes that worse unless payload encryption is added before real data is stored. [ADV-18, TIME-15]
- **HOLE-LEDGER** — A QUARANTINE leaves its facts flagged in the log, but an ADMIT leaves no decision record and a Stale commit leaves nothing; the certificate exists only if the caller keeps it (LEDGER). [ADV-21, TIME-26]
- **HOLE-STRUCT-INCUMBENT** — A structural contest keeps the earliest claim. That protects rows from erasure, and it also means the first agent to name a subject fixes its labels and endpoints until it withdraws them. [ADV-03, ADV-09]

## 7. Ledger coverage — every P1 row

| ledger row | theme | claim (short) | addressed by | executed? |
|---|---|---|---|---|
| MATH-01 | Θ3 | L6's sentence 'a contradiction cannot dilute below tau by passing through many missing values' is false: th… | OBS-LEN, OBS-DEF, OBS-THR, THR-INT | executed |
| MATH-02 | Θ2 | Gate admission is not closed under concurrent writes: two deltas each ADMITted against the same base can me… | GAMMA-ORDER, GAMMA-CAS, GAMMA-LOC, GAMMA-CLOSED | executed |
| MATH-03 | Θ1 | There is no time in the model: a write overwrites, so a retraction is indistinguishable from 'never recorde… | T0, T5, G-NOERASE, GAMMA-ERASE, HOLE-SELF-RETRACT | executed + target/hole |
| MATH-04 | Θ3 | G5 as stated is false for tau > 0: two faithful runs that agree exactly on the hole's interface glue to a r… | FLAG-LOC, G5P, HOLE-N8 | executed + target/hole |
| MATH-07 | Θ6 | The operad is syntactic: a step relates its inputs to its outputs by nothing, so composition can neither pr… | STEP-REL, K2P, COMP, HOLE-N8 | target / hole only |
| MATH-08 | Θ1 | The right object for temporal memory is a functor from rectangles of the bitemporal plane to graphs-with-sh… | AS-GRID, T1, AS-RECT | executed + target/hole |
| MATH-17 | Θ4 | Fill and obstruction compose exactly by Schur complement on shared boundary values: the boundary quadratic … | DD1, DD2, REG-BB, LOC | executed + target/hole |
| SCALE-01 | Θ2 | The gate's verdict on a write depends on unrelated conflicts elsewhere in the graph: the same delta is REJE… | GAMMA-LOC, THR-INT, OBS-THR | executed |
| SCALE-02 | Θ4 | An audit runs the whole core analysis twice and throws away the stage that costs ~95% of it: the product re… | S1, W1 | executed |
| SCALE-03 | Θ2 | The gate does two full audits (up to four full core analyses) whatever the size of the write, so a 1-node w… | P2, GAMMA-WORK, HOLE-COMPILE | executed + target/hole |
| SCALE-04 | Θ4 | A component's filled values and discords depend on unrelated components, because the core solves the fill o… | LOC, SOL-SEQ | executed |
| SCALE-05 | Θ4 | The system does not scale with cores today: a second core changes audit time by at most 14%. | P1, HOLE-GIANT | executed + target/hole |
| SCALE-12 | Θ4 | Content-hashed components make incremental recompute cheap enough that compile, not numerics, becomes the c… | ENG-KEY, C-KEY, P2 | executed |
| SCALE-13 | Θ4 | The right unit of work is the interior block (missing coordinates connected through missing coordinates) pl… | B1, HOLE-GIANT | target / hole only |
| TIME-01 | Θ1 | A legitimate knowledge update is indistinguishable from a contradiction: with no valid time, two values tha… | GAMMA-JUDGE, T2, GAMMA-CELLS | executed |
| TIME-02 | Θ1 | base ∪ Δ replaces a node wholesale, so an update is also a silent retraction of every property it does not … | FACT-WF, G-NOERASE, GAMMA-ERASE | executed |
| TIME-03 | Θ1 | Arrival order is the only order: a late-arriving older fact overwrites the newer one and becomes 'current'. | T3, T2, CLK-TICK | executed |
| TIME-04 | Θ2 | The gate has no basis: fed post-commit CDC, where the exported base already contains the change, a write it… | GAMMA-BASIS, GAMMA-CAS | executed |
| TIME-05 | Θ2 | Two agents gated against the same base can both be ADMITted and jointly commit a contradiction (write skew). | GAMMA-CAS, GAMMA-ORDER, GAMMA-CLOSED | executed |
| TIME-06 | Θ1 | Deletes cannot be expressed, and a delete-shaped line is silently read as 'replace this node with an empty … | FACT-WF, T5, VIS-AUTH | executed |
| TIME-19 | Θ1 | The primitive is an append-only log of facts; a property graph is a derived snapshot of it. | T0, FACT-ID, LOG-CANON | executed |
| TIME-20 | Θ1 | T1: as-of is a monotone, idempotent restriction — the snapshot functor from the poset of log prefixes. | T1, AS-GRID | executed |
| TIME-21 | Θ1 | T2: per (subject, property, agent), the facts visible at any tx have pairwise disjoint valid intervals. | T2 | executed |
| TIME-22 | Θ1 | T3: replay determinism — every snapshot and every report is a function of the log as a set of stamped facts… | T3, LOG-SET | executed |
| TIME-23 | Θ1 | T4: an audit as of tx t depends only on facts with tx <= t — the past is not rewritten by later knowledge. | T4 | executed |
| TIME-24 | Θ1 | T5: supersession, correction and retraction are three different operations with different as-of behaviour, … | T5 | executed |
| TIME-26 | Θ2 | The gate must be a function of (log, basis, Δ, valid scope), with verdicts that are replay-stable and monot… | GAMMA-BASIS, GAMMA-CELLS, GAMMA-JUDGE, LEDGER, HOLE-LEDGER | executed + target/hole |
| FRONT-01 | Θ1 | The gate has no time model, so a legitimate knowledge update (a later value for the same attribute) is reje… | GAMMA-JUDGE, T2 | executed |
| FRONT-02 | Θ1 | An update is an in-place overwrite keyed by id, so the earlier value is destroyed; there is no transaction-… | T0, T4 | executed |
| FRONT-03 | Θ7 | The system has no read path: nothing takes a question or a key and returns memories, so it is a write-side … | RC1, RC2, RC-TAG, IF-AUDIT-RECALL | executed |
| FRONT-04 | Θ7 | Input must already be a typed property graph; there is no path from dialogue or documents to facts, and eve… | EXT-X1, EXT-X2, EXT-X3, HOLE-EXTRACT | target / hole only |
| FRONT-05 | Θ7 | There is no result on any external benchmark, so 'frontier' is currently an unfalsifiable claim. | EV-G8, EV-CLAIM, HOLE-BENCH | target / hole only |
| FRONT-06 | Θ3 | When versions of a fact disagree, fill returns their energy-minimising blend, a value nobody asserted, mark… | G-NOFAB, RC2, FILL-BAND, FILL-REC | executed |
| FRONT-14 | Θ7 | Contradiction handling is where every published memory system scores worst, and it is the one capability th… | CR1, EV-OWN, EV1 | executed + target/hole |
| FRONT-20 | Θ7 | The honest frontier claim available is 'best published conflict resolution with located witnesses, at non-i… | EV1, EV2, EV3, EV-CLAIM | target / hole only |
| ADV-01 | Θ2 | The gate is first-writer-wins: a false value written where nothing is recorded yet is ADMITted, and the tru… | G-NOFWW, RES-SYM, GAMMA-QUAR, HOLE-RESOLVE | executed + target/hole |
| ADV-02 | Θ1 | A delta may overwrite any existing node wholesale, so an agent can erase other agents' recorded values; ene… | G-NOERASE, VIS-AUTH, T0, HOLE-SELF-RETRACT | executed + target/hole |
| ADV-03 | Θ2 | The shipped rejected write (delta-bad) is ADMITted if the same delta also strips the labels of the node it … | MAT-STRUCT, GAMMA-ERASE, GAMMA-COVER, G-NOERASE | executed |
| ADV-05 | Θ2 | A new contradiction through a filled value is ADMITted when the same delta lowers energy elsewhere, because… | GAMMA-NOCREDIT, OBS-LEN, GAMMA-LOC | executed |
| ADV-06 | Θ2 | An existing conflict is cover for arbitrary rewrites: the witness rule compares only the size of a flag's d… | GAMMA-NOCOVER | executed |
| ADV-07 | Θ2 | Two gates on the same base admit two deltas whose union is not admissible, and nothing binds a verdict to t… | GAMMA-CAS, GAMMA-CERT, GAMMA-BASIS | executed |
| ADV-13 | Θ4 | One cheap, perfectly coherent delta makes the gate unusable: cost is superlinear in the largest component, … | P3, GAMMA-WORK, P3-ASYM, HOLE-GIANT | executed + target/hole |
| ADV-19 | Θ5 | No fact carries a source, so the gate cannot tell 'agent note, unverified' from a system of record; and the… | PR1, PR2, G-TRUST, GAMMA-PRINCIPAL, HOLE-AUTHN | executed + target/hole |
| ADV-20 | Θ1 | The target is bitemporal; the current model has no time at all — a delta destroys what it replaces, a super… | T0, T4, T5, GAMMA-BASIS | executed |
| ADV-25 | Θ2 | The gate needs three algebraic laws it does not have today — order independence, closure, and locality — an… | GAMMA-ORDER, GAMMA-CLOSED, GAMMA-LOC | executed |

Counts: 43 nodes (24 executed, 19 target), 29 edges, 152 laws (B 7, C 6, P 29, R 50, S 3, TARGET 42, X 15), 18 holes, 45 P1 rows addressed, 68 test functions named.

## 8. Test functions the builder writes (68)

```
law_as_grid_piecewise_constant
law_as_view_claims_view_ignores_quarantine_flags
law_c_key_equal_keys_equal_results
law_clk_tick_strictly_increases
law_clk_total_order
law_cr1_planted_contradiction_is_located
law_det_canonical_fold
law_eng_key_binds_engine_schema_policy_content
law_fact_id_is_content_address
law_fact_wf_refuses_malformed_by_name
law_fill_band_fills_stay_in_boundary_band
law_fill_rec_contested_gets_recommendation_not_value
law_flag_loc_flags_are_evidence_only
law_g_noerase_no_agent_erases_anothers_evidence
law_g_nofab_no_unasserted_value_is_served
law_g_nofww_reading_is_symmetric_in_arrival
law_g_trust_never_mutes_a_disagreement
law_gamma_basis_verdict_is_replay_stable
law_gamma_cas_stale_basis_is_refused
law_gamma_cells_every_met_valid_cell_is_judged
law_gamma_cert_certificate_is_complete_and_canonical
law_gamma_closed_admitted_sequences_stay_within_budget
law_gamma_cover_checked_nothing_is_labelled
law_gamma_erase_removal_is_judged_and_named
law_gamma_judge_verdict_table
law_gamma_loc_disjoint_base_never_changes_verdict
law_gamma_nocover_conflict_is_not_cover
law_gamma_nocredit_no_credit_between_blocks
law_gamma_noratchet_budget_is_absolute
law_gamma_order_disjoint_deltas_commute
law_gamma_principal_one_agent_per_delta
law_gamma_quar_quarantine_keeps_and_reports
law_gamma_work_cost_follows_the_touched_blocks
law_if_asof_eng_contested_value_never_enters_a_boundary
law_if_audit_recall_tag_is_a_projection_of_the_audit
law_if_fact_append_is_atomic
law_loc_block_result_ignores_other_blocks
law_log_set_union_is_commutative_and_idempotent
law_mat_struct_contest_never_erases_structure
law_mat_total_nothing_dropped_silently
law_obs_def_distance_to_sections
law_obs_len_length_free
law_obs_mono_insertions_never_lower
law_obs_pair_omega_is_chebyshev_distance
law_obs_thr_conflict_iff_omega_squared_exceeds_tau
law_p1_parallel_equals_serial
law_p2_incremental_equals_full
law_p3_counted_budget_over_budget_verdict
law_pr1_every_claim_is_attributed
law_rc1_recall_respects_valid_and_tx_time
law_rc2_filled_is_never_served_as_recorded
law_rc_tag_five_outcomes_on_the_fixture
law_res_contest_omits_value_keeps_claims
law_res_sym_contest_ignores_tx_order
law_root_fence_no_network_and_core_is_oracle_only
law_s1_fast_path_equals_core
law_sol_fill_boundary_fixed_and_grounding
law_sol_hol_log_space_holonomy
law_t0_append_only
law_t1_as_of_monotone
law_t2_one_claim_per_key_agent
law_t3_replay_determinism
law_t4_audit_ignores_later_facts
law_t5_ops_are_distinct
law_t6_lifetime_equals_pointwise_audit
law_thr_int_verdict_is_intensive
law_vis_auth_cross_agent_ops_are_inert
law_w1_work_counters
```

## Amendments made while executing the laws (builder, 2026-12-05)

Running the 68 named tests against the build found two places where the spec text was weaker than its own intent.
Both are fixed in `spec.json` and in `rust/sheaf-chrono/src/gate.rs`; the tests pin the stronger reading.

1. **GAMMA-JUDGE predecessors.** The build first matched an after-block to the before-blocks that shared a *node*.
   A Decision node carries a tier coordinate and a max_risk coordinate in two different blocks, so dec-5's tier
   conflict (ω 0.30) counted as a predecessor of the pol-1 max_risk block, and delta-bad "lowered" ω from 0.30 to
   0.075 and was ADMITTED — credit between blocks through a shared node. Predecessors are now blocks that share a
   coordinate. Consequence on the shipped fixture: delta-bad is Q2, not Q1 (the pol-1 block already holds the dec-2
   conflict), and delta-good waits under Q2 until delta-fix lowers that conflict. On the corrected fixture delta-bad
   is Q1 and delta-good is ADMIT.
2. **GAMMA-ERASE.** "No successor block" let an agent retract the relationship mem-5 → org-5 and hide the
   1.2M-vs-480k contradiction: org-5 kept a successor block (through app-5), ω fell to 0 and the delta was admitted
   as a resolution. Q6 now fires whenever both witness values stay asserted, unchanged, and no after-block holds both.
   Retracting or superseding one side is still the way to resolve a conflict (ADMIT-SUPERSEDING, note "resolved by
   retraction").
3. **Re-gating a delta already in the log (GAMMA-BASIS)** judged the after-state with the delta's facts still
   carrying their quarantined flags, so re-sent CDC of a quarantined write came back ADMIT. The after-state now treats
   every fact of Δ as accepted.
