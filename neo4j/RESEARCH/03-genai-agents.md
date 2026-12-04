# Neo4j GenAI / GraphRAG / Agents / MCP surface: digest (as of 2026-12-04)

Method note. WebFetch worked for blog, PyPI (some), labs and cypher-manual pages, but approval requests timed out for several docs pages. NOT read directly (blocked): neo4j.com/docs/genai/ hub, neo4j.com/docs/neo4j-graphrag-python/current/ (index, user_guide_rag, user_guide_kg_builder, types), neosemantics 5.14 import page, neosemantics 4.3 importing-ontologies, pypi.org/project/neo4j-graphrag, github neo4j-contrib/mcp-neo4j. Context7 supplied excerpts of the graphrag-python user guides (retrievers, SimpleKGPipeline) and mcp-neo4j READMEs before its monthly quota ran out. Items from those blocked pages come only from Context7 excerpts or search snippets and are flagged "(secondary)". About 38 distinct pages/sources were used.

---

## 1. GenAI in the database

### Vector indexes and SEARCH
- What: HNSW vector index created with `CREATE VECTOR INDEX name IF NOT EXISTS FOR (m:Movie) ON m.embedding OPTIONS {indexConfig: {...}}`. Config keys: `vector.dimensions` (1 to 4096), `vector.similarity_function` (cosine default, or euclidean), `vector.quantization.type` (none, scalar, binary; binary is the default in the 2026.08 docs), `vector.hnsw.m`, `vector.hnsw.ef_construction`, `vector.default_search_expansion_factor`.
- Timeline from the manual: 5.13 GA; 2025.10 native VECTOR property type; 2026.01 multi-label indexes plus extra filter properties and the `SEARCH` clause; 2026.04 `db.index.vector.queryNodes` deprecated; 2026.07 high-fidelity quantized search; 2026.08 binary quantization default.
- Example (mine): `MATCH (c:Chunk) SEARCH c IN (VECTOR INDEX chunkIdx FOR $q LIMIT 5 WHERE c.tenant = $t) SCORE AS s RETURN c, s` (shape follows the manual's SEARCH form; the exact filter syntax should be checked against the manual).
- URL: https://neo4j.com/docs/cypher-manual/current/indexes/semantic-indexes/vector-indexes/
- Note: scores are 0 to 1, approximate search, one vector property per index, one index per label/property pair.

### ai.* Cypher functions (GenAI plugin, Cypher 25)
- What: embedding, completion, chat, structured output, token tools, file and image embedding, called from Cypher. Replaces `genai.vector.encode` family, which is deprecated.
- Surface: `ai.text.embed`, `ai.text.embedBatch`, `ai.text.completion`, `ai.text.structuredCompletion` (JSON-schema constrained map), `ai.text.aggregateCompletion`, `ai.text.aggregateStructuredCompletion`, `ai.text.chat`, `ai.text.tokenCount`, `ai.text.chunkByTokenLimit`, `ai.file.embedBatch`, `ai.image.embed`, `ai.image.embedBatch`, plus a `.providers()` lister for each family.
- Example (mine): `CYPHER 25 MATCH (p:Page) SET p.embedding = ai.text.embed(p.text, 'openai', {model:'text-embedding-3-small', token:$k})`.
- Dates: embedding procedures arrived in 2025.11 (blog 2025-12-22). Providers in the blog example: OpenAI; legacy page mentions Vertex AI and Bedrock.
- URLs: https://neo4j.com/docs/genai/plugin/current/reference/functions-procedures/ ; https://neo4j.com/blog/developer/new-cypher-ai-procedures/

### Neo4j GenAI ecosystem hub (labs)
- Lists: LLM Knowledge Graph Builder, NeoConverse, GenAI Stack, GraphRAG Python, vector search, APOC GenAI procedures, framework pages (LangChain, LangChainJS, LlamaIndex, Spring AI, LangChain4j, Haystack, Semantic Kernel, Genkit, Strands, MS Agent Framework, MCP Toolbox), agent frameworks (LangGraph, OpenAI Agents SDK, AWS Strands, Pydantic AI, Claude Agent SDK, Microsoft Agent Framework, Google ADK, CrewAI, Flue), agent platforms (AWS AgentCore, Azure AI Foundry, Databricks Agent Bricks, Gemini Enterprise, Agentforce, Snowflake Cortex, IBM watsonx, Vercel), and Agent Skills pages.
- URL: https://neo4j.com/labs/genai-ecosystem/

## 2. neo4j-graphrag (Python)
Evidence level: Context7 excerpts of official docs (secondary), and the schema blog. The docs index itself was blocked.

- Retrievers: `VectorRetriever`, `VectorCypherRetriever`, `HybridRetriever`, `HybridCypherRetriever` (vector plus fulltext index, then a retrieval Cypher query that receives `node` and `score`), `Text2CypherRetriever` (LLM writes Cypher, optional `neo4j_schema` and few-shot `examples`, raises `Text2CypherRetrievalError`), `ToolsRetriever` (an LLM selects among retrievers converted by `.convert_to_tool(name, description)`).
- Example (from docs excerpt, abbreviated): `rag = GraphRAG(retriever=ToolsRetriever(driver=d, llm=llm, tools=[vec_tool, cypher_tool]), llm=llm); rag.search(query_text=q, retriever_config={"top_k":5})`.
- `GraphRAG` class: retriever plus LLM, `search()` returns an answer object.
- KG builder: `SimpleKGPipeline(llm, driver, embedder, schema=..., from_file=True, text_splitter, file_loader (pdf/md), kg_writer, on_error="IGNORE"|"RAISE", prompt_template, perform_entity_resolution=True, lexical_graph_config, neo4j_database)`. Entity resolution default merges nodes with same label and name.
- Schema: `schema` is a `GraphSchema`, a dict with `node_types`, `relationship_types`, `patterns` (source, rel, target triples) and `additional_node_types` etc., or the literals `"FREE"` / `"EXTRACTED"`. Property-level `required` flag; a Graph Pruner removes violators and fixes direction against patterns. `SchemaFromTextExtractor` and `SchemaBuilder`; schemas saved as JSON/YAML and reloaded with `GraphSchema.from_file` (blog, v1.8.0, 2025-07-31; the CERN mirror shows 1.14.1 later, exact current version unconfirmed).
- Lexical graph: configurable labels/relationships via `LexicalGraphConfig` (default Chunk, Document, FROM_CHUNK style structure; exact defaults not confirmed here).
- URLs: https://neo4j.com/docs/neo4j-graphrag-python/current/ ; https://neo4j.com/docs/neo4j-graphrag-python/current/user_guide_kg_builder.html ; https://neo4j.com/blog/developer/unleashing-the-power-of-schema/

## 3. LLM Knowledge Graph Builder (labs)
- Turns PDFs, docs, images, web pages, YouTube transcripts into a graph. Lexical part: Document, Chunk, chunk-to-chunk links and SIMILAR (kNN) edges with embeddings in a vector index. Entity part: extracted entities linked back to source chunks. LLMs: OpenAI, Gemini, Llama3, Diffbot, Claude, Qwen. Configurable node and relationship schema, post-extraction cleanup, query via GraphRAG, Vector or Text2Cypher. React plus FastAPI, Cloud Run or docker compose.
- URL: https://neo4j.com/labs/genai-ecosystem/llm-graph-builder/

## 4. MCP servers
### Official neo4j MCP server (PyPI neo4j-mcp-server 2.1.2, 2026-11-23)
- Tools: `get-schema`, `read-cypher` (guarded by EXPLAIN plus query-type classification; docs warn misclassified custom procedures can slip through), `write-cypher` (hidden when `NEO4J_MCP_READ_ONLY=true`), `list-gds-procedures`.
- Env: `NEO4J_MCP_URI`, `_USERNAME`, `_PASSWORD`, `_DATABASE`. PyPI page shows stdio only. Docs: https://neo4j.com/docs/mcp/current/tools/ ; https://pypi.org/project/neo4j-mcp-server/

### Labs mcp-neo4j family (Context7 plus search snippets, secondary)
- mcp-neo4j-cypher (0.6.0 in README): `get_neo4j_schema`, `read_neo4j_cypher`, `write_neo4j_cypher`, namespaces for multiple databases, `--read-only`, 30 s read timeout.
- mcp-neo4j-memory: `create_entities` (MERGE on `:Memory {name}`, adds dynamic label from type, `observations` list), `create_relations` (MERGE typed edge between existing names), `search_memories` (fulltext), plus read/delete/observation tools. Flat entity and observation model, no schema beyond type string.
- mcp-neo4j-data-modeling: validation of nodes, relationships and whole models (key presence, duplicates, dangling endpoints), Mermaid output, Arrows.app import/export, Cypher ingest code generation (blog 2025-06-25).
- mcp-neo4j-cloud-aura-api: `list_instances`, `list_tenants`, create/manage Aura instances.
- URLs: https://github.com/neo4j-contrib/mcp-neo4j ; https://neo4j.com/blog/developer/neo4j-data-modeling-mcp-server/

## 5. Aura Agent
- GA 2026-02-03. Create an agent from graph schema plus a use-case prompt. Three tool kinds: Cypher Templates (parameterised, fixed queries), Similarity Search (vector), Text2Cypher (fallback). ReAct loop with a reasoning tab. One-click MCP endpoint with OAuth, plus REST endpoint with client-credentials token. Runtime LLM Gemini Flash 2.5 and a fine-tuned text-to-query model per the launch post. Pricing: $0.35 per agent hour for public agents from March 2026.
- URLs: https://neo4j.com/blog/agentic-ai/neo4j-launches-aura-agent/ ; https://neo4j.com/developer/genai-ecosystem/aura-agent-getting-started/

## 6. Agent skills for coding agents
- `neo4j-contrib/neo4j-skills` (blog 2026-04-30, Bratanic): SKILL.md folders teaching Cypher 25, drivers, import, vector/GraphRAG, agent memory, MCP, GDS, GraphQL, Aura CLI. Install `npx skills add neo4j-contrib/neo4j-skills`. Progressive disclosure: description always loaded, body on match, references on demand.
- URL: https://neo4j.com/blog/developer/introducing-neo4j-agent-skills/

## 7. Agent memory (neo4j-labs/agent-memory)
- Python `neo4j-agent-memory` 0.8.0 (2026-10-22); TS SDK `@neo4j-labs/agent-memory`; hosted backend "NAMS"; MCP server (core profile 6 tools, extended 16, 20 on NAMS). Beta, Labs, Apache 2.0, needs Neo4j 5.26+.
- Three memories: short-term (Conversation, Message), long-term (POLE+O entities Person, Organization, Location, Event, Object, with preferences and facts), reasoning (ReasoningTrace, ReasoningStep, ToolCall, Tool).
- Relationship names seen: HAS_MESSAGE, MENTIONS, INITIATED_BY, USES_TOOL, INSTANCE_OF, TOUCHED (step to entity audit edge), RELATED_TO with a `type` property; Lenny's Memory post adds TRIGGERED (Message to Trace), HAS_STEP, USED_TOOL.
- Extraction: spaCy (about 5 ms), GLiNER2.5 (about 50 ms), LLM fallback; merged by confidence. Ontology-constrained extraction on Bolt drops relations the ontology does not permit. Entity resolution on ingest; `consolidation.dedupe_entities`.
- Integrations: LangChain, LlamaIndex, PydanticAI, CrewAI, OpenAI Agents, Google ADK, AWS Strands, Microsoft Agent Framework (Python and .NET community port); TS: Vercel AI SDK, LangChain JS, Mastra, Strands.
- URLs: https://neo4j.com/labs/agent-memory/ ; https://pypi.org/project/neo4j-agent-memory/ ; https://learn.microsoft.com/agent-framework/integrations/neo4j-memory ; https://neo4j.com/blog/genai/meet-lennys-memory-building-context-graphs-for-ai-agents/

### Create Context Graph (CLI, 2026-05-07)
- `uvx create-context-graph` scaffolds FastAPI + Neo4j + Next.js app, 22 domains, YAML custom domains, connectors (linear, claude-code, github), frameworks PydanticAI, LangGraph, Claude Agent SDK, OpenAI Agents, CrewAI, Strands. Decision labels: DecisionTrace, TraceStep (thought/action/observation), Decision, Preference, Alternative, Comment; relations include CHOSE, REJECTED, BLOCKS, ASSIGNED_TO, RESOLVED_BY.
- URL: https://neo4j.com/blog/genai/introducing-create-context-graph/

## 8. Ontology and schema tooling
### neosemantics (n10s)
- RDF/RDFS/OWL import and export, graph config via `n10s.graphconfig.init`, vocabulary-URI handling (`handleVocabUris`), inference procedures. Import page was blocked; only SHACL page read.
- SHACL: `n10s.validation.shacl.import.inline|fetch`, `listShapes`, `validate()` (whole graph), `validateSet(nodes)`, `validateTransaction()` via APOC `before` trigger (violation rolls back; detail only in server log). Report rows: focusNode, nodeType, propertyShape, offendingValue, resultPath, severity. Partial SHACL coverage (examples: datatype, pattern, maxCount, nodeKind, class).
- URL: https://neo4j.com/labs/neosemantics/5.14/validation/

### Neo4j Ontology Graph Specification (2026-11-05, Barrasa and Hane)
- Open (Apache 2.0) YAML/JSON spec, published versioned JSON Schema, SDKs for JVM, JS, Go. Elements carry keys, aliases, a `reference` to external definitions. Constraints: existence, uniqueness, key, property type, relationship cardinality at each end (`min_count`). "Documented mappings to selected RDFS and SHACL constructs"; no OWL mapping, no RDF serialization yet. Validators check the schema can be created in Neo4j and mappings can import data.
- URL: https://neo4j.com/blog/developer/the-neo4j-ontology-graph-specification-a-pragmatic-open-ai-first-approach/
- Related session "Native Ontology Management in Neo4j" (NODES 2026-11-12): planned database-level persistence and enforcement of ontologies plus Aura tooling. URL: https://neo4j.com/nodes/agenda/native-ontology-management-in-neo4j/

### Neo4j Context Engine (press release 2026-10-20)
- Part of the "Graph Intelligence Platform". Business Ontology (predefined 6-layer graph model of organisation, processes, data, AI assets; layers not named publicly), Context Build and Runtime (builds ontology from Databricks/Snowflake, GraphRAG retrievers, change management), Context Studio (visual builder and governance control plane, sets up agents and MCP servers), Memory and Learning (short/long/reasoning memory, decision tracking, skill distillation). Private preview; design-partner applications.
- URLs: https://neo4j.com/press-releases/neo4j-context-engine/ ; https://neo4j.com/product/knowledge-layer/

## 9. Graph engineering / context graphs / skills-as-graphs: Neo4j's current thesis

Claims (their words, my paraphrase):
1. State clock versus event clock. Databases hold what is true now; a context graph also holds why decisions were made. A context graph is persistent memory with three layers: long-term (domain entities), short-term (conversation), reasoning (decision traces). (blog 2026-01-14 hands-on; 2026-06-01 Webber; 2026-08-04.)
2. Decision traces are explicit, developer-captured records (outcome, reasons, tool calls, linked context), distinct from logs and LLM traces. Their own talk admits the open problem: nothing yet says which traces deserve to become precedent.
3. Two similarity notions for precedent retrieval: semantic (embeddings) and structural (FastRP, Louvain, node similarity from GDS over decision subgraphs).
4. Graph engineering (Blumenfeld talk, Nov 2026): put control flow in a graph (nodes do work, edges route state) instead of letting the LLM route. Three graph classes: execution graphs (LangGraph/ADK workflows), context graphs, procedural graphs (skills as typed steps with decision models, escalation points, validation checks). Compile skill markdown/scripts into a YAML graph; store as a portable artifact in a "knowledge layer" between systems of record and agent runtimes. Claimed benefits: predictability, auditability, lower cost, smaller models matching larger ones. Evidence is a workshop paper plus demos, which the post itself says are not peer-reviewed. Recorded runs persist branches taken and not taken. Source: https://www.sean-weldon.com/blog/2026-11-05-make-your-ai-agents-predictable-with-graph-engineering-zachary-blumenfeld-neo4j (third-party write-up; the Neo4j-hosted talk page was not fetched).
5. Skills distilled from memory (Lyon, 2026-08-06, updated 2026-11-12): seven-stage pipeline Scope, Snapshot, Consolidate, Graph, Synthesize, Gates, Persist. Topology is derived deterministically from traces; one LLM call writes claims. Gates: grounding at least 0.9, coverage at least 0.6; scopes with two or more separable procedures withheld with a split suggestion; fewer than 3 steps falls back to prose. Output is a standard SKILL.md with provenance frontmatter.
6. Consolidation loop (Bratanic and Tekiner, 2026-09-24): Learning nodes grouped by TaskPattern; at least 4 pending learnings and 24 h cooldown to propose a skill; safety screen plus consistency judge; retracting a Learning flags dependent skills; `skill_search` then `skill_fetch` for progressive disclosure.

Data model as published (no single canonical schema; each post differs):
| Purpose | Node labels | Relationship types |
|---|---|---|
| Decision traces, hands-on (Lyon 2026-01) | Decision, DecisionContext, Exception, Escalation, Community, plus Person, Account, Transaction, Organization, Policy | CAUSED, INFLUENCED, PRECEDENT_FOR, ABOUT, APPLIED_POLICY, GRANTED_EXCEPTION, TRIGGERED, OWNS, FROM_ACCOUNT, TO_ACCOUNT |
| Reasoning memory (agent-memory) | ReasoningTrace, ReasoningStep, ToolCall, Tool, Message, Conversation | HAS_STEP, USED_TOOL, TRIGGERED, TOUCHED, INITIATED_BY, USES_TOOL |
| Create Context Graph | DecisionTrace, TraceStep, Decision, Preference, Alternative, Comment | CHOSE, REJECTED |
| Skills from memory (consolidation) | Learning, TaskPattern, Session, Skill, SkillVersion, User, UserProfile | FROM_SESSION, TAGGED_WITH, OBSERVED_IN, DERIVED_FROM, INFORMED_BY, CONSOLIDATED, FOLDED_LEARNING |
| Portable skills | ToolCall, AgentStep, skill subgraph (label unnamed) | GROUNDED_IN (claim to memory); step sequence/one-of/parallel/retry branches (type names not given) |
| Business ontology | six layers, unnamed | unnamed |

Notable: step status expectation (`expectStatus`) on skill steps is the only drift check; supersession is by patch version.

## 10. Gaps a sheaf/operad layer could fill (honest assessment)

1. No consistency guarantee across overlapping contexts. Entity resolution (label plus name merge, or similarity dedupe) is a heuristic pushout with no check that local facts agree on overlaps. A sheaf layer would model each source/session/agent view as a local section on a cover and compute the obstruction (H^1, or a residual) when sections disagree. Neo4j has nothing equivalent; SHACL/constraints check one graph, not gluing of many.
2. Constraints are local and static. Ontology Graph Spec constraints (existence, uniqueness, key, type, cardinality) and n10s SHACL are per-node/per-edge shape checks. Neither expresses restriction-map compatibility (a coarse view equals the restriction of a finer one) nor transitive or global invariants. n10s SHACL is also only partially implemented. Already covered by Neo4j: basic shape validation and rollback via validateTransaction.
3. Composition of skills has no algebra. Procedural graphs have sequence, one-of, parallel, retry, but no published composition law (associativity, units, typed arity) and no check that composing two compiled skills preserves their gates. An operad over typed step interfaces would give this. The AIP typed I/O mentioned in the skills post hints at it but names no formal laws.
4. Verification of compiled skills is statistical. Grounding at least 0.9 and coverage at least 0.6 are scores, not proofs; "consistency judge" is an LLM. A cohomological or constraint-based check (does the skill's claim set glue with the source traces without contradiction) is absent.
5. Precedent quality is an admitted open problem. Their talk says which traces should be reused is unresolved. Sheaf-style consistency of a trace with policy sections could be a principled admissibility test.
6. Memory has no restriction semantics. Mcp-neo4j-memory is flat (entity, observation strings, free relation strings). agent-memory adds POLE+O, but memory scoping (per user, per session, per application) is namespacing, not sections over a site with restriction maps.
7. Temporal and supersession logic is thin. Skills use patch-version supersession and retraction flags; there is no bitemporal model and no proof that retracting a learning leaves the dependent set consistent beyond "flag for revision".
8. Business Ontology (Context Engine) is private preview with unnamed layers; cannot assess. Native ontology management is announced, not shipped; treat as a moving target.
9. Text2Cypher and Aura Agent safety is by guardrail (read-only classification, parameterised templates), not by typed query contracts. Cypher templates are the nearest thing to typed morphisms; an operadic layer could type them.

Where Neo4j is already adequate: vector plus graph retrieval, uniqueness/key constraints, MCP access, provenance links (GROUNDED_IN, DERIVED_FROM, TOUCHED), rollback-on-violation through APOC trigger plus SHACL. The sheaf/operad layer should sit above these as checker and composer, not replace them.

## 11. Not covered or unconfirmed
- Direct reads of docs.neo4j hub pages, the graphrag-python guides, n10s import/ontology pages, mcp-neo4j GitHub README, graphrag PyPI page were blocked or quota-limited.
- Whether `neo4j-graphrag` is at 1.14.x currently: one third-party mirror only.
- The six Context Engine layers; AIP relationship type names; precise `LexicalGraphConfig` defaults.
