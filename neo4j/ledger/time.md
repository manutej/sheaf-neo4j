# Seat TIME — temporal semantics for agent context memory

28 rows in `time.jsonl` (13 P1, 13 P2, 2 P3; 12 defects, 6 gaps, 8 laws, 2 opportunities). Every defect row has a
probe in `/home/claude/ledger-probes/time/run.sh` (output in `run.out`) run against the release binary, or a
file:line. No repo file was edited.

## Verdict

The system audits one snapshot and gates one overwrite. It has no valid time, no transaction time, no author and
no delete. Once facts change over time, the gate gives wrong answers in both directions: it rejects true updates
and admits real contradictions.

## Top 5 findings

1. **A knowledge update is judged a contradiction (TIME-01, P1).** Raising org-1's revenue from 480,000 to 520,000
   for 2026 is REJECTed, because the application and a memory still hold last year's figure. Two values true at
   different times are compared as if simultaneous.
2. **An update is a silent retraction, and erasing evidence passes the gate (TIME-02, TIME-06, P1).** `Graph::merge`
   replaces a node wholesale. Re-sending dec-8 without its risk fields is ADMITted and energy falls from 0.6902 to
   0.6677. A line with `"op":"d"` is read as "replace with an empty node" and also ADMITted.
3. **The gate has no basis (TIME-04, TIME-05, P1).** Fed post-commit CDC, where the base already holds the change,
   the fixture's bad delta is ADMITted. Two agents gated against the same base are each ADMITted and together
   commit a contradiction with discord 0.16.
4. **Arrival order is the only order (TIME-03, TIME-12, P1/P2).** A late-arriving 2025 value overwrites the 2026
   value and becomes current. A batch with two events for one element is refused as a duplicate id.
5. **Contradictions have no history (TIME-07, TIME-08, TIME-09, P2).** Closing a stale memory's validity and adding
   its successor leaves the flag in place (4 flags before, 4 after). Writeback supersession is keyed on a run id
   that changes with the graph, so the earlier run's obstructions are never closed. No record carries a time.

## What the system must be able to answer

| Question | Needs |
|---|---|
| What was true at valid time V, as known at tx T? | `as_of(log, V, T)` (TIME-20) |
| What did agent A believe at T about V? | provenance on every fact (TIME-14) plus T4 (TIME-23) |
| When did this contradiction begin and end? | obstruction lifetime over the (valid, tx) grid (TIME-25) |
| Did the world change, were we wrong, or do we no longer claim it? | supersede / correct / retract kept apart (TIME-24) |
| A fact about 2025 arrived today. What changes? | interval splitting (TIME-21), gate on past cells (TIME-26) |
| Two agents' clocks disagree. Which write is later? | hybrid logical clock stamps (TIME-16) |
| Erase this subject from an append-only log | forgettable payload plus tombstone (TIME-15) |

## Recommended design move

Make the append-only **fact log** the input object and the property graph a derived snapshot.

```
Fact = (fid, subject, property, value, valid [vf, vt), tx = HLC(l, c, agent), agent, source,
        op ∈ {assert, supersede(fid), correct(fid), retract(fid), erase(fid)})

as_of : Log × V × T → PropertyGraph        -- then compile / fill / analyze / localize run unchanged
```

- The bitemporal plane is a finite grid of cells cut at the log's breakpoints. Each cell has one snapshot.
- Laws T1 and T2 make every snapshot a single-valued property graph per agent, so the existing 56-test runtime
  applies to it as is. Time is an argument of the audit, never a clock read, so G1 survives.
- Cells are independent. The sweep over them runs in parallel, and only the components touched at a breakpoint
  need re-solving. That is the route to scaling with compute and it shrinks HOLE-N10's cubic cost.
- Frontier step (TIME-27): put valid time into the sheaf's base space. A supersession then appears as discord on
  one temporal restriction row at the change point — a certified residual, where Zep/Graphiti use an LLM's
  judgement to set `invalid_at`.

## Laws for the v2 ontology

**Global**
- T0 append-only: no operation rewrites an earlier log entry; `tx_to` is derived. (TIME-19)
- T1 as-of is a monotone, idempotent restriction; snapshots are piecewise constant on the grid. (TIME-20)
- T3 replay determinism: snapshots and reports are invariant under reordering, batching and duplication. (TIME-22)
- TK1–TK3 clocks: tx is an HLC stamp; read-then-write implies tx order; far-ahead stamps are refused; valid time
  is a claim, never an ordering. (TIME-16)
- TP1–TP2 provenance: every fact has an agent and a source; derived facts are never inputs to the audit that
  derived them. (TIME-13, TIME-14)
- TX1–TX3 erasure: payload removed at every (v, t), tombstone kept, derived records marked and scrubbed. (TIME-15)

**Interface**
- T4 `as_of → audit`: `audit(L, v, t)` is unchanged by any fact with tx > t, byte for byte. (TIME-23)
- TM1 `ingest → gate`: a delta is a list of per-property operations; it changes only what it names. (TIME-02)
- TG3/TG5 `gate → commit`: a verdict is valid only for its basis; commit re-gates if the read set moved. (TIME-04, 05)

**Local**
- T2 (log) interval non-overlap per (subject, property, agent) at every tx; late facts split intervals. (TIME-21)
- T5a–e (ops) supersede, correct and retract have distinct as-of tables; an obstruction's history is immutable. (TIME-24)
- TV1 / TC1 (compile) rows only between facts with overlapping valid intervals; expired facts pin nothing. (TIME-01, 07)
- TF1 (fill) a fill uses only its snapshot's boundary; its valid interval is the intersection of its grounds. (TIME-18)
- T6 (localize) obstruction lifetime = set of cells; sweep equals pointwise audit. (TIME-25)
- Γ1′, Γ2′, Γ5–Γ7 (gate) basis-relative, replay-stable, verdicts logged, past cells gated. (TIME-26)
- TN1–TN4 (ingest) explicit op per line, unknown fields refused, transactions atomic. (TIME-06, TIME-12)
- TE1–TE3 (emit) obstruction identity by witnesses, closed by tx; derived data off user nodes; instant encoder. (TIME-08, 10, 13)

Each law's falsifier is in its ledger row. Suggested tiers: X over logs of at most 5–6 facts on 2 subjects, then
Bend for T1, T2, T3 and T5 on finite logs.

## Sources read this session

- Zep paper: https://arxiv.org/html/2501.13956v1 · Graphiti temporal model: https://mintlify.com/getzep/graphiti/concepts/temporal-model
- XTDB time: https://docs.xtdb.com/about/time-in-xtdb · XTDB transactions (ERASE, ASSERT, system-time override): https://docs.xtdb.com/reference/main/sql/txs
- Datomic filters: https://docs.datomic.com/reference/filters.html · Datomic excision: https://blog.datomic.com/2013/05/excision.html
- SQL:2011: https://en.wikipedia.org/wiki/SQL:2011
- Neo4j CDC event format: https://neo4j.com/docs/cdc/current/procedures/output-schema/
- Hybrid logical clocks: https://www.cse.buffalo.edu//~demirbas/publications/hlc.pdf
- Crypto-shredding: https://verraes.net/2019/05/eventsourcing-patterns-throw-away-the-key/
- LongMemEval: https://arxiv.org/html/2410.10813v2 · LoCoMo: https://arxiv.org/html/2402.17753v1
- TSM: https://arxiv.org/html/2601.07468v1 · SodaMem: https://arxiv.org/pdf/2608.08055 · Hindsight: https://arxiv.org/pdf/2512.12818

## Limits of this seat's work

- Nothing ran against a live Neo4j. TIME-08's "5 open obstructions" is a reading of two generated writeback files.
- No CRDT source was fetched; T3's semilattice wording is from background knowledge.
- Benchmark numbers in TIME-28 are author-reported and were not run under one harness.
- The proposed laws are specified with falsifiers but not implemented or proved. No reference model was built.
