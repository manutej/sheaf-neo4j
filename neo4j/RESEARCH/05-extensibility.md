# 05 - Neo4j extensibility and client surfaces (as of 2026-12-04)

## Provenance and honesty notes (read first)

- Lane constraints: WebFetch to neo4j.com only succeeded for URLs that had first appeared in a WebSearch result; every URL I typed from memory was refused (PROVENANCE_REQUIRED), and after repeated unanswered approvals I stopped. Context7 hit its monthly quota after 4 useful lookups. About 20 pages were read for real, not 30+.
- Tags used below: **[V]** = verified this session from a fetched page or Context7 snippet; **[P]** = prior knowledge, not re-verified today; treat as a lead to confirm.
- Not fetched (blocked or refused): APOC triggers page, APOC deprecations/additions page, APOC overview, cypher-execution, virtual, refactoring, schema pages; Java reference "functions" and "introduction" pages (site returned robots_disallowed); Bolt manual; Python/Go/.NET/JS driver manuals; Bloom/Explore pages; NeoDash repo; Cypher Shell page; Data Importer page.
- Current product line [V]: Neo4j 2026.10 (released 2026-10-20) bundles APOC Core 2026.10.0, GDS 2026.10.0, Browser 2026.10.14, Bloom 6.x-2.37.1, GenAI plugin, Ops Manager 1.15.6. Release notes warn the legacy Browser is removed in 2026.11.0. LTS line is 5.26. APOC Extended 2026.04.0 was the Maven version shown on the install page, mapped to Neo4j 2026.04.x.

---

## 1. APOC Core vs Extended

- **Split [V]**: the main manual (neo4j.com/docs/apoc/current/) covers Core only, version 2026.10. Extended has its own manual and repo (neo4j-contrib/apoc-extended style jar, Maven artifact `apoc-extended` with classifier `extended`). Version scheme is `<neo4j-version>.<patch>`; the first two numbers must match your server or neo4j.log warns. Desktop's plugin tab installs Core only; Extended is a manual jar drop into `plugins/`. Docker: `NEO4J_PLUGINS=["apoc","apoc-extended"]` (not advised for prod; mount jars instead).
- **Security config [V]**: `dbms.security.procedures.allowlist` (default `*`) and `dbms.security.procedures.unrestricted` (needed for procedures using internal APIs). File import/export is gated by `apoc.import.file.enabled` and `apoc.export.file.enabled`.
- **Direction of travel [V]**: the manual's front page says many APOC procedures have Cypher equivalents; those are deprecated in the Cypher version that adds the feature and later removed, with a "Migrate from APOC to Cypher" guide. Practical meaning for us: do not build a long-lived engine on APOC conveniences that Cypher 25 absorbs; build on the stable pillars (triggers, periodic, path expanders, virtual graphs).
- Manual sections [V]: Import, Export, Graph Refactoring, Graph updates, Data Structures, Temporal, Math, Advanced Graph Querying, Comparing Graphs, Conditional Execution, Cypher Execution, Virtual Nodes and Relationships, Background Operations, Cypher initializer, Schema Information, procedures with own transaction, Additions/deprecations/removals, Migration Guide.

### Triggers (apoc.trigger.*) [V signatures via Context7; semantics partly P]
- `apoc.trigger.install(databaseName, name, statement, selector, config)`: registers a Cypher statement run after successful transactions. Admin only. Eventually consistent (takes effect shortly, not instantly).
- `apoc.trigger.drop(databaseName, name)`, `apoc.trigger.dropAll(databaseName)`, `apoc.trigger.start(databaseName, name)` (restart a paused trigger), plus pause/list. `apoc.trigger.resume(name)` is listed as deprecated in Cypher 5 and removed in Cypher 25 [V].
- Multi-database aware: every call takes a database name; triggers live in the system DB [P].
- Enabling: `apoc.trigger.enabled=true` in apoc.conf [P]. Phases before / after / afterAsync (and rollback in older API) [P]. Statement receives transaction-data parameters such as `$createdNodes`, `$assignedNodeProperties`, `$deletedNodes` [P].
- Sheaf relevance: a trigger can mark touched cells or edges dirty (write a `:Dirty` flag or append to a queue node). It should not run linear algebra. It is the cheapest "delta" signal inside the DB, but it is Cypher-only and fires per transaction.

### Periodic execution [V via Context7]
- `apoc.periodic.iterate(driverStmt, actionStmt, config)`: driver rows feed the action statement in batches. Config: `batchSize` (default 10000), `parallel`, `retries` (default 0, 100 ms pause), `batchMode` (BATCH default), `params`, `concurrency` (default CPU count), `failedParams`. NOTE: the two doc snippets disagree on the `parallel` default (one says true, one false). Always set it explicitly.
- `apoc.periodic.commit(statement, params)`: repeat a statement in separate transactions until it returns 0.
- Cypher 25's `CALL { } IN TRANSACTIONS` and `IN CONCURRENT TRANSACTIONS` (2026.10 improved it with `DISJOINT BY`) [V] are replacing much of periodic.iterate. Prefer them for new code.
- Sheaf use: batch writeback of per-cell residuals/sections, or batch "dirty" recomputation scheduling.

### Path expanders [V via Context7]
- `apoc.path.expandConfig`, `expand`, `subgraphNodes`, `subgraphAll`, `spanningTree`. Config: `relationshipFilter` (syntax `KNOWS>|<FOLLOWS`), `labelFilter` (`+include -exclude /terminator >end`), `minLevel`, `maxLevel`, `bfs`, `uniqueness` (default NODE_GLOBAL for subgraph), `limit`, `endNodes`, `terminatorNodes`, `allowlistNodes`, `denylistNodes` (whitelist/blacklist names deprecated), `beginSequenceAtStart`, `filterStartNode`.
- Sheaf use: extract the open star / neighborhood of a cell (the local patch) for a bounded-radius local-section problem without writing a variable-length pattern.

### Meta and schema [P]
- `apoc.meta.schema()`, `apoc.meta.data()`, `apoc.meta.stats()`, `apoc.meta.nodeTypeProperties()`, `apoc.meta.relTypeProperties()`, `apoc.meta.graph()`, `apoc.meta.subGraph()`, `apoc.meta.type/typeName/isType`, `apoc.meta.cypher.*`; `apoc.schema.assert()`, `apoc.schema.nodes()`, `apoc.schema.relationships()`. Sampling-based; `db.schema.visualization()` (Cypher built-in) was changed in 2026.10 to optionally drop ghost relationships [V].
- Sheaf use: discover which labels/rel types carry restriction-map properties; validate that every edge has the expected property schema.

### Refactoring, export/import, virtual, cypher run, custom [P, not re-fetched]
- Refactor: `apoc.refactor.mergeNodes`, `mergeRelationships`, `cloneNodes`, `cloneSubgraph`, `setType`, `to/from`, `collapseNode`, `categorize`, `extractNode`, `normalizeAsBoolean`, `rename.*`.
- Export/import: `apoc.export.csv/json/cypher/graphml.*`, `apoc.import.json/csv/graphml`, `apoc.load.json/csv/jdbc`. File access gated by config flags; URL/cloud loading in Extended or Core depending on protocol.
- Virtual: `apoc.create.vNode`, `vNodes`, `vRelationship`, `apoc.nodes.collapse`, `apoc.graph.fromData/fromPaths/fromCypher`. Virtual elements never persist, good for returning a derived (quotient/coarse-grained) graph to a UI without writing it.
- Cypher run: `apoc.cypher.run`, `runMany`, `doIt` (write), `runTimeboxed`, `runFirstColumnSingle/Many`, `apoc.cypher.mapParallel*` (Extended parts). Dynamic Cypher; injection risk, so allowlist.
- Custom in Cypher: `apoc.custom.declareProcedure`, `declareFunction`, `installProcedure/Function`, `list`, `show`, `remove` (Core vs Extended: historically Extended; verify against 2026.10 manual before relying).
- Functions: `apoc.convert.*Json`, `apoc.json.path`, `apoc.coll.*`, `apoc.map.*`, `apoc.math.*`, `apoc.agg.*` (aggregations: `apoc.agg.statistics`, `median`, `percentiles`, `maxItems`, `first/last`), `apoc.text.*`, `apoc.temporal.*`. Several `apoc.coll`/`apoc.map` entries are being superseded by native Cypher.

---

## 2. Java extension surface

- **Procedures [V]**: annotate a public method with `@Procedure(name=..., mode=READ|WRITE|SCHEMA|DBMS, eager=false)`. Name defaults to package.class.method; if you set mode you must set name. Arguments via `@Name("x", defaultValue=...)`. Supported arg types: String, Long, Double, Number, Boolean, Node, Relationship, Path, Map, List, Object. Return a `Stream` of a record class with public fields, or void. Inject with `@Context`: `Log`, `TerminationGuard`, `GraphDatabaseService` (other internal types need `dbms.security.procedures.unrestricted`). Errors are thrown as RuntimeException. Test with Neo4j Harness (`Neo4jRule.withProcedure`).
- **Functions and aggregation functions [P]**: `@UserFunction` (pure, read-only, returns a value), `@UserAggregationFunction` with an aggregation class carrying `@UserAggregationUpdate` and `@UserAggregationResult`. Cannot write.
- **Deploy [P]**: build a jar (shade dependencies or ship them alongside), drop it in `$NEO4J_HOME/plugins`, add the name pattern to `dbms.security.procedures.allowlist` (and `unrestricted` if using internal APIs), restart. Plugins are loaded per DBMS; Java version must match the server's (Java 21 for current lines [P]). In clusters, deploy to every member.
- **Traversal API / transaction event handlers [P]**: embedded `TraversalDescription`/`Evaluators` give fast native traversal; `TransactionEventListener` (registered on a `DatabaseManagementService`) offers beforeCommit/afterCommit/afterRollback with `TransactionData`. These work in embedded/plugin code, not from Cypher, and are what APOC triggers are built on.
- **Native code inside the JVM [P]**: JNI or the Java 22+ Foreign Function and Memory API (Panama) can call a Rust cdylib. JVM crashes in native code take the whole DB with them; allocation outside the heap bypasses Neo4j's memory accounting. No official guidance supports this; it is a power-user path.
- **Cypher 25 note [V]**: the system is now versioned (Cypher 5 vs Cypher 25); deprecation and removal notes apply per version (e.g. `apoc.trigger.resume`). Pin procedure compatibility per Cypher version.

---

## 3. Drivers and APIs

- **Official drivers [V]**: Java, Python, JavaScript, Go, .NET, plus a JDBC driver and an MCP entry in the driver manual. Other listed libraries: GraphQL, OGM, Spring Data Neo4j, Cypher Builder. APIs: Query API, CDC, Bolt, Cypher Builder. I could not retrieve exact current driver version numbers (manual pages did not state them; .NET 5.26.0 appeared in search results as a 5.x LTS-era reference). Plan: confirm on each package index before pinning.
- **Query API (HTTP, JSON) [V]**: introduced in Neo4j 5.19; supersedes the old HTTP transactional API (deprecated in 5.26, not on Aura). Endpoint `POST /db/<database>/query/v2` on port 7474 (7473 TLS; Aura 443 only). HTTP/1.1 and HTTP/2. Discovery `GET /` is unauthenticated. Typed JSON vs plain JSON result formats and explicit transactions (`/db/<db>/query/v2/tx`) exist [P]. The page recommends using an official driver where one exists.
- **Bolt [P]**: binary protocol (PackStream) v5.x; drivers do routing via `neo4j://`/`neo4j+s://`, bookmarks for causal consistency, managed transactions with retries.
- **GraphQL Library [V]**: `@neo4j/graphql` version 7 is current; v5 is the LTS. Generates CRUD, filtering/sorting/pagination, subscriptions, Apollo Federation, `@cypher` directive for custom logic; each GraphQL request compiles to a single Cypher query. Toolbox UI exists for Desktop. Aura GraphQL API also exists. OGM still listed in the manual (status of maintenance not verified).
- **Python Rust-accelerated driver [P/V title]**: a Neo4j blog reports a Python driver ~10x faster using Rust internally (PackStream codec), showing Neo4j itself uses Rust at the codec layer; this is not a public Rust driver.

### Rust: neo4rs [V]
- Crate `neo4rs`, repo `neo4j-labs/neo4rs` (Neo4j Labs, i.e. community-supported, not an officially supported Neo4j product). Stable on crates.io/docs.rs "latest" page is **0.8.0** (released 2024-08-07). A **0.9.0 release-candidate series** is the active line: latest seen is 0.9.0-rc.11 dated 2026-10-27 per docs.rs; GitHub release list showed rc.10 as Latest.
- 0.8.0: retries for certain managed-transaction failures; server errors as `Neo4jError`; `#[non_exhaustive]` Errors.
- 0.9.0 rc highlights: new in-house Bolt implementation behind feature flags, packstream serde (de)serializer, client-side routing (routing table per database, routers used to refresh), bookmarks, mutual TLS, `neo4j+ssc`, system certs default, `Session` type, `query!` macro, `Into<Query>`, `Graph::new/connect` no longer async, `RowStream::finish` returns summary, connection timeout/TCP keepalive/pool health, UUID and chrono UTC conversions. MSRV 1.81.0 (rc.9); older docs.rs page says 1.63 for 0.8.0.
- Compatibility: README says Neo4j 5.x and 4.4, only latest 5.x supported. The page did not state whether the 2026.x series is tested; verify on a 2026.10 server before committing. Bolt spec link points to 4.1 but 0.9 reimplements more.
- No official Neo4j Rust driver announcement found in two searches (only the Neo4j Live neo4rs session and the Python-Rust blog). Conclusion: neo4rs 0.9.x RC is the only practical Rust path; alternative is the Query API over `reqwest` (fully supported, stateless-ish, JSON overhead).
- Risk register: RC status for >1 year; pin exact rc, vendor if needed, wrap behind a trait so we can swap to Query API.

---

## 4. Ingest and CDC

- **neo4j-admin database import full [V]**: offline bulk load into new/empty DB. CSV default, Parquet via `--input-type=parquet`; zip/gzip; S3/GCS/Azure URIs; `--format standard|aligned|high_limit|block` (block = Enterprise, needed above ~34B nodes/rels); `--id-type`; `--vector-delimiter` (2025.10); additions by version: `--schema` 2025.02, `--target-format` 2025.12 (Enterprise), `--path-pattern-style` 2026.01, `--dry-run` and `--profile` 2026.02, `--compress` 2026.04; import progress reporting 2026.03.
- **incremental import [V]**: `--stage=all` or prepare/build/merge; requires uniqueness constraints to identify nodes; update/delete supported since 2025.01 with block format only; take a backup first. Sheaf use: initial load of a large cellular complex from Parquet exported by Rust.
- **CDC [V]**: procedures `db.cdc.current`, `db.cdc.earliest`, `db.cdc.query(from, selectors)`. Needs Enterprise or Aura VDC (not AuraDB Free). Enabling on self-managed: `ALTER DATABASE neo4j SET OPTION txLogEnrichment "DIFF"` (or "FULL"). FULL = before/after state; DIFF = changes only. Change identifiers are invalidated by backup restore or Aura pause/resume. Kafka connector (v5.1+ for CDC) offers source/sink CDC strategies with filters on operation, property names, tx metadata; exactly-once from 5.2.0 with Kafka >= 3.3. Not retrieved: retention settings.
- **Data Importer [P]**: web UI that maps CSV/Parquet/relational sources to a graph model; lives inside Workspace/Desktop "Import".

---

## 5. UI surfaces

- **Desktop 2 [V]**: local dev/personal use only, not production. Query (formerly Browser), Explore (Bloom engine), Import, Dashboards, data modeling, local backup, plugin management. Supports DB versions 5.1.0 to 2025.05 at launch article time (newer later). Graph Apps are not supported; Desktop 1.5.9/1.6.x remain for them.
- **Dashboards in Desktop [V]**: cards driven by Cypher, chart types (table, bar, pie, graph), parameters that filter linked cards, text notes, JSON import from NeoDash/Aura and export; AI-generated dashboards and online sharing are Aura-only.
- **Browser [V]**: legacy Browser removed in 2026.11.0; replaced by Query/Workspace.
- **Workspace / Explore / Bloom / NeoDash [P]**: Workspace unifies Import, Query, Explore (Bloom) and Dashboards for Aura and Desktop; NeoDash is the older open-source Labs dashboard builder with extension API for custom report types.
- **Cypher Shell [P]**: CLI client over Bolt; `:param`, `--format plain`, scripting; good for CI smoke tests.
- **NVL [V]**: Neo4j Visualization Library, TypeScript, same engine family as Bloom/Explore. Packages `@neo4j-nvl/base`, `@neo4j-nvl/react`, plus interaction handlers. Constructor `new NVL(container, nodes, relationships, options, callbacks)`; nodes need string `id` (optional caption, size, color, icon); relationships need `id`, `from`, `to` (optional caption, width, color). Options: layout, zoom bounds, renderer, minimap. Callbacks: onError, onLayoutComputing, onLayoutDone. Methods include add/update/remove elements, zoom/pan, selection, layout switch, save image. React: `BasicNvlWrapper` (props map to constructor; ref exposes methods e.g. `zoomToNodes`) and `InteractiveNvlWrapper` (with `mouseEventCallbacks` like onNodeClick, onDrag, onCanvasClick). Version shown in metadata is 0.3.x. Licensing: separate license page (not read); verify before shipping a product.
- **neo4j-viz (Python) [V title]**: Python package returning HTML graph widgets for notebooks/Streamlit; useful for quick lab views of a Rust-exported subgraph.

---

## Integration paths for a Rust sheaf engine (ranked)

| Rank | Path | Pros | Cons |
|---|---|---|---|
| 1 | (a) External Rust service via neo4rs (or Query API) reading projections, computing, writing back | Full control of memory/threads; faer runs unconstrained; independent deploy/versioning; no DB crash coupling; works on Aura and Desktop; testable | Data movement cost; neo4rs is Labs-grade with a long RC; need our own delta tracking; two-phase consistency |
| 2 | (d) CDC consumer feeding (a) | Reliable incremental deltas including deletes; avoids polling and full re-reads; fits sheaf "delta" model | Enterprise/Aura VDC only; change ids invalidated by restore; Kafka optional (can poll `db.cdc.query` directly) |
| 3 | (c) APOC triggers as dirty-flag emitters | Zero extra infrastructure on Community; cheap marker for touched cells | Cypher only; per-tx overhead; eventually consistent install; must be admin; Cypher 25 changes; cannot call out reliably; cannot run math |
| 4 | (e) GDS Pregel in Java | Native parallel vertex-centric loops; in-memory projection; good for diffusion/Laplacian smoothing style iterations | Java only; Pregel's message model is awkward for vector-valued sections with per-edge restriction matrices; Enterprise licensing for bigger sizes; ties logic to GDS releases |
| 5 | (b) Java procedure wrapping Rust via JNI/Panama | Lowest latency, in-DB data access | Crash and memory-accounting risk; per-version Java API drift; deploy to every cluster member; not possible on Aura; maintenance burden; no vendor support |

**Recommendation**: build (a) with a storage-trait boundary (`GraphStore`) with two implementations, neo4rs and Query API over reqwest, so the RC risk is contained. Use batch projections (Cypher with `UNWIND` batches, or `CALL IN TRANSACTIONS` for write-back, which supersedes most `apoc.periodic.iterate` use). Add (d) CDC (poll `db.cdc.query` directly from Rust) when delta computation matters and Enterprise is available; fall back to a `:Dirty` marker plus a lightweight (c) trigger on Community. Treat (e) as an experiment for one specific iterative kernel, and keep (b) off the table unless a hard latency need appears. For bulk first loads, export Parquet and use `neo4j-admin database import full`.

## Visualization path for a sheaf studio

1. **NVL (recommended core)**: only first-party, embeddable, Bloom-grade renderer; React wrappers give a fast start; node/relationship styling by caption/size/color supports encoding residual magnitude (size/color) and stalk dimension. Gaps: no built-in domain widgets; limited layout vocabulary (force-directed, hierarchical, etc.) so custom positions (e.g. from spectral embedding computed in Rust) must be passed in; confirm license terms and the 0.3.x API stability.
2. **Side panels with D3/visx/Observable Plot** for spectra, eigenvector plots, per-edge residual histograms; these are not graph-shaped.
3. **Desktop/Workspace Dashboards or NeoDash** for operator-facing monitors (counts, residual tables, parameterized Cypher cards); fast to produce, not a studio.
4. **neo4j-viz (Python)** for notebook exploration; **Bloom/Explore** for stakeholders who just browse.
5. Alternatives to evaluate if NVL limits bite: Cytoscape.js, Sigma.js + graphology (large graphs on WebGL), yFiles (commercial). Data path: Rust service exposes a typed JSON/WebSocket API for projections, so the UI never speaks Bolt directly.

## Open items to confirm next (blocked in this lane)
1. APOC Core vs Extended placement of `apoc.custom.*`, `apoc.cypher.run*` and trigger phase/param names in 2026.10 (additions/deprecations page).
2. Official driver version numbers and the Bolt version matrix for 2026.10.
3. neo4rs 0.9.0 final release status, tested server versions, and whether 2026.x Bolt features are covered.
4. NVL license and layout list; Bloom/Explore feature set in Workspace.
5. CDC retention settings and edition limits on 2026.10.
