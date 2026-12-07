---
name: sheaf-overlay
description: Renders a sheaf-chrono log as a sheaf-overlay/v1 bundle — conflicts with witness pairs, contested and quarantined claims and fills at one valid instant or across every breakpoint — and as an offline single-file viewer and a MERGE-only Cypher writeback of Sheaf* nodes into Neo4j. Use when the user says "show me the conflicts", "visualise the audit", "make the overlay/viewer", "write the audit into Neo4j", or "slide through valid time".
---

# sheaf-overlay

CLI skill. Instantiated from `method/META-PROMPT.md` with area = overlay, verb = overlay,
format F5 from `references/cli.md`. Only the frozen USAGE line is documented here.

## When to use

- After `sheaf-audit-gate` (or `sheaf-ingest` + commit) when the user wants to see the result.
- Not for deciding admit/quarantine (that is `gate`/`commit`).

## Procedure

1. One instant, or every breakpoint of valid time (`--sweep`), with optional viewer and Cypher:
```bash
sheaf-chrono overlay log.jsonl schema.json --v V --out overlay.json
sheaf-chrono overlay log.jsonl schema.json --sweep --out overlay.json --cypher out.cypher --html out.html
```
2. Explain `overlay.json` (F5, `sheaf-overlay/v1`): `instants` are the slider positions; each
   `frames[i]` has the as-of `graph` and the `audit` embedded verbatim; `claims` lists every claim
   with subject, attr, vf, vt — quarantined claims included.
3. Before describing the viewer or Cypher, open the generated files and describe what is
   actually there; the points below are the frozen design, not a guarantee.
   `out.html` opens offline; point the user to the numbered steps on the left rail (blocks,
   conflicts, witness pair, contests, quarantined, fills) and the valid-time slider.
4. `out.cypher` writes only `Sheaf*` labels, `SHEAF_*` relationships and `sheaf_*` properties with
   MERGE; tell the user to run it in their own Neo4j session after reviewing it.

## Reading the result

- Every mark resolves to a fact id with agent and source; quote those when explaining a conflict.
- Exit codes follow F6 (`references/cli.md`); report the code actually returned.

## Refusal

- Never hand-edit `overlay.json` or the `audit` inside it; regenerate from the log instead.
- Never run the Cypher against a database on the user's behalf, and never use flags beyond the USAGE line.
- If the overlay verb reports "not implemented", say so; do not fake a bundle.
