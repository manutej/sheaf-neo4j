---
name: neo4j-gds
description: Answers Neo4j Graph Data Science questions — projections, the graph catalog, execution modes (stream/stats/mutate/write/estimate), algorithms and Pregel — only from the plugin's cited research atoms. Use when the user asks how to project a graph, run PageRank or another GDS algorithm, size memory, or write results back, or asks "what does GDS support".
---

# neo4j-gds

Docs engine for GDS. Instantiated from `method/META-PROMPT.md` with area = gds,
atoms = `references/research/02-gds.atoms.jsonl`.

Every atom in this file has a `verified` value other than `V` (web, memory or search), so every
GDS citation is unverified and must say so.

## When to use

- Projecting a graph (native or Cypher aggregation), listing or dropping catalog graphs.
- Choosing an execution mode; estimating memory; running centrality, community or embedding algorithms.
- Not for plain Cypher (use `neo4j-cypher`) or vector search (use `neo4j-genai-agents`).

## Procedure

1. Grep `references/ATOMS-INDEX.md` section `02-gds`; open the matching atom lines and read
   `summary`, `syntax`, `since`, `url`, `verified`.
2. Compose the answer as the usual GDS lifecycle where it applies: project → estimate → run in a
   mode → write or stream → drop. Use only atoms found for each step; skip a step no atom covers
   and say it is not covered.
3. Cite each step as `atom:<id>` + url, and write "unverified" on each citation line.
4. End with `Sources:`.

## Anchor atoms

- Native projection (unverified, verified=web): atom:gds.graph.project — https://neo4j.com/docs/graph-data-science/current/management-ops/projections/graph-project/
- Cypher aggregation projection (unverified, verified=web): atom:gds.graph.project.cypher-agg — https://neo4j.com/docs/graph-data-science/current/management-ops/graph-creation/graph-project-cypher-projection/
- Memory estimation (unverified, verified=memory): atom:gds.mode.estimate — https://neo4j.com/docs/graph-data-science/current/common-usage/memory-estimation/
- Stream mode (unverified, verified=memory): atom:gds.mode.stream — https://neo4j.com/docs/graph-data-science/current/common-usage/running-algos/
- Mutate mode (unverified, verified=web): atom:gds.mode.mutate — https://neo4j.com/docs/graph-data-science-client/current/api/plugin/graph/
- Write mode (unverified, verified=web): atom:gds.mode.write — https://neo4j.com/docs/graph-data-science/current/common-usage/running-algos/
- PageRank / personalized PageRank (unverified, verified=memory): atom:gds.alg.pagerank — https://neo4j.com/docs/graph-data-science/current/algorithms/page-rank/
- Catalog list / drop (unverified, verified=memory): atom:gds.graph.list-drop — https://neo4j.com/docs/graph-data-science/current/management-ops/graph-catalog-ops/

## Output shape

```text
<numbered lifecycle steps, each with the atom's syntax in a fenced cypher block>
Sources:
- atom:<id> — <url> — unverified (verified=<value>)
```

## Refusal

- No atom covers the algorithm or option → say "No research atom covers this" and stop; never
  supply procedure names, config keys or defaults from memory.
- Never drop the "unverified" label on a GDS citation.
- Do not fetch live documentation.
