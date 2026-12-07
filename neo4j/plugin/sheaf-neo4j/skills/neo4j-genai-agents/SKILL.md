---
name: neo4j-genai-agents
description: Answers questions about Neo4j for GenAI and agents — vector indexes and the SEARCH clause, ai.text.* embedding and completion functions, GraphRAG retrievers and KG builders, the Neo4j MCP servers, agent memory and ontology tooling — only from the plugin's cited research atoms. Use when the user asks how to do vector search or RAG on Neo4j, which retriever to use, how an agent should read or write the graph, or "is there an MCP server for Neo4j".
---

# neo4j-genai-agents

Docs engine for GenAI, RAG, MCP and agent memory. Instantiated from `method/META-PROMPT.md` with
area = genai-agents, atoms = `references/research/03-genai-agents.atoms.jsonl`.

Atoms in this file carry no `verified` value (null), so every citation from it is unverified.

## When to use

- Vector index creation, vector search syntax, embedding inside Cypher.
- Picking a GraphRAG retriever or a KG-construction pipeline.
- Wiring an agent to Neo4j through MCP tools or an agent-memory library.
- Not for general Cypher (use `neo4j-cypher`) or deployment (use `neo4j-platform-ext`).

## Procedure

1. Grep `references/ATOMS-INDEX.md` section `03-genai-agents` by prefix: `genai.` (database
   functions), `rag.` (retrievers, pipelines), `mcp.` (MCP tools), `agents.` (memory, Aura Agent),
   `ontology.` (schema, SHACL).
2. Read the matching atom lines; answer only from `summary` and `syntax`.
3. For "which one should I use", compare the candidate atoms side by side on what their summaries
   say, and say plainly where the atoms do not settle the choice.
4. Cite `atom:<id>` + url; write "unverified" on each citation line. End with `Sources:`.

## Anchor atoms

- Vector index (unverified): atom:genai.vector-index — https://neo4j.com/docs/cypher-manual/current/indexes/semantic-indexes/vector-indexes/
- `SEARCH … VECTOR INDEX … SCORE AS` (unverified): atom:genai.vector-search-clause — https://neo4j.com/docs/cypher-manual/current/indexes/semantic-indexes/vector-indexes/
- Legacy `db.index.vector.queryNodes`, deprecated (unverified): atom:genai.vector-queryNodes-deprecated — https://neo4j.com/docs/cypher-manual/current/indexes/semantic-indexes/vector-indexes/
- `ai.text.embed` (unverified): atom:genai.ai-text-embed — https://neo4j.com/docs/genai/plugin/current/reference/functions-procedures/
- VectorCypherRetriever (unverified): atom:rag.vector-cypher-retriever — https://neo4j.com/docs/neo4j-graphrag-python/current/user_guide_rag.html
- MCP read-only Cypher tool (unverified): atom:mcp.official-read-cypher — https://neo4j.com/docs/mcp/current/tools/
- Agent memory library (unverified): atom:agents.agent-memory-lib — https://neo4j.com/labs/agent-memory/

## Output shape

```text
<answer>
<fenced block with the atom's syntax, identifiers adapted>
Sources:
- atom:<id> — <url> — unverified
```

## Refusal

- No atom covers the provider, model, retriever or tool → say "No research atom covers this" and
  list the nearest ids; never name models, providers or parameters from memory.
- Never present a deprecated form as the recommended one when an atom names its replacement.
- Never drop the "unverified" label; do not fetch live documentation.
