# Seat FRONTIER — is this state of the art for agent memory, and what is missing?

5 Dec 2026 · rows: `frontier.jsonl` (FRONT-01 … FRONT-24) · probes: `/home/claude/ledger-probes/frontier/`

## Verdict

Not frontier as a memory system today. It is a deterministic write-side consistency checker with no read path, no time
model, no text ingestion and no benchmark result. It is ahead of every surveyed product in one place: it locates
contradictions deterministically and names witnesses. That is also the capability on which every published system
scores worst, so a narrow, honest frontier claim is reachable (FRONT-14, FRONT-20).

## Top 5 findings

1. **A legitimate update is rejected as a contradiction (FRONT-01, P1).** Probe: a 2026 revenue of 520,000 with
   `valid_from` set, about an organisation recorded at 480,000, returns `REJECT … 520000 disagrees with 480000`. There is
   no validity interval anywhere in the code. The target says "bitemporal"; neither time axis exists (FRONT-02: merge
   overwrites by id, history is lost).
2. **There is no recall (FRONT-03, P1) and no path from text to facts (FRONT-04, P1).** The CLI has nine commands and
   none answers a question. No public benchmark can be run until both exist.
3. **Fill fabricates a value when versions disagree (FRONT-06, P1).** Three versions 200k / 400k / 900k of one fact give
   a filled 500,000 marked grounded and unique. The conflict is correctly located, but the blend is still emitted.
4. **One-fact gate cost grows with the whole memory (FRONT-09, P2).** 0.03 s at 750 facts, 2.85 s at 48,000 facts, because
   the gate runs two full audits. The closest prior art reports microseconds per edit at millions of vertices.
5. **Conflict resolution is an open problem on public benchmarks (FRONT-14, P1 opportunity).** BEAM contradiction
   resolution: at most 0.053 for every method in the paper. MemoryAgentBench FactConsolidation: Zep 7.0 / 3.0,
   Mem0 18.0 / 2.0, best memory system 54.0 / 5.0, nobody above 7 on multi-hop.

## Landscape (what was read, with numbers)

| System | Data model | Conflict / update handling | Time | Published numbers | Source |
|---|---|---|---|---|---|
| Zep / Graphiti | Episode, entity and community subgraphs; facts on edges | LLM compares new edge with related edges; old edge invalidated, never deleted | Four timestamps (valid/invalid, created/expired) | LongMemEval_S 71.2% gpt-4o (full context 60.2%); knowledge-update 83.3, temporal 62.4; DMR 94.8% | https://arxiv.org/html/2501.13956 |
| Mem0 (Apr 2026 algorithm) | Flat fact records + entity lookup layer; graph `relations` field removed | Single-pass ADD-only; keeps old and new, no reconciliation | No dedicated mechanism; recency at retrieval | Self-reported LoCoMo 92.5, LongMemEval 94.4 (knowledge-update 93.6, temporal 97.0), BEAM 1M 64.1, 10M 48.6, about 7k tokens/query | https://mem0.ai/blog/mem0-the-token-efficient-memory-algorithm , https://mem0.ai/blog/locomo-benchmark |
| Letta / MemGPT | Agent-managed memory blocks and files | Agent edits its own memory | None stated | File-search agent 74.0% LoCoMo (gpt-4o-mini) vs Mem0 graph 68.5%; argues LoCoMo is weak | https://www.letta.com/blog/benchmarking-ai-agent-memory |
| Sleep-time compute | Offline rewriting of context before queries | n/a | n/a | About 5x less test-time compute at equal accuracy; up to +13% / +18% accuracy | https://arxiv.org/html/2504.13171v1 |
| Mastra Observational Memory | Dated observation log, observer + reflector agents | Reflector merges and drops outdated items | Up to three dates per observation | LongMemEval_S 94.87% gpt-5-mini, 84.23% gpt-4o; BEAM 100K 83.3%, 1M 80.6%, 10M 66.4% | https://mastra.ai/research/observational-memory , https://mastra.ai/research/observational-memory-beam |
| Cognee | DataPoints over graph + vector + relational stores; add / cognify / memify / search | Not described on the page read; memify prunes and reweights | TEMPORAL search mode, storage not described | Own 24-question HotPotQA subset: 0.93 correctness vs Graphiti 0.88, Mem0 0.72 (only Cognee tuned) | https://www.cognee.ai/how-cognee-builds-ai-memory , https://www.cognee.ai/knowledge-graph-memory-benchmarks |
| MemOS | MemCube = payload + metadata (origin, access control, lifespan, version chain) | Conflict detection, merge into new version, rollback | Timestamps, version chain, snapshots | Claims first on LoCoMo / LongMemEval in a figure; numbers not in the part read | https://arxiv.org/html/2507.03724 |
| A-Mem | Notes with keywords, tags, description, embedding, links | LLM rewrites neighbouring notes in place; no conflict rule described | Timestamp per note | LoCoMo multi-hop F1 45.85 vs MemGPT 25.52; about 1,200 tokens per operation | https://arxiv.org/html/2502.12110v9 |
| HippoRAG 2 | OpenIE triple graph + passage nodes, Personalized PageRank | Nothing on updates in the part read | None in the part read | Average QA F1 59.8 vs NV-Embed-v2 57.0, GraphRAG 49.6; best memory system on FactConsolidation-SH (54.0) | https://arxiv.org/html/2502.14802 , https://arxiv.org/html/2507.05257v3 |
| xmemory (schema-grounded) | Schema as contract, iterative extraction with validation gates | Validated writes, versioned records with provenance | Versioned | Own benchmark F1 97.10% vs Mem0 87.24%, Zep 80.16% (structured domains) | https://arxiv.org/pdf/2604.27906 |
| Neo4j agent-memory / Context Engine | Short-term, long-term (POLE+O), reasoning memory; six-layer business ontology | Threshold gates, patch-version supersession | No bitemporal model | No benchmark published | RESEARCH/03-genai-agents.md, RESEARCH/06-frontier.md |
| Sheaf-Guarded Updates (Volk) | Growing graph with cellular sheaf | Coboundary / H1 / energy tests before commit | Not stated | About 5M vertices, about 35 microseconds per edit; NL loader is the weak point | RESEARCH/06-frontier.md:49 |

Not read (search results only, or fetch failed): Microsoft GraphRAG / LazyGraphRAG cost pages beyond a 2024 cost
explainer, LangMem. No claim in the ledger rests on them.

Benchmark cautions: LoCoMo's answer key is 6.4% wrong and its judge accepted 62.81% of deliberately wrong answers
(https://penfieldlabs.substack.com/p/we-audited-locomo-64-of-the-answer). LongMemEval_S (about 115k tokens) now fits in
context. Most vendor numbers are self-run with different answer models.

## Table stakes vs this system

| Capability | Frontier practice | This system | Row |
|---|---|---|---|
| Retrieval | Hybrid semantic + keyword + graph, reranked | None | FRONT-03 |
| Extraction from text | LLM extraction, increasingly schema-aware | None; typed JSONL only | FRONT-04 |
| Entity resolution | Embedding + full-text candidates, LLM decision | None; unlinked duplicates audit coherent | FRONT-08 |
| Temporal validity | Valid-time intervals, invalidate not delete | None; updates rejected | FRONT-01 |
| Transaction time / history | Created/expired stamps, version chains | Overwrite by id | FRONT-02 |
| Consolidation | Background observer/reflector, communities | None | FRONT-12 |
| Forgetting | TTL, decay, lifecycle states | None; emitter may not delete | FRONT-13 |
| Provenance | Fact to episode links | Graph hash only | FRONT-11 |
| Scopes / tenancy | Group ids, access control | None | FRONT-17 |
| Text and categorical values | Native | Refused (numeric stalks only) | FRONT-07 |
| Agent interface | MCP servers with 6–20 tools | File CLI; Python MCP without remember/recall | FRONT-15 |
| Benchmark result | LongMemEval, BEAM, LoCoMo | None | FRONT-05 |

Where it is ahead (keep, FRONT-23): byte-deterministic verdicts; every reject names its witness; contradictions that pass
through missing values are still caught (L6); unreadable values never pass as missing; typed composition of skills with
exhaustively checked operad laws (FRONT-22, though the bridge law is still a counting identity). No surveyed product has
any of these; all decide contradiction with an LLM call or not at all.

## Recommended design move

Turn the checker into a memory by adding a bitemporal append-only fact log and a coherence-tagged read path around the
existing gate, and make conflict resolution the measured headline.

1. Fact log: `(fact, valid_from, valid_to, tx_from, tx_to, episode)`; state is a fold of the log.
2. Rows compile only between facts whose valid intervals overlap; a later fact supersedes instead of contradicting.
3. Three-way verdict: ADMIT, ADMIT-SUPERSEDING, QUARANTINE. Nothing is dropped.
4. Recall serves the coherent view as of a (valid, tx) pair, tags contested and inferred values, never serves a blend.
5. Per-component incremental gate, components audited in parallel.
6. Extraction, candidate generation for entity resolution, and embeddings stay outside the proven core, behind the gate.

### Minimal MCP surface (Rust, one code path with the CLI)

1. `remember(episode | facts)` → verdict, then append
2. `gate_write(delta)` → verdict only
3. `recall(query, as_of_valid?, as_of_tx?, k, view)` → facts with validity, provenance, coherence tag
4. `explain_conflict(id)` → both sides, episodes, spans, intervals
5. `supersede(fact, by)`
6. `consolidate(scope)`
7. `forget(fact, mode = retract | erase)`
8. `status()`

### Evaluation plan (falsifiable)

1. Primary: MemoryAgentBench FactConsolidation, longest context, gpt-4o-mini answering. Target single-hop ≥ 75,
   multi-hop ≥ 30. Baselines: best memory system 54.0 / 5.0, GPT-4o long context 60.0 / 5.0.
2. Ablation: supersession and coherence tags off must cost ≥ 15 points single-hop, or no claim is made.
3. Secondary: BEAM contradiction resolution ≥ 0.30 and knowledge update ≥ 0.75 at 100K and 1M (paper baselines ≤ 0.053
   on contradiction resolution).
4. Guard: LongMemEval_S knowledge-update ≥ 83.3 and temporal-reasoning ≥ 62.4 with gpt-4o (Zep), reported beside the
   96.2 / 95.5 leader.
5. Own metric: planted-conflict witness precision = recall = 1.0; gate p95 ≤ 10 ms at 10⁶ facts.
6. Always run our own full-context and file-search baselines on the same model; do not headline LoCoMo.

Allowed wording if 1–3 and 5 hold: "frontier on conflict resolution, with located witnesses". Nothing about overall
memory quality unless LongMemEval_S overall is within 3 points of the best published figure for the same answer model.
The thresholds in 1 and 3 are my proposal, not a published bar; the owner should confirm them before work starts.

## Laws for the v2 ontology

**Global**
- G6 append-only bitemporal log; state(valid, tx) is a pure fold (FRONT-02)
- G7 / G1′ same log prefix, (valid, tx) and schema ⇒ byte-identical report and recall (FRONT-02, FRONT-23)
- Γ7 the default view has energy ≤ ε after every write; quarantined facts stay queryable (FRONT-10)
- CR1 planted contradiction ⇒ witness set is exactly the planted facts' components (FRONT-14)
- G8 / EV6 no external claim without a complete benchmark record (FRONT-05, FRONT-21)
- A2 audit time scales with components / cores (FRONT-19)

**Interface**
- X1–X3 extract → gate: every fact has episode + span; nothing reaches the store without a verdict; ungrounded fields
  are missing, never guessed (FRONT-04)
- PV1–PV2 gate → explain: every recorded coordinate has a source; explanations are complete (FRONT-11)
- F8 fill → recall: a fill in a contested component carries candidates, not a decoded value (FRONT-06)
- M1–M2 MCP ↔ CLI: same bytes; remember = gate then append (FRONT-15)
- PM1 memory ↔ skill: grounding facts read at a pinned (valid, tx); superseded grounding marks the skill stale (FRONT-22)
- SC1–SC3 scope restriction and gluing (FRONT-17)

**Local**
- TV1 compile: rows only between overlapping validity intervals; TV2 gate: supersession is not contradiction (FRONT-01)
- E4 `category` encoder with exact equality; instants and intervals as encoders (FRONT-07)
- ER1–ER2 SAME_AS compiles identity rows; a merge is gated (FRONT-08)
- Γ5 gate locality; A1 audit is a disjoint union over components (FRONT-09)
- Γ6 three-way verdict (FRONT-10)
- RC1–RC5 recall: validity, tagging, determinism, coherence-aware order, abstain flag (FRONT-03, FRONT-18)
- RS1 resolution order is declared; winner is a recorded value (FRONT-06)
- CS1–CS3 consolidation preserves H⁰, keeps sources, never merges across a flag (FRONT-12)
- FG1–FG3 retract, recompute dependents, erase is the only destructive operation (FRONT-13)
- T6 / Γ8 per-coordinate tolerance in raw units (FRONT-16); T7–T8 unchecked-property coverage and schema versions (FRONT-24)
- K3 step restriction maps so K2 has content (FRONT-22)
