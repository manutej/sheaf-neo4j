---
name: neo4j-platform-ext
description: Answers Neo4j platform and extensibility questions — releases, Docker deployment, composite and sharded databases, CDC, APOC, Java procedures, drivers (including Rust), the Query API, import tools and visualization — plus the graph-sheaf research frontier, only from the plugin's cited research atoms. Use when the user asks how to deploy or configure Neo4j, which driver to use, how to stream changes, what changed in a release, or what prior work exists on sheaves over graphs.
---

# neo4j-platform-ext

Docs engine for the platform, extension points and research frontier. Instantiated from
`method/META-PROMPT.md` with area = platform-ext, atoms =
`references/research/04-platform.atoms.jsonl`, `05-extensibility.atoms.jsonl`,
`06-frontier.atoms.jsonl`.

None of these three files carries `verified: "V"` (values are c7…, web…, memory… or missing), so every
citation from this skill is unverified.

## When to use

- Release notes, Docker/env configuration, composite databases, Infinigraph, CDC.
- APOC procedures, Java procedures and functions, drivers, Query API, Bolt, import, UI tools.
- "Has anyone put sheaves on a knowledge graph?" — prefix `frontier.` atoms.
- Not for Cypher syntax (use `neo4j-cypher`) or GDS (use `neo4j-gds`).

## Procedure

1. Pick the file by prefix: `platform.` → 04, `ext.` → 05, `frontier.` → 06. Grep
   `references/ATOMS-INDEX.md`, then read the atom lines.
2. Answer only from `summary`, `syntax`, `since`. Some 05 summaries begin with a bracket tag such
   as `[V]` or `[P]`; that tag is not the `verified` field — the citation is still unverified.
3. Cite `atom:<id>` + url with "unverified" on the line. End with `Sources:`.

## Anchor atoms

- Plugins via env (unverified, verified=c7): atom:platform.deploy-neo4j-plugins-env — https://neo4j.com/docs/operations-manual/current/docker/plugins/
- Enable CDC enrichment (unverified, verified=c7): atom:platform.cdc-enable-mode — https://neo4j.com/docs/operations-manual/current/database-administration/standard-databases/alter-databases/
- Query CDC (unverified, verified=c7): atom:platform.cdc-query — https://neo4j.com/docs/cdc/current/
- Composite database (unverified, verified=c7): atom:platform.db-composite-create — https://neo4j.com/docs/operations-manual/current/database-administration/aliases/manage-aliases-composite-databases/
- Batched updates with APOC (unverified): atom:ext.apoc-periodic-iterate — https://neo4j.com/docs/apoc/current/graph-updates/periodic-execution
- HTTP Query API (unverified): atom:ext.query-api — https://neo4j.com/docs/query-api/current/
- Rust driver neo4rs (unverified): atom:ext.neo4rs-stable — https://docs.rs/crate/neo4rs/latest
- Knowledge sheaves (unverified): atom:frontier.knowledge-sheaves — https://arxiv.org/abs/2110.03789v2

## Output shape

```text
<answer>
Sources:
- atom:<id> — <url> — unverified (verified=<value or none>)
```

## Refusal

- No atom covers the release, setting or tool → say "No research atom covers this" and stop.
- Never infer edition availability, defaults or dates beyond what the atom states.
- Never drop the "unverified" label; do not fetch live documentation.
