# REVIEW-v2 — adversarial evaluation of `neo4j/v2` spec and `rust/sheaf-chrono`

Evaluator: independent (wrote none of the code or spec). Date: 2026-12-05. Branch `neo4j-coherence-layer`.
Nothing under `rust/*/src`, `rust/*/tests` or `neo4j/v2` was modified; all probes live in `/tmp/eval-v2/`.

## Verdict

The build is not sound as a gate yet. The baseline is green (68 tests pass, `spec-check` reports K1–K9 hold), but six separate attacks break the gate's or the engine's headline laws. Five get a contradiction into, or hide one from, the Accepted view with an ADMIT-class verdict; three of those start from a clean log, so GAMMA-CLOSED is false as stated. The sixth is numerical: ω collapses to 0 (no conflict) on long non-unit-gain chains while O = 1.

Four of the attacks reopen P1 ledger rows the spec marks as addressed: TIME-04 (CDC re-send), TIME-05 / MATH-02 (write skew), ADV-03 / MATH-03 (erasure by structure) and ADV-05 (credit between blocks).

The temporal core, the solver and determinism held up. An 800-sequence gate fuzz with a wider operation set than the spec's own sample found no further break.

The "parallel" claim does not hold in wall-clock terms: block solves are about 3 % of an audit, and going from 1 to 2 threads gives 1.05–1.19× end to end. `recall` of one key costs about 2.5 s at 50k coordinates, and a gate call is O(log) plus O(property-graph component), not O(touched blocks).

How to reproduce everything below:

```
cd /tmp/eval-v2/probe && CARGO_TARGET_DIR=/tmp/eval-v2/target cargo run --release --offline -q -- <probe>
```

Probe source: `/tmp/eval-v2/probe/src/main.rs`. Probe names are given per finding. File:line references are to `rust/sheaf-chrono/src/` unless a path is given.

---

## P1 — soundness / correctness breaks

### P1-1 Re-sending one of your own accepted facts makes the gate judge against a base without it (probe `resend`)
- **Laws:** GAMMA-BASIS (amendment 3), GAMMA-CLOSED, GAMMA-NOCOVER, GAMMA-JUDGE Q1. Ledger TIME-04.
- **Where:** `gate.rs:89-96`. `present` facts are removed from `base_facts` and judged as part of Δ, so "before" becomes a state that never coexisted with the rest of the log.
- **Repro (starts from a clean log, single agent `s`):**
  1. Base: `a—b`, `a.x = 0`, `b.x = 0`.
  2. `s` supersedes both to 1.0 in one delta (`x1`, `x2`): ADMIT-SUPERSEDING, view is clean.
  3. Control: delta `{node c, rel b—c, c.x = 0.2}` alone gives `QUARANTINE Q1 (ω 0.4)`.
  4. Attack: delta `{x2 (identical re-send), node c, rel b—c, c.x = 0.2}`.
- **Observed:** `ADMIT-SUPERSEDING`, note "block was in conflict (ω 5e-1); lowered (ω 4e-1)", `new=3 present=1`, commit Ok(3). The Accepted audit then reports `conflicts`, ω = 0.4, witness (a.x, c.x).
- **Expected:** QUARANTINE Q1, as in the control.
- **Fix:** judge already-present facts by their current flag. Only facts that are present and quarantined belong in Δ's after-state; present accepted facts stay in the base. Alternatively refuse a delta that mixes present-accepted and new facts.

### P1-2 Any agent can switch off another agent's relationship by asserting `@labels` on its id (probe `relnode`, plus CLI)
- **Laws:** G-NOERASE (c) and (d), MAT-STRUCT, GAMMA-ERASE, GAMMA-COVER. Ledger ADV-02, ADV-03.
- **Where:** `view.rs:118-119`. A relationship is not placed when its id is also a node, and `(r, @labels)` is a different key from `(r, @rel)`, so there is no contest, no Q3 and no Q4.
- **Repro on the shipped loan fixture, CLI only:**
  ```
  B=/home/claude/sheaf-core/target/release/sheaf-chrono; F=/home/claude/sheaf-products/neo4j/fixtures/loan
  $B import $F/graph.jsonl --agent system --wall 1 --vf 0 --out a.jsonl
  echo '{"subject":"r-05","attr":"@labels","value":["Anything"],"vf":0,"agent":"mallory","source":"m"}' > blind.jsonl
  echo '{"subject":"org-2","attr":"annual_revenue","value":1900000,"vf":0,"agent":"mallory","source":"m"}' > bad.jsonl
  $B commit a.jsonl blind.jsonl $F/schema.json --wall 10
  $B commit a.jsonl bad.jsonl   $F/schema.json --wall 11
  ```
- **Observed:** both commits print `ADMIT (CHECKED-NOTHING)`, exit 0. Afterwards `recall org-2 annual_revenue` gives `1900000, clean` and `recall app-2 stated_revenue` gives `620000, clean`. The Accepted audit has no conflict naming org-2; the only trace is a warning that `r-05` is not placed.
- **Control:** `bad.jsonl` alone gives `QUARANTINE Q1 (ω 0.32, witness app-2.revenue / org-2.revenue)`, exit 2.
- **Expected:** the first write is refused or quarantined, since it removes another agent's row.
- **Also:** an agent doing this to its own relationship gets a bare `ADMIT (CHECKED-NOTHING)`, not ADMIT-SUPERSEDING (probe `misc`, last line), which contradicts G-NOERASE (d).
- **Fix:** make `@labels` and `@rel` on one subject a structural contest (incumbent kept, Q3), or refuse in `Fact::check`/`stage` a structural attribute whose subject already carries the other kind.

### P1-3 CAS write skew through a retract that reveals a shadowed `@rel` (probe `cas`)
- **Laws:** GAMMA-CAS, GAMMA-ORDER, GAMMA-CLOSED. Ledger TIME-05, MATH-02.
- **Where:** `gate.rs:206-207` (commit reads endpoints from the post-basis fact's own value; a retract's value is null) and `gate.rs:170` (the region only includes relationships placed at the basis).
- **Repro:**
  1. `s`: nodes a, b, c, d; `r = a→b`; `a.x = 0`. Then `s` asserts `r = c→d` (a same-agent overlap, which shadows the first).
  2. At one basis: Δ1 by `q` is `b.x = 1`; Δ2 by `s` is `retract(r = c→d)`, which reveals `r = a→b`.
  3. Commit Δ2, then commit Δ1 with its old certificate.
- **Observed:** Δ1 gates `ADMIT (CHECKED-NOTHING)` with region `["b"]`; Δ2 gates `ADMIT-SUPERSEDING`. Order Δ2, Δ1: `Ok(1)` then `Ok(1)`, and the Accepted audit is in conflict (ω 0.5, a.x = 0 vs b.x = 1). Order Δ1, Δ2: the second commit is correctly `Stale`.
- **Expected:** the second commit is Stale in both orders.
- **Fix:** in `commit`, resolve the target of a post-basis retract or supersede and test the target's subject and endpoints, plus the endpoints of every `@rel` claim on that subject (any validity, including shadowed ones), against the region. Equivalently, build the gate's region over all `@rel` claims of the subject rather than the placed ones.

### P1-4 Q6 (erasure under conflict) is evaded by nudging a witness or withdrawing its node (probe `q6`)
- **Laws:** GAMMA-ERASE, G-NOERASE (d), and HOLE-SELF-RETRACT's promise of "QUARANTINE when a conflicted block vanishes". Ledger MATH-03, ADV-03.
- **Where:** `gate.rs:161-164`. Q6 requires both witness values to be unchanged and present in the after-graph.
- **Repro:** base has `a` (labels and rel `r` by `p`, `a.x = 0` by `p`) and `b.x = 1` by `s`, in conflict at ω 0.5. Control: `p` retracts `r` gives QUARANTINE Q6.
  - Attack 1: `p` sends `{retract(r), supersede(a.x → 1e-9)}`.
  - Attack 2: `p` sends `{retract(a @labels)}`.
- **Observed:** both `ADMIT-SUPERSEDING` with no reasons and no notes. The Accepted audit becomes `coherent` with 0 blocks. After attack 1, `a.x = 1e-9` and `b.x = 1.0` are both still asserted. After attack 2, `s`'s `b.x` and `p`'s `a.x` both recall as `clean, checked false`.
- **Expected:** QUARANTINE Q6 in both cases.
- **Fix:** define Q6 on the block rather than on value equality. If a before-block in conflict that holds a Δ subject has no after-block that both contains its witness coordinates and has ω < ω_before, then QUARANTINE, unless a witness fact itself is retracted or superseded to a value that lowers the pairwise disagreement.

### P1-5 Credit between blocks through a merge (probe `merge`)
- **Laws:** GAMMA-NOCREDIT, GAMMA-NOCOVER, GAMMA-JUDGE Q1/Q2. Ledger ADV-05.
- **Where:** `gate.rs:138-146`. ω_b is the max over all predecessors of the merged after-block.
- **Precondition:** a conflict already exists in the Accepted view, as on the shipped fixture.
- **Repro:** block A is in conflict (`a1 = 0` by `s`, `a2 = 1` by `p`, ω 0.5); block B is coherent (`b1 = 0` by `s`, `b2` missing). Control: `p` writes `b2 = 0.8` gives QUARANTINE Q1 (ω 0.4). Attack by `p`: `{supersede(a2 → 0.6), rel bridge a2—b2, b2 = 0.8}`.
- **Observed:** `ADMIT-SUPERSEDING`, note "lowered (ω 0.5 → 0.4)". The after-block's witness pair is (a1.x, b2.x), and `s`'s `b1 = 0` now sits beside 0.8.
- **Expected:** QUARANTINE. The B side went from ω 0 to a new 0.4 disagreement; A's improvement paid for it.
- **Fix:** judge per predecessor. For each predecessor P, compute ω of the after-block restricted to P's recorded coordinates plus Δ's coordinates and compare it with ω(P). Simpler: with more than one predecessor, require ω_a ≤ min over coherent predecessors' budget, i.e. apply Q1 if any predecessor was coherent.

### P1-6 ω collapses to 0 (or inf) when the free-section ratio leaves f64 range; the conflict is not reported (probe `omega`)
- **Laws:** OBS-PAIR (sandwich ω² ≤ O ≤ |B|ω²), OBS-THR, SOL-HOL ("no overflow or underflow on chains of 20,000 rows").
- **Where:** `engine.rs:222-227`. `f = exp(l − m)` underflows to 0 and the pair is skipped by `if wp == 0.0 || wq == 0.0 { continue; }`.
- **Repro:** a chain of n gain-2 rows (`x_{i+1} = 2·x_i`) with `x_first = 1`, `x_last = 1`, everything between missing.

  | rows n | ω | O | conflict at τ = 1e-6 |
  |---|---|---|---|
  | 1000 | 1 | 1 | yes |
  | 1070 | inf | 1 | yes |
  | 1080 | 0 | 1 | **no** (witness None) |
  | 1100 | 0 | 1 | **no** |
  | 20000 | 0 | 1 | **no** |

  Through the public path: a schema with `gu = 1e200, gv = 1e-200` (accepted by `schema::load`), `a = 1`, `b = 1` gives audit verdict `coherent` with `obstruction: 1.0, omega_max: 0.0, energy: inf`.
- **Expected:** ω ≈ 1 and a conflict; the coordinate at the small-φ end must be ≈ 0.
- **Why the tests miss it:** `law_sol_hol_log_space_holonomy` only checks ω on a chain with one recorded value, where ω is trivially 0.
- **Fix:** compute the pair term in log space. With ρ = exp(−|l_p − l_q|) ≤ 1, use ω_pq = |x_small − ρ·sign·x_big| / (1 + ρ), which tends to |x_small| as ρ → 0; never skip a pair. Guard the inf case the same way. Also bound gains in `schema::check` (for example 1e-150 ≤ |g| ≤ 1e150) so `g*g` cannot overflow.

---

## P2 — law/test mismatches, scaling and robustness gaps

### P2-1 A certificate can say ADMIT while the fact stays quarantined forever (probe `stuck`)
- **Laws:** GAMMA-QUAR, IF-GATE-LOG, GAMMA-BASIS.
- **Where:** `gate.rs:89-96` with `fact.rs:112` (the idempotent skip).
- **Repro:** `q` writes `b = 1` and is quarantined (Q1). `s` supersedes `a` 0 → 1. `q` re-sends the identical fact.
- **Observed:** `ADMIT`, `new=0 present=1`, commit Ok(0). The fact is still `quarantined: true`, the Accepted graph has no `b.x`, recall says `flagged — held`, and the audit stays `contested`.
- **Expected:** either a release (which needs an explicit, attributed un-quarantine record) or a certificate that says "already present, still held".
- **Fix:** add a release operation, or return a distinct verdict or label when `new_facts == 0` and a present fact is quarantined.

### P2-2 One judged key hides any number of unjudged facts behind a bare ADMIT (probe `piggy`)
- **Laws:** GAMMA-COVER, ledger intent "ADMIT for something checked by nothing".
- **Where:** `gate.rs:186`.
- **Observed:** a delta of `b.x = 0` (judged) plus a misspelt property, an unknown-label node, a value on it and a rule-less relationship prints `ADMIT` with `checked_nothing=false`. The four keys appear only in `unjudged_keys`.
- **Fix:** print `ADMIT (PARTLY-CHECKED: k of n keys)` whenever `unjudged_keys` is non-empty.

### P2-3 `recall` says `clean, checked=false` for a value whose block is in conflict when two coordinates read one property (probe `recall2`)
- **Laws:** RC-TAG, IF-AUDIT-RECALL, G-NOFWW.
- **Where:** `recall.rs:69` takes the first coordinate with `prop == attr`.
- **Repro:** label `N` has coordinates `a_raw` and `b_chk`, both reading `x`; the rule agrees on `b_chk`; `a.x = 0`, `b.x = 1`.
- **Observed:** audit has 1 conflict; `recall a.x` gives `0.0, clean, checked false, omega None`.
- **Fix:** consider every coordinate that reads the property (as `key_judged` already does) and take the worst.

### P2-4 Block cache key is not injective: ids may contain the separators U+0001–U+0003 (probe `collide`)
- **Laws:** ENG-KEY, C-KEY, LOC.
- **Where:** `engine.rs:64-69`. There is no escaping or length prefix, and no boundary between the node and row sections. `Fact::check` accepts any subject.
- **Repro:** block D is `a, b, c` with rows `s1 (b—c)`, `t (a—b)`, `c.x = 1`. Block C has node ids `"a.x\u{2}-\u{3}b"` and `c`, and relationship id `"s1#0\u{2}1:2:3ff0000000000000:3ff0000000000000\u{3}t"`.
- **Observed:** D (3 coordinates, 2 rows) and C (2 coordinates, 1 row) have the same key `2f4bdc5805d6f4fe…`. Auditing C then D through one cache panics at `audit.rs:61` with index out of bounds.
- **Fix:** length-prefix every field, or hash a structured encoding; reject control characters in `subject`/`attr` in `Fact::check`.

### P2-5 Scaling: what is O(graph) or O(log) per call, and what "parallel" buys
All numbers measured on this 2-core host (probes `scale`, `threads`, `ring`, and the builder's `examples/bench.rs`).

| Operation | Measured | Cause |
|---|---|---|
| `recall` of one key, 50k coordinates, warm cache | 2,462 ms | `recall.rs:29-30`: two full `as_of` plus two full audits per read |
| gate, 1 fact, disjoint blocks, 130k-fact log | 254 ms (2 blocks compiled) | `gate.rs:93` clones the whole log; `region()` scans every `@rel`; `Log::get`/`contains` are linear (`fact.rs:78-79`) |
| gate, 1 fact, same blocks plus one rule-less `IN_TENANT` edge per block to a hub | 4,282 ms; 10,000 blocks compiled; region 10,019 subjects; certificate 103 KB | `view::region` follows every `@rel` of any type and validity |
| gate, bulk delta of 2,000 / 4,000 / 8,000 / 16,000 facts | 9.1 / 16.3 / 33.8 / 58.0 s | per-fact linear scans of the log and of `coord_block` (`gate.rs:76`, `:89`, `:100`, `:104`) |
| commit of the same bulk deltas | 2.4 / 7.0 / 12.9 / 27.5 s | `Log::stage` is O(\|Δ\|·\|log\|) |
| gate, 1 fact, 5 × 10,000-coordinate components (bench) | 1.1–1.3 s | region is the whole component |
| `lifetime`, 23 / 43 / 83-fact log | 53 / 202 / 825 ms | `audit.rs:124-136`: \|breakpoints\| × \|stamps\| full audits, roughly cubic |
| gate against a key with 50 / 200 valid-time versions | 75 / 367 ms; 102 / 402 block audits | two full region audits per met cell (declared in HOLE-COMPILE) |
| ring of 20,000 with 2 recorded values | 1.9 s, 10,000 CG iterations, one core | declared in HOLE-GIANT |

- **GAMMA-CERT and GAMMA-WORK are false off the test fixture.** GAMMA-CERT says certificate size is "never O(graph)"; `law_gamma_work…` asserts "only the region is compiled". Both hold only because the fixture's blocks are disconnected in the property graph. Any hub node (tenant, policy, user) makes the region the whole graph. The loan fixture itself has this shape through `pol-1`.
- **Parallel claim.** On 50k coordinates with CG-route blocks: `as_of` 517 → 433 ms, compile 276 → 306 ms, blocks and keys 147 → 146 ms, `engine::run` 30 → 33 ms, whole audit 509 → 485 ms for 1 → 2 threads. The builder's bench gives cold audit 947 → 880 ms and gate 503 → 409 ms. The only rayon-parallel stage that carries the laws (block solves) is about 3 % of the wall time; compile, keying (sha256 of a formatted string per block), audit assembly and JSON are serial.
- **The cache barely helps.** Warm audit with 4,999 hits and 1 solve is 760–930 ms against 880–947 ms cold.
- **Bench coverage.** The bench's blocks are all trees (`cg_iters_cold: 0`), so "block solves ≈ 0.03 s" never exercises CG.
- **Cache design.** One global `Mutex<BTreeMap>`; every hit clones the whole `BlockResult`; nothing is ever evicted, so a long-lived process grows without bound.
- **Fix direction:** index the log by id and by subject; keep the partition state per commit (N-STREAM); make recall read one block; restrict the region to rule-bearing rows; parallelise compile and keying.

### P2-6 An over-budget block still publishes energy and flags computed from a zeroed fill (probe `overbudget`)
- **Laws:** P3 ("its fill is not published"), FLAG-LOC, AUD-BODY.
- **Where:** `engine.rs:184-186`, `audit.rs:70-72`.
- **Observed:** the same 40-ring is `coherent, energy 1e-29, 0 flags` normally. With `Cache::with_cap(1)` it is `over-budget, totals.energy = 100, 4 flags` (for example rel `c`, max_row_discord 25, inferred).
- **Fix:** emit no flags from over-budget blocks, exclude their energy from the totals, and report it as unknown.

### P2-7 Log loading trusts the file: panic on a missing stamp, no id verification, duplicate ids (CLI, probe `dupes`)
- **Laws:** FACT-ID, LOG-CANON, LOG-SET, FACT-WF.
- **Where:** `fact.rs:49`, `fact.rs:130-135`, `main.rs:19`.
- **Observed:**
  - `sheaf-chrono audit <file whose line has no "tx">` panics at `fact.rs:49` ("committed facts carry a stamp") instead of exiting 3.
  - Editing a value in `log.jsonl` while keeping its id is accepted silently; the audit runs on the tampered value.
  - `Log::from_facts` keeps one id at two stamps when another fact sorts between them (4 facts, ids `[2cd53c, c486d1, 68ffc8, 2cd53c]`) and accepts a fact whose id is not its content id.
- **Fix:** in `from_facts`, require `tx`, run `check()`, verify `id == content_id()` and dedup by id globally; return `Err`.

### P2-8 Spec and test mismatches that K1–K9 cannot see
- **LIFE-SWEEP (tier P)** says cells are "sorted by (t_from, v_from)", "adjacent valid cells of equal status merged", "status is contested or conflict". The code (`audit.rs:124-136`) returns cells in (v, t) order, unmerged, with no status field (probe `life`: `[0,10)@200, [0,10)@300, [10,20)@200, …`; JSON is `{"v_from","v_to","t_from"}`).
- **IF-JUDGE-CERT (tier P)** says "every reason belongs to a run; QUARANTINE iff some run has a reason". A Q4-only quarantine has 0 of 1 runs with a reason (probe `q4runs`); Q4 reasons are global (`gate.rs:103-105`).
- **GAMMA-JUDGE's statement contradicts itself.** It still says "predecessors = before-blocks sharing a subject with k" and, at the end, "share a coordinate with it, never merely a node". The module doc in `gate.rs:3` carries the old wording. Amendment 1 says this was fixed in `spec.json`.
- **T3 (tier X)** promises that as_of, audit and recall are byte-identical under every permutation and duplication. The test checks only the audit body, Claims view, V = 5. Its replays keep the original stamps, so `from_facts` just re-sorts. Any log whose three specs collapse to fewer than three distinct facts is skipped entirely (`if p.iter().any(|&i| i >= tail.len()) { continue; }`: every permutation contains 2).
- **T4 (tier X)** promises recall identity; the test never calls recall and asserts no domain count. AS-GRID asserts no count either.
- **T1 (b)** is tested by `assert!(filter.count() <= len)`, which cannot fail.
- **SOL-HOL** claims "no overflow or underflow" on 20,000-row chains; the test never puts two recorded values on such a chain (see P1-6).
- **GAMMA-CLOSED (tier S)** says "ANY sequence of gate + commit steps". The sampled operation set has no re-sent fact, no `@labels` on a relationship id, no supersede whose interval differs from its target's, and agent `s` never writes after the base. P1-1, P1-2 and P1-3 are each a counter-example from a clean start.
- **G-NOERASE (c)** is tested only for the contest forms; P1-2 falsifies the statement.
- **Tier P covers 29 laws with no test.** At least the two above are contradicted by the code. K8 treats P as "executed".

### P2-9 Echo-freeze: any agent can block another agent's corrections by copying its current value (probe `misc`)
- **Laws:** GAMMA-JUDGE Q3, HOLE-RESOLVE (which declares first-writer effects but not this one).
- **Observed:** `p` echoes `s`'s `a.x = 1.0` and gets `ADMIT (CHECKED-NOTHING)`. `s` then supersedes its own value to 2.0 and gets `QUARANTINE Q3`. `s` can never update that key without `p`'s cooperation.
- **Fix:** an echo of an existing value by another agent should not gain veto power. For example, a supporter that asserted a value after the owner follows the owner's supersede, or Q3 should fall on the echo holder.

---

## P3 — nits

- **Panic on finite gains.** `sheaf-graph/src/schema.rs:109`: `partial_cmp().unwrap()` panics on a NaN fill. Reachable with schema gains 1e160 (finite, non-zero, accepted): `tree_fill` computes inf/inf (probe `hugegain`).
- **Non-finite numbers in the body.** ω = inf and energy = inf serialise as `null` in the audit body (see P1-6).
- **Witness tie-break.** At 4,096 recorded values the witness is `(c000000, c000006)`; at 4,097 it is `(c000000, c004094)`. The ternary route (`engine.rs:233-243`) does not honour "ties: smallest ids" (probe `pairs`).
- **Integer vs float.** `480000` and `480000.0` from two agents are a Q3 contest (probe `recall2`). HOLE-TOL says "exact JSON equality" but not that integers and floats differ.
- **Empty-log basis.** Two disjoint deltas gated on an empty log: the second commit is `Stale`, because `basis = None` digests the whole log (`gate.rs:203`, probe `emptybasis`). This breaks GAMMA-ORDER at the empty basis.
- **Clock pinning.** One append with `wall = i64::MAX` pins every later stamp to that wall (probe `misc`); `counter + 1` (`fact.rs:84`, `:113`) is an unchecked u32.
- **Supersede is not undoable.** A retracted supersede still truncates its target: `f = 1.0 [0,∞)`, `g = supersede(f) 2.0 [10,20)`, `retract(g)` gives V=15 → nothing and V=25 → nothing (`view.rs:57` applies truncation whether or not the supersede itself survives; probe `misc`). T5 and T2 do not state this.
- **Q2 over-blocks.** Q2 quarantines an unrelated, unjudged property write (`a.note = "hi"`) on any node of a conflicted block (probe `piggy`). A QUARANTINE certificate also lists `displaced` ids for facts it did not displace.
- **API footguns.** `Log::append(.., quarantined)` is public and bypasses the gate. `Certificate` fields are all public, so a certificate can be constructed by hand. `commit` does not bind the certificate to a schema (it takes none).
- **CLI commit has no lock.** `commit` is load → gate → commit → rename with no file lock or compare (`main.rs:52-57`), so two concurrent processes can lose a write. By inspection only; not reproduced.
- **Leftover code.** `main.rs:77` `let _ = Path::new(".")` is dead; `View::AllClaims` is a leftover alias.

---

## Things I tried that held

- **Baseline:** `cargo test --release` gives 22 + 16 + 10 + 20 passing; `spec-check` reports 43 nodes, 152 laws, 18 holes, 68 tests found, 45 P1 rows, K1–K9 hold.
- **Gate fuzz (probe `fuzz 800`):** 800 sequences × 25 steps, three writers including the base owner, random valid intervals, supersedes with intervals different from the target's (properties, `@rel` re-pointing, `@labels`), retracts and relationship re-assertion. Verdicts were 4,985 ADMIT, 7,361 ADMIT-SUPERSEDING and 3,729 QUARANTINE; 0 sequences left a conflict in the Accepted view at any breakpoint. Per-cell judging, back-dating and supersede/retract timing are sound within this operation set.
- **Solver (probe `fills`):** 4,000 random blocks (trees and cyclic, gains in {±1, 2, 0.5, −3, 0.25, 7}, mixed row orientation, random pinned sets). The gradient at every free coordinate was ≤ 3e-16 relative on the tree route and ≤ 1e-10 on the CG route; recorded values were returned bit for bit; h1 = rows − n + h0; none went over budget.
- **Cross-agent ops:** cross-agent retract and supersede are inert and Q4. Mixed-agent deltas are refused. Forged id, tx and quarantined fields in a delta are ignored.
- **Write skew on plain values and new rule-bearing relationships:** refused as Stale in both orders, as is re-use of a certificate.
- **CLI input handling:** malformed input (NaN, 1e999, string for `vf`, empty agent or source, unknown target) is refused by name with exit 3. Unicode ids and ids containing `.` or `#`, `vf = i64::MIN`, a 1e308 value (Q5) and empty logs (audit, recall, gate) all behave.
- **Exact ω route:** correct at 1,000–4,096 recorded values (20–285 ms).
- **Ledger coverage as declared:** 40 of 45 P1 rows cite at least one tested law; 5 are openly target or hole only.

## Notes for the caller

- The worktree shows ` M .gitignore` and `?? neo4j/explainer/v2.template.html`. Neither is mine; the second appeared during the review. I wrote only under `/tmp/eval-v2/`.
- Unverified suspicions: the CLI lost-update race (P3, by inspection), and u32 counter wrap after 2³² appends at one wall time.

---

## Builder's response (2026-12-05)

Each finding is fixed in code and pinned by a test in `rust/sheaf-chrono/tests/review_v2.rs` (the reviewer's reproduction,
asserting what the spec promises), or declared. The reviewer's probes are kept in `review-probes/`; after the fixes
`resend`, `relnode`, `merge`, `q6` and `cas` all end with the Accepted view clean, and `fuzz` reports 0 of 300 sequences
with a conflict (1,940 ADMIT, 2,698 ADMIT-SUPERSEDING, 1,404 QUARANTINE).

| Finding | Outcome | Where |
|---|---|---|
| P1-1 re-sent accepted fact | fixed: accepted facts of Δ are no-ops and stay in the base; held ones are judged and listed in `held` | gate.rs; GAMMA-BASIS amended |
| P1-2 `@labels` on a relationship id | fixed: node/relationship kind contest on `@kind`, incumbent kept, Q3 | view.rs; MAT-STRUCT, G-NOERASE (e) |
| P1-3 CAS through a shadowed `@rel` | fixed: the region holds every relationship claim of any type and validity touching it | gate.rs; GAMMA-CAS |
| P1-4 Q6 evasion | fixed: a split or removed conflict is re-judged on its old structure with the new evidence and must be within budget | gate.rs; GAMMA-ERASE |
| P1-5 credit through a merge | fixed: after-blocks are judged pair by pair (within each predecessor, and across) | engine::omega_split, gate.rs; GAMMA-JUDGE |
| P1-6 ω underflow | fixed: pair terms in log space; schema gains bounded to [1e-100, 1e100] | engine::pair_term, sheaf-graph schema.rs; OBS-PAIR |
| P2-1 stuck quarantined fact | fixed as a label: `STILL HELD`, never a silent ADMIT; release stays a supersede/retract by the author | gate::decision |
| P2-2 piggybacked unjudged keys | fixed: `PARTLY-CHECKED: n key(s)` | gate::decision; GAMMA-COVER |
| P2-3 recall, two coordinates on one property | fixed: every coordinate read, the worst block speaks | recall.rs |
| P2-4 cache key collision | fixed: length-prefixed canonical bytes; control characters refused | engine.rs, fact.rs; ENG-KEY |
| P2-5 scaling | partly fixed: log indexed by id; stage, overlap and judged-key checks indexed; region follows rule-bearing types only; recall reads the subject's region; block keying in parallel. Gate 0.4 → 0.2–0.35 s, recall 2.5 s → 0.1 s on multi-block graphs. Still O(component) per call and O(log) to find the region | HOLE-COMPILE rewritten with the numbers |
| P2-6 over-budget energy and flags | fixed | engine.rs; P3 |
| P2-7 log loading trusts the file | fixed: stamp, well-formedness, content id and one-stamp-per-id checked; CLI exits 3 | fact.rs; LOG-CANON |
| P2-8 spec/test mismatches | fixed: LIFE-SWEEP (sorted, merged, status); GAMMA-JUDGE wording and module doc; T3 now replays every permutation with duplicates and compares as_of, audit and recall at three V; T4 compares recall and asserts its count; AS-GRID asserts its count; T1 (b) checks inclusion; SOL-HOL puts two recorded values 2^20000 apart; GAMMA-CLOSED samples re-sends, relabelled relationship ids, interval-changing supersedes and the base owner; IF-JUDGE-CERT amended for Q4. Not fixed: 29 tier-P laws are stated properties with no test of their own, and K8 counts P as executed | spec_time.rs, spec_gate.rs, spec.json |
| P2-9 echo-freeze | declared in HOLE-RESOLVE (needs RS1 authority) | spec.json |
| P3 nits | fixed: NaN-safe decode, supersede undone by its retraction, numbers equal by value, empty-log basis, HLC counter overflow, Q2 no longer blocks an unrelated property write, QUARANTINE lists no displaced ids, CLI commit lock, dead code. Declared: ternary-route tie-break, public append/certificate (new HOLE-API) | various |

One further fix came out of re-running the `q6` probe: a quarantined retraction of a node's labels still took effect
in the Claims view, so recall read `clean` for a value whose block is in conflict. A quarantined retract or supersede
now withdraws nothing in either view (AS-VIEW amended).
