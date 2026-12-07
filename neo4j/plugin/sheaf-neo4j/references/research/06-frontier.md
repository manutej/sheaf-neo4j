# 06 Frontier prior art: Neo4j x sheaves x category theory x graph engineering

Date: 2026-12-04. Method: WebSearch plus WebFetch. About 18 pages were read in full or as abstracts. Several GitHub fetches (zach-blumenfeld/aip, the loan-bench demo) and one arXiv page (1503.03571) were refused by the permission layer and are marked "search-only" or "not read". Anything marked (S) rests on a search-result title or snippet only, not a read page. Paraphrase throughout; quotes are under 15 words.

## Verdict up front
- Neo4j's "graph engineering" is a pragmatic procedural and trace layer. It has typed steps, YAML specs, provenance edges and gates, but its consistency checks are thresholds (grounding score, coverage) and replay diffs. None of it has algebraic semantics.
- Sheaf work is rich but lives in Python, Julia and Rust. Nobody I found runs it inside a property-graph database or in Cypher.
- Categorical data tooling (CQL, Algebraic Property Graphs, ACSets) is the closest to a "typed schema with composition laws". It is disconnected from agent skills and from Neo4j.
- The unclaimed combination is a sheaf-cohomology consistency gate plus operadic composition over a Neo4j context graph (see White space).

## 1. Neo4j graph engineering, context graphs, decision traces, skills as graphs

**The talk (Blumenfeld, AI Engineer, Nov 2026).** The recap page at https://www.sean-weldon.com/blog/2026-11-05-make-your-ai-agents-predictable-with-graph-engineering-zachary-blumenfeld-neo4j says graph engineering means designing agent work as an explicit graph. The graph is stored as a portable artifact in a knowledge layer next to the data, not locked inside an agent runtime. The recap names three graph classes:
- Execution graphs: routers and agents as nodes in a harness (LangGraph, ADK).
- Context graphs: decision traces linked to domain data, covering short-term, long-term and reasoning memory.
- Procedural graphs: skills as graphs with typed steps (decision models, escalation points, validation checks).
It gives no node labels or relationship types for these. The recap says a skill's markdown, scripts, references and assets are compiled into decision, routing and script nodes, stored as YAML, and run by an executor (the AIP library) instead of free reasoning.

**Loan-approval demo ("Rosa's Bakery")**, same recap:
- Inputs: a business-plan PDF, Databricks transaction data, lending-policy data and historical decisions, all in one graph.
- Problem with the agent-only baseline: inconsistent decision-chain lengths and uncalibrated confidence.
- Pipeline: hard policy-rule checks, then a type-safe model for risk tier and exposure, then approve or deny, then report writing with a lint step. A human-escalation router sits beside it.
- Governance: each run is persisted with the branches taken and not taken.
- Speed: compiled runs roughly halved wall time and let Haiku do the job. The Neo4j Live page (https://neo4j.com/videos/neo4j-live-graph-engineering-making-agent-workflows-repeatable/) quotes a Sonnet run at about 80% lower cost. The speaker is Zach Blumenfeld and the episode is dated 19 Nov 2026.
- Repos named on the Neo4j Live page: github.com/zach-blumenfeld/aip, and github.com/zach-blumenfeld/graph-memory-system-one-demo (branch loan-benchmark, path loan-bench-aip-demo). Both fetches were refused, so the internal YAML schema is unconfirmed.

**AIP paper** (Blumenfeld and Jim Webber, arXiv 2606.04781, https://arxiv.org/abs/2606.04781). A skill becomes a directed execution graph. Each node is a step backed by either a deterministic script or a natural-language description. Edges are typed input/output connections, and the whole thing is a schema-validated YAML spec. A compiler meta-skill converts human-written skills. On 27 SkillsBench tasks, Sonnet's pass rate rose from 53% to 67% (p = 0.011). The abstract also says the graph enables corpus-level governance and RL over skills. Related (S): SkillDAG (https://arxiv.org/pdf/2606.03056), SkillRAE (https://arxiv.org/pdf/2605.10114), and the SSL representation (https://arxiv.org/abs/2604.24026). SSL has three layers (scheduling, structural, logical) and lifts skill-discovery MRR@50 from 0.649 to 0.729.

**Distilling skills from memory graphs** ("From Agent Memory to Portable Skills", https://neo4j.com/?p=427335). This is the most concrete data-model source:
- Memory has three kinds: short-term messages, long-term entities (extracted through a domain ontology), and reasoning memory.
- Reasoning memory uses `:AgentStep` and `:ToolCall` nodes. Skills are subgraphs in the same database, linked to supporting memory by `GROUNDED_IN` edges.
- A 7-stage distiller runs scope, snapshot, consolidate, derive step graph, synthesize (the only LLM stage), gates and persist.
- Gates: grounding score at least 0.9, pattern coverage at least 0.6. Every cited ID is verified against the graph. Scopes with fewer than 3 steps fall back to prose.
- Skills stay pending until a human approves. A drift check compares each step's expected status with the current status of its grounding tool calls, and `repairStep` re-grounds only the drifted step and publishes a patch version.

**Decision traces** (https://neo4j.com/blog/agentic-ai/context-graph-decision-traces/). A trace holds a decision, an outcome, reasoning steps, tool calls and linked context. The SDK is `neo4j-agent-memory` with calls `start_trace`, `add_step`, `record_tool_call`, `complete_trace`, `get_trace` and `get_similar_traces`. The page gives no formal labels or Cypher. The point is precedent retrieval for consistency, plus audit and debugging.

**create-context-graph** (https://neo4j.com/blog/genai/introducing-create-context-graph/). A Neo4j Labs CLI. Entities follow POLE+O (Person, Organization, Location, Event, Object) with 22 domain extensions defined in YAML. Reasoning is stored as `DecisionTrace` nodes linked to `TraceStep` nodes (thought, action, observation). Claude Code sessions add `Decision` and `Preference` nodes with confidence scores. Repo is neo4j-labs/create-context-graph (Apache 2.0).

**Neo4j Context Engine** (https://neo4j.com/blog/news/neo4j-context-engine/). Announced 19 Oct 2026, in private preview. It has a "Business Ontology for Agents" that the enterprise defines, stores and enforces in Neo4j. It is a six-layer ontology: process and org, domain, data products, physical systems, tools, runtime knowledge. It adds GraphRAG and memory (including decision paths) in the same graph. Reliability claims are vendor claims with no benchmarks. Skills are not mentioned.

## 2. Sheaves for knowledge graphs, GNNs and agents

- **Knowledge Sheaves** (Gebhart, Hansen, Schrater, AISTATS 2023; https://arxiv.org/abs/2110.03789v2 and https://proceedings.mlr.press/v206/gebhart23a.html). A KG embedding is read as an approximate global section of a cellular sheaf. Schema-derived constraints enter as restriction maps, and composite relations can be handled without special training. The abstract page did not mention the consistency radius or harmonic extension by name, so I cannot attribute those to it from what I read.
- **Feature Propagation on KGs using Cellular Sheaves** (Cobb and Gebhart, https://arxiv.org/abs/2309.03773v2). Known embeddings are diffused through the sheaf Laplacian to place new entities at inference time with no retraining. This is closely related to harmonic extension. It is competitive with dedicated inductive models.
- **Neural Sheaf Diffusion** (Bodnar et al., NeurIPS 2022; https://arxiv.org/abs/2202.04579v4). Standard GNNs assume a trivial sheaf. Learned non-trivial sheaves help with heterophily and oversmoothing. Follow-up (S): Polynomial NSD https://arxiv.org/pdf/2512.00242, and "Cellular Sheaves on Higher-Dimensional Structures" https://arxiv.org/html/2505.23993v3.
- **Hansen and Ghrist** (S): opinion dynamics on discourse sheaves https://arxiv.org/pdf/2005.12798, and the spectral theory paper https://link.springer.com/article/10.1007/s41468-019-00038-7. A 2026 follow-up (S) is "Selective Adaptation of Beliefs and Communication on Cellular Sheaves" https://arxiv.org/pdf/2601.22431.
- **Inconsistency detection with LLMs and sheaves** (Huntsman, Robinson, Huntsman 2024; https://arxiv.org/abs/2401.16713). LLMs rate how consistent a claim is, and sheaf theory lifts the local ratings to global consistency over hypertexts. Only the abstract was read, and it has no implementation.
- **Sheaf-Guarded Updates** (Volk, ICML 2026; https://icml.cc/virtual/2026/82604). The closest thing to what we want. An agent's state is a growing graph with a cellular sheaf attached. Before any self-modification is committed, it runs coboundary tests, H1 obstruction, Dirichlet energy and Laplacian spectra. About 5M vertices at roughly 35 microseconds per edit. The paper's own finding is that the natural-language loader is the weak point (false overlaps between valid and contradictory cases). It is not tied to a property-graph database.
- **Multi-agent sheaf work** (S): prospectus https://arxiv.org/pdf/2504.17700, Sheaf-ADMM https://arxiv.org/pdf/2605.31005, Sheaf Framework for Strategic MAS https://arxiv.org/pdf/2606.01663, Sheaf-Theoretic Planning https://arxiv.org/pdf/2605.01879, HOLOGRAPH https://arxiv.org/html/2512.24478v1. None of these ties to an LLM agent memory store.
- Rust crate `subsume` has a `sheaf.rs` (S): https://docs.rs/subsume/latest/src/subsume/sheaf.rs.html.

## 3. Categorical databases, ontologies, operads

- **Algebraic Property Graphs** (APG; https://arxiv.org/pdf/1909.04881). The only paper I found that puts property graphs directly into category theory. Schemas are built from products, sums and primitives. Data are coalgebras of a polynomial functor, and schema mappings are functors that pull data back. It came out of Uber's Dragon toolkit and Conexus, with a basic implementation in CQL and Coq proofs. Some morphism results are stated as conjectures.
- **Functorial data migration** (Spivak, https://arxiv.org/abs/1009.1166 (S)) and **Algebraic Data Integration** (Schultz, Spivak, Wisnesky, https://arxiv.org/abs/1503.03571; page fetch refused, search-only). A schema is a category, an instance is a functor, and migration is Delta/Sigma/Pi. CQL is the implementation, and Conexus the company.
- **ACSets** (Patterson, Lynch, Fairbanks, https://arxiv.org/abs/2106.04703). Attributed C-sets generalise graphs and data frames, and represent wiring diagrams and Petri nets.
- **Operadic modeling of dynamical systems** (Libkind, Baas, Patterson, Fairbanks, https://arxiv.org/abs/2105.12282). Operads of wiring diagrams built on C-sets, with dynamical systems as algebras and Euler's method shown functorial. Implemented in Catlab.
- Nothing I found maps ACSets or CQL schemas to Neo4j or Cypher. Search results returned only APG, ACSets.jl and a "plurigrid acsets-hatchery" skill page (S).

## 4. Graph schema and validation standards

- **PG-Schema** (https://arxiv.org/abs/2211.10962): PG-Types with multiple inheritance, constraints built on PG-Keys, formal syntax and semantics. It says the first GQL standard has limited schema support and a later version should get a rich DDL. The paper is meant to inform that work. PG-Keys (SIGMOD 2021) is at https://ldbcouncil.org/docs/papers/pg-keys.pdf (S).
- I could not confirm what ISO/IEC 39075:2024 graph types contain from a read source, nor whether Neo4j has shipped a graph-type DDL. Neo4j today offers constraints (unique, existence, type, key) from my background knowledge only. This needs a follow-up read.
- A 2026 paper "MGQL: executable small-step semantics of GQL" (S) is at https://arxiv.org/pdf/2608.24565.
- The Context Engine "ontology enforced in Neo4j" is a business-layer schema, not a PG-Schema in the formal sense.

## 5. Neo4j plus sheaves or category theory
Searches for "neo4j sheaf laplacian", "neo4j category theory" and "acset neo4j" returned only the APG paper, Julia ACSets repos and general sheaf-Laplacian explainers. I found no repo that combines Neo4j with sheaves or categorical schemas. This negative result rests on search engine coverage, not exhaustive GitHub search, and GitHub fetches were blocked.

## White space (nobody has shipped these)

1. **Sheaf-cohomology consistency gate over a Neo4j context graph.**
   - Closest: Volk's Sheaf-Guarded Updates (ICML 2026) for the math and gate; Neo4j distiller gates (grounding at least 0.9) for the product shape.
   - Missing: the sheaf lives in a property graph (stalks as node properties, restriction maps on relationship properties), H1 and Dirichlet energy are computed by GDS or Cypher, and the gate runs on write.
   - Why it matters: a deterministic yes/no before memory or skill commit, instead of a threshold on an LLM-scored number.
2. **Operadic composition laws for graph-compiled skills with type-checked wiring.**
   - Closest: AIP (typed edges, YAML validation) and the Libkind et al. operad of wiring diagrams.
   - Missing: skills as algebras of an operad, so composing skills yields a skill by construction, with interface types checked at compile time. AIP validates one graph, not composition across graphs.
   - Why: composed workflows inherit guarantees instead of needing fresh validation.
3. **Harmonic extension to fill missing decision context.**
   - Closest: Cobb and Gebhart sheaf-Laplacian propagation for inductive entities.
   - Missing: applying it to decision traces, to fill absent fields or predict the likely value of a missing policy lookup given the neighbours, with the residual reported.
   - Why: cold-start and partial traces get principled imputation with a visible uncertainty.
4. **Obstruction classes as explainable conflict reports for agent memory.**
   - Closest: Volk's H1 obstruction; Huntsman et al. for the idea.
   - Missing: map a nonzero class back to the specific relationships and source documents, as a human-readable conflict report (which two memories disagree, along which cycle).
   - Why: a conflict becomes an audit artifact, not a silent retrieval error.
5. **Sheaf-typed schema: PG-Schema constraints compiled into restriction maps.**
   - Closest: Knowledge Sheaves (schema-derived constraints), PG-Schema, APG.
   - Missing: a pipeline from graph type declarations to a sheaf, so the schema is also the consistency checker. Nobody connects PG-Schema or GQL graph types to sheaves.
   - Why: one declared schema yields both validation and semantic consistency.
6. **Functorial migration of skill and trace graphs between agent runtimes.**
   - Closest: CQL/APG pullback migration; AIP's claim of portability.
   - Missing: a categorical guarantee that exporting a skill graph to LangGraph, ADK or SKILL.md preserves meaning, with data migration as Delta/Sigma.
   - Why: portability that is proven rather than claimed.
7. **Executed-versus-intended cohomology (branches not taken).**
   - Closest: the loan demo persists branches taken and not taken; the NAMS drift check compares expected and actual tool status.
   - Missing: treat a run as a local section of the procedure graph's sheaf, and measure the gap between the run and any global section. Drift becomes a number with a location.
   - Why: replaces a status diff with a localized, quantitative drift signal.
8. **Sheaf-weighted precedent retrieval.**
   - Closest: `get_similar_traces` (embedding similarity).
   - Missing: retrieve precedents that are sheaf-consistent with the current context, not just similar, so a similar but inconsistent past decision is rejected.
   - Why: precedent reuse stays safe in regulated flows such as lending.

## Gaps and cautions
- AIP's YAML schema and the loan-benchmark graph are unconfirmed (GitHub refused).
- The Neo4j blog posts give no formal Cypher schema, so any "their data model" claim above is from prose.
- Neo4j graph-type support and GQL's DDL content are not verified from a read source.
