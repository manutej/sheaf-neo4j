---
name: sheaf-audit-gate
description: Walks the user through the sheaf-chrono memory core on the loan fixture — import a Neo4j graph export into an attributed log, audit it at a valid instant, gate a delta, commit it (clean facts admitted, contradictions quarantined but kept), and recall one value with provenance. Use when the user says "audit my graph", "will this delta be accepted", "gate/commit this change", "why was this quarantined", "what was the value of X as of V", or wants a tour of sheaf-chrono.
---

# sheaf-audit-gate

CLI skill. Instantiated from `method/META-PROMPT.md` with area = audit-gate,
verbs = import, audit, gate, commit, recall. Every command below is a USAGE line from
`references/cli.md` with placeholders bound; exit codes follow F6.

## When to use

- First contact with sheaf-chrono, or any question about admit / quarantine decisions.
- Not for loading CSV/JSON/text (use `sheaf-ingest`) or drawing the result (use `sheaf-overlay`).

## Procedure (loan fixture)

Ask the user to set `LOAN` to the directory that holds the loan fixture (`graph.jsonl`,
`schema.json`, `delta-bad.jsonl`, `delta-fix.jsonl`). Run from a scratch directory.

1. Import the snapshot as agent `loader`, valid from 0 — expect exit 0 and "123 facts":
```bash
sheaf-chrono import $LOAN/graph.jsonl --agent loader --wall 1 --vf 0 --out log.jsonl
```
2. Audit the as-of view at V = 10 — expect exit 2: the fixture is seeded with disagreeing
   decisions, so the verdict is `conflicts`. Add `--view all` to include quarantined claims:
```bash
sheaf-chrono audit log.jsonl $LOAN/schema.json --v 10
sheaf-chrono audit log.jsonl $LOAN/schema.json --v 10 --view all
```
3. Dry-run the bad delta through the gate — expect exit 2 and `QUARANTINE` with the block, ω and
   witness pair named; `--out` saves the certificate:
```bash
sheaf-chrono gate log.jsonl $LOAN/delta-bad.jsonl $LOAN/schema.json --wall 2 --agent loader --vf 5 --out cert.json
```
4. Commit it anyway — expect exit 2: the facts are appended as quarantined (kept and reported,
   not in the accepted view). Nothing is dropped:
```bash
sheaf-chrono commit log.jsonl $LOAN/delta-bad.jsonl $LOAN/schema.json --wall 2 --agent loader --vf 5
```
5. Commit the fix — expect exit 0 and `ADMIT-SUPERSEDING`:
```bash
sheaf-chrono commit log.jsonl $LOAN/delta-fix.jsonl $LOAN/schema.json --wall 3 --agent loader --vf 6
```
6. Recall one value with its claims and provenance — expect exit 0, `org-1.annual_revenue = 480000`:
```bash
sheaf-chrono recall log.jsonl $LOAN/schema.json org-1 annual_revenue --v 10
```

## Reading the output

- Exit codes (F6): 0 ok/ADMIT · 2 conflicts/QUARANTINE · 3 invalid input · 1 usage.
- A quarantine line names the valid interval, the block id, ω, and the witness pair; quote them back.
- Agent matters: the same delta committed as a different agent is judged as a disagreement
  between agents, not a supersession.

## Refusal

- Never edit `log.jsonl` by hand or suggest deleting quarantined facts; the log changes only through `commit`.
- Never use a flag that USAGE does not list for the verb; if asked, show the USAGE line instead.
- Exit codes above were observed on the loan fixture; for other inputs, report the code actually returned.
