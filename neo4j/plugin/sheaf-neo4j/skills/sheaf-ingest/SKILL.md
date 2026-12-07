---
name: sheaf-ingest
description: Turns tables (CSV/JSON) and free text into attributed sheaf-chrono fact deltas — writes the sheaf-mapping/v1 file, extracts sheaf-triple/v1 lines with exact character spans from a document, and runs `sheaf-chrono ingest table|triples` so the delta can then go through the gate. Use when the user says "load this CSV/JSON into the memory", "extract facts from this memo", "write a mapping for this table", or "why was this row/triple rejected".
---

# sheaf-ingest

CLI skill. Instantiated from `method/META-PROMPT.md` with area = ingest, verbs = ingest table,
ingest triples; formats F2, F3, F4 from `references/cli.md`. Only the frozen USAGE lines are
documented here.

## When to use

- A table or document must become facts with provenance (`csv:`, `json:` or `text:` sources, F2).
- Not for committing (hand the delta to `sheaf-audit-gate` step 4) or for rendering (`sheaf-overlay`).

## Procedure — tables

1. Write `mapping.json` in `sheaf-mapping/v1` (F4): one entry per table with `file`, `label`,
   `id` column, `props` (`col`, `type` num|str|bool) and `rels`; labels and relation types must
   exist in the schema.
2. Run, then gate the delta:
```bash
sheaf-chrono ingest table orgs.csv mapping.json schema.json --agent A --vf V --out delta.jsonl --rejects r.jsonl
sheaf-chrono gate log.jsonl delta.jsonl schema.json --wall W
```
3. Read `r.jsonl`: each reject carries a reason. Exit 3 means the mapping or input was refused.

## Procedure — text (extraction prompt)

Extract with this prompt, then run `ingest triples`:

```text
Read DOC (path: <doc-path>). Emit one JSON object per line, format sheaf-triple/v1:
{"s","s_label","p","o","o_label"?,"span":{"doc","start","end"},"quote","extractor","confidence"}
Rules: s_label/o_label are schema labels; p is a key of mapping.predicates.
Include o_label only for a relation triple; omit it for a property (o is then the value).
span.start/end are character offsets (not bytes) into DOC, end exclusive; quote is exactly
DOC[start..end], copied character for character. No span you cannot quote exactly: emit nothing.
extractor = your model name; confidence in [0,1]. No prose, only lines.
```

```bash
sheaf-chrono ingest triples triples.jsonl mapping.json schema.json --doc memo.txt --agent A --vf V --out delta.jsonl --rejects r.jsonl
```

Offsets: never count characters by eye. Copy the quote verbatim, then compute `start` by a
mechanical search for that exact string in the document (counting Unicode characters, not bytes)
and `end = start + length of quote`; if the quote occurs more than once, use the occurrence the
claim comes from, and if it cannot be found exactly, drop the triple.

A triple whose `quote` differs from the document at its span, or whose `p` is not in
`mapping.predicates`, is rejected with a reason. Accepted facts carry
`text:<doc>#char=<start>-<end>;sha=<12 hex>` as their source.

## Refusal

- Never write facts straight into a log; output is a delta that must pass `gate`/`commit`.
- Never invent spans or paraphrase quotes; a span that cannot be quoted exactly is dropped.
- Never use a flag absent from the two USAGE lines above; there is no schema inference.
