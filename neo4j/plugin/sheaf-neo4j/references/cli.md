# sheaf-chrono CLI — frozen reference

## USAGE (verbatim from the USAGE constant in the sheaf-chrono source, main.rs)

```text
sheaf-chrono — bitemporal, parallel memory core
  import  <graph.jsonl> --agent A --wall W --vf V --out log.jsonl     snapshot → attributed facts (new log)
  audit   <log.jsonl> <schema.json> --v V [--view all]              audit the as-of view at valid instant V (latest tx)
  gate    <log.jsonl> <delta.jsonl> <schema.json> --wall W [--agent A --vf V] [--out cert.json]
  commit  <log.jsonl> <delta.jsonl> <schema.json> --wall W [--agent A --vf V]   gate + CAS append under a lock file
          a delta is fact lines, or graph lines (Neo4j export / CDC: type node or relationship) attributed to --agent
  recall  <log.jsonl> <schema.json> <subject> <attr> --v V
  overlay <log.jsonl> <schema.json> [--v V | --sweep] --out overlay.json [--cypher out.cypher] [--html out.html]
  ingest  table   <data.csv|data.json> <mapping.json> <schema.json> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]
  ingest  triples <triples.jsonl> <mapping.json> <schema.json> --doc <text> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]
  spec-check <spec.json> <ledger.jsonl> <tests-dir> <sheaf-core-dir>
```

Exit codes (F6): `0` ok / ADMIT · `2` conflicts / QUARANTINE · `3` invalid input · `1` usage.

## Wire formats F2–F6 (verbatim from the lane contract, section 1.2)

- F2 source grammar (`Fact.source`), the single carrier of provenance:
  - `cdc:<path>` (existing)
  - `csv:<path>#row=<n>;col=<name>` (row 1 = first data row)
  - `json:<path>#<json-pointer>`
  - `text:<doc-path>#char=<start>-<end>;sha=<first 12 hex of sha256 of the quoted span>`
- F3 `sheaf-triple/v1` line (input to B, emitted by C's extraction skill): `{"s","s_label","p","o","o_label"?,"span":{"doc","start","end"},"quote","extractor","confidence"}`. `o_label` present → relation triple; absent → property triple (`p` = prop, `o` = value).
- F4 `sheaf-mapping/v1` (B owns the type; C documents it): `{"format","tables":[{"file","label","id":"<col>|template","props":{"<prop>":{"col","type":"num|str|bool"}},"rels":[{"type","end_label","end_id":"<col>"}]}],"predicates":{"<p>":{"prop"|"rel"}}}`.
- F5 `sheaf-overlay/v1` (A owns; C documents): `{"format","schema_digest","log_digest","instants":[V…],"frames":[{"v","graph":{"nodes","rels"},"audit":<AuditV2 verbatim>}],"claims":[Claim + subject, attr, vf, vt]}`. `audit` is embedded untransformed.
- F6 exit codes as `main.rs` header: 0 ok/ADMIT · 2 conflicts/QUARANTINE · 3 invalid input · 1 usage.
