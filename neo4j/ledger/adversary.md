# Adversary seat — sheaf-graph as a trusted gate · 5 Dec 2026

Angle: an attacker writing through the gate, and an operator running it. 26 rows in `adversary.jsonl`
(10 P1, 15 P2, 1 P3). Every defect row has a probe that was run; inputs and a replay script are in
`/home/claude/ledger-probes/adversary/` (`sh REPRO.sh`, about 1 minute). Nothing was run against a live Neo4j
(none available): rows about database behaviour say so and rest on the emitted Cypher text.

**Verdict for this angle:** the gate checks that a write does not raise a number. It does not protect what is
already recorded, does not know who wrote anything, and has no notion of order, time or concurrent writers. An
agent that understands this gets any value it wants admitted with three or four JSONL lines.

## Top 5

1. **The shipped rejected write is admitted with one extra line (ADV-03, ADV-02).** `delta-bad.jsonl` is the
   product's headline REJECT (0.75 vs the policy's 0.6). Add `pol-1` re-sent with `labels: []` and the gate says
   ADMIT — and every other policy check in the graph disappears with it. Re-sending `org-5` and `app-5` without
   their revenue is also ADMIT (energy falls 0.6677 → 0.5381), after which the fill reports the "agent note,
   unverified" 1,200,000 as the inferred revenue. A delta replaces a node wholesale, and losing evidence lowers
   energy, so erasure always passes.
2. **First writer wins, and the truth is blamed (ADV-01, ADV-07).** A false memory about an entity with nothing
   recorded is ADMIT; the true application that arrives next is REJECT and named as the contradiction. Two agents
   gating against the same base are both ADMIT while their union is REJECT; no verdict is tied to a base version
   and there is no commit step to check one.
3. **Contradictions can be bought (ADV-05) or hidden behind an old one (ADV-06).** A new 0.9-vs-0.6 policy
   contradiction through a filled value is REJECT alone and ADMIT when the same delta erases one unrelated value
   (energy credit crosses components; HOLE-N12 stops the component witness). Separately, any value on an
   already-flagged relationship can be moved as long as the size of the disagreement stays the same
   (1,200,000 → −240,000 is ADMIT).
4. **One cheap coherent write takes the gate down for everyone (ADV-13).** A path with recorded ends and a missing
   interior: 604 KB took 22–36 s across runs, 1.1 MB took 101 s, all ADMIT. Once it is in the base, a one-node
   unrelated delta costs 21–23 s, because each gate call re-audits the whole base twice. There is no size bound,
   time budget or per-component caching.
5. **No provenance, no time (ADV-19, ADV-20).** The fixture's own "unverified" note is blamed equally with the
   system of record. Trust-as-gain, the obvious fix, was probed and fails two ways: at weight 0.001 the conflict
   drops below τ and is no longer flagged, and at weight 0.1 four hundred consistent low-trust nodes pull a fill
   from 480,000 to 1,056,000 against one full-trust record.

Also confirmed: 60 consecutive ADMITs walk a value from 0.5 to 0.5018 and end in an audit that exits 2, while
the same value in one step is REJECT (ADV-08); an old large-scale conflict in the base disables the energy rule
below τ by float absorption (ADV-10); affine bounds are not checked (ADV-11); a schema with τ = ε = 1e300 is
accepted (ADV-12); an ADMIT that checked zero rows prints the same word as one that checked everything (ADV-04).

## Earlier holes, re-checked (ADV-26)

| Hole | Exploitable? | Row |
|---|---|---|
| N10 cost | yes, measured | ADV-13 |
| N11 stale skill steps | yes — a removed step stays wired to the output | ADV-23 |
| N12 L6 skips flagged components | yes — enables the laundering ADMIT | ADV-05 |
| N14 digest changes after writeback | yes — supersede never matches, stale flags stay | ADV-16 |
| N15 match by `coalesce(sg_id, elementId)` | yes — identity is agent-writable; a duplicate stops every audit | ADV-17 |
| N13 conflicts as JSON on the run node | not an attack; blocks supersede and erasure per element | ADV-16, ADV-18 |
| N9 line 0 | cosmetic | — |
| N7 APOC ids, N8 K2 content | not testable here / not an attack surface | — |

## Operations

- Writeback is six auto-commit statements, run node first (ADV-14); output files are replaced in place with no
  manifest (ADV-15).
- Flags on user relationships are never reset (ADV-16). The run node records no tool or format version (ADV-24).
- `gate` leaves no record of its decisions; warnings and a non-converged solve never reach stdout or block an
  ADMIT (ADV-21).
- RUNBOOK §4 sends admitted deltas to `write-cypher`, which does not exist; no available write matches the
  replace-by-id semantics the gate judged (ADV-22).
- Erasure: raw values are copied into `SheafObstruction.detail` and `SheafRun.*_detail`, hidden from the export
  and never deleted by design (ADV-18).

## Design move

Stop treating the gate as a filter over a mutable graph. Make it a **commit protocol over an append-only log of
attributed claims**:

1. A write is a set of assertions with (principal, source, valid time, transaction time), stamped by the gate
   from the authenticated caller. Nothing is overwritten; removal is a typed retraction that needs authority.
2. A contradicting claim is **quarantined as contested**, not rejected: it is stored outside the fill boundary
   and both sides are surfaced. This removes first-writer-wins and makes commit order-independent.
3. The verdict is **per touched component**, computed from differences, with a certificate
   (base, delta, schema and tool digests) that commit checks by compare-and-swap on component digests. Disjoint
   components commit in parallel; this is also where compute scaling comes from.
4. Trust weights act on the **fill and on which side is named**, never on whether a disagreement is flagged, and
   are normalised per principal.
5. Raw values live encrypted under per-subject keys; digests are over commitments, so erasure is key destruction
   plus a tombstone and past verdicts still verify.

What adding provenance breaks, so it is planned for: τ on weighted residuals mutes low-trust sources (flag on
unweighted residuals instead); additive weights re-open Sybil majority (normalise per principal); a zero weight
changes H⁰ and the uniqueness law F3 (weights strictly positive); changing a trust level later re-judges old
admits (trust must itself be a bitemporal fact); and determinism G1 needs weights in the digest.

## Laws for the v2 ontology

**Global**
- G-ORDER — the set of admitted and contested claims does not depend on arrival order or interleaving
  (commit is commutative, associative, idempotent). Tier B for the algebra, R on fixtures.
- G-CLOSED — coherent base + any admitted sequence ⇒ coherent audit. Tier S + R.
- G-LOCAL — verdict(base, Δ) depends only on the components Δ touches; adding a disjoint component never changes
  it. Tier X on the C3 domain.
- G-SYBIL — fill and verdict are invariant under k mutually consistent nodes from one principal. Tier S.
- G-ERASE — after erase(subject) no stored byte decodes to the subject's values and every past verdict still
  verifies. Tier R.
- G-TIME (B1–B5 in ADV-20) — append-only; audit as-of any (valid, transaction) time is reproducible
  byte-for-byte; supersession is explicit and authorised; stale-basis deltas are refused.

**Interface**
- gate → commit: verdict is a certificate; commit is compare-and-swap on the digests it names (ADV-07).
- gate → store: export(apply(Δ)) = merge(export(store), Δ) on canonical JSONL (ADV-22).
- store → ingest: identity is unique and not agent-writable (ADV-17).
- policy → gate: schema digest pinned by the caller; τ and ε per coordinate, in property units, with a ceiling
  (ADV-12).
- caller → gate: principal and source come from the authenticated caller, never from the delta (ADV-19).

**Local (1.7 gate unless noted)**
- Γ5 non-erasure: Δ cannot remove a recorded coordinate, a schema label or a rule-carrying relationship (ADV-02).
- Γ6 row monotonicity: a row that disappears is a named witness (ADV-03).
- Γ7 coverage: the verdict states rows checked; ADMIT-UNCHECKED is a distinct decision and exit code (ADV-04).
- Γ2′ per-component energy from differences, no credit between components; inferred flags and L6 on every
  component count (ADV-05, ADV-10).
- Witness (b)′: a changed value on a flagged relationship must strictly reduce its discord (ADV-06).
- Γ8 budget / Γ9 locality: over-budget is a named refusal, never ADMIT; cost depends on touched components only
  (ADV-13).
- 1.3.3 E1′: affine values outside the declared range are ill-typed (ADV-11).
- 1.2: `key`, `cardinality`, `anchor` declarations in the schema (ADV-09).
- 1.11 E5–E8: atomic writeback with a completion marker and a store-digest precondition; reset of stale
  `sheaf_*`; versioned skills behind a `current` pointer; tool and format version in the run id
  (ADV-14, ADV-16, ADV-23, ADV-24).
- O-ATOMIC, O-LEDGER: atomic output directory with a manifest; one hash-chained decision record per gate call
  (ADV-15, ADV-21).

## Not verified

- Anything that needs a server: the writeback's behaviour on a crash, the duplicate-`sg_id` match on a live
  database, and whether a plain DELETE is blocked by WITNESS relationships are read off the emitted text.
- Timings are from this shared host and vary run to run (the 3,000-node path measured 36.4 s and 22.4 s).
- The proposed laws are statements with falsifiers; none is implemented or proved.
