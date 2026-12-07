# 01 - Neo4j Cypher Manual map (Cypher 25 / GQL), state at 2026.10 (retrieved 2026-12-04)

Legend: [V] read on a fetched page; [S] search snippet only; [P] prior knowledge, not verified.
Base URL B25 = https://neo4j.com/docs/cypher-manual/25/ ; "cur" = .../current/.
Latest release seen: 2026.10.x (2026.10.0 on 20 Oct 2026) [S: search results listing neo4j-2026-10]. The 2026.10 release-notes page I fetched lists only a few Cypher items (see 1.13).
Fetch notes: ~35 pages fetched OK. robots_disallowed blocked: cur/clauses/search, cur/clauses/filter, cur/schema/graph-types/{extend,alter,set}-graph-types, values-and-types/uuid. So the exact graph-type DDL grammar is only partly verified (see 5).

## 1. Release-by-release additions (source: B25 deprecations-additions-removals-compatibility, fetched, truncated at 2025.06) [V]
URL: https://neo4j.com/docs/cypher-manual/25/deprecations-additions-removals-compatibility/

- 2025.06: Cypher 25 created (clone of 5 + changes). New: CYPHER 25 prefix + default-language setting; NEXT; LET; FILTER; WHEN/ELSE; braces to combine UNION; REPEATABLE ELEMENTS / DIFFERENT RELATIONSHIPS; ALL after RETURN/WITH; parameterised k in SHORTEST; read/write clauses need no WITH between them. Many removals (indexProvider option, db.index.vector.createNodeIndex, cross-entity refs inside one MERGE, etc.).
- 2025.07: dynamic labels/types allowed inside label expressions.
- 2025.08: NEXT with aggregation inside UNION/CALL fixed (was wrong in .06, error in .07); token lookup indexes serve dynamic labels/types; allReduce().
- 2025.09: format() temporal function.
- 2025.10: VECTOR value type; vector(), vector_distance(), vector_norm(), vector_dimension_count(); VECTOR property-type constraints; vector.similarity.* accept VECTOR.
- 2025.11: coll.* functions (distinct, flatten, indexOf, insert, max, min, remove, sort); indexes used in dynamic MATCH/MERGE; MergeInto operator.
- 2025.12: no doc changes.
- 2026.01: vector indexes: multiple labels / rel types / extra filter properties; SEARCH subclause for MATCH/OPTIONAL MATCH.
- 2026.02: new DBs and Aura default to Cypher 25; graph type commands (ALTER CURRENT GRAPH TYPE SET/ADD/ALTER/DROP, SHOW CURRENT GRAPH TYPE, preview); SHOW CONSTRAINTS gains enforcedLabel + classification and types NODE_LABEL_EXISTENCE, RELATIONSHIP_SOURCE_LABEL, RELATIONSHIP_TARGET_LABEL; GQL alias names (ceiling, ln, collect_list, percentile_cont, duration_between...).
- 2026.03: ACYCLIC path mode; PROPERTY_EXISTS() predicate; abac.oidc.user_attribute().
- 2026.04: FOR clause (UNWIND-like, GQL GQ10); IS [NOT] LABELED; db.index.vector.queryNodes/queryRelationships deprecated in favour of SEARCH.
- 2026.05: ACYCLIC etc. combinable with SHORTEST; SHOW commands composable; string.indexOf/join/regexReplace.
- 2026.06: graph types GA; DISJOINT BY for CALL IN CONCURRENT TRANSACTIONS; SEARCH WHERE supports IN; vector.quantization.enabled deprecated -> vector.quantization.type; binary quantization preview.
- 2026.07: GROUP BY subclause; cardinality(); SHOW CURRENT GRAPH TYPE AS GRAPH; binary + high-fidelity quantization leave preview; Infinigraph Remote*IndexSeek operators.
- 2026.08: string interpolation s"..."; UUID type + uuid(); uuid bit accessors.
- 2026.09: map comprehension; FULLTEXT keyword in SEARCH; toString* accept LIST/MAP/NODE/REL/PATH.
- 2026.10: See 1.13 (little documented in the fetched notes).

### 1.13 2026.10 release notes [V] https://neo4j.com/release-notes/database/neo4j-2026-10/
Cypher 25: DISJOINT BY scheduling improvement for concurrent subqueries; PROFILE reports achieved concurrency; map addition `map1 + map2`; SHOW CURRENT USER composable; int64 MIN / -1 now raises 22N28; ABAC `abac.native.user_tags()` in PBAC rules (cannot be negated); db.schema.visualization() flag to drop ghost relationships; db.index.fulltext.queryNodes/queryRelationships deprecated (use SEARCH ... FULLTEXT). Nothing on vector indexes, graph types or constraints in that page.

## 2. Language-version selection [V] https://neo4j.com/docs/cypher-manual/25/queries/select-version
- Prefix a query with `CYPHER 5` or `CYPHER 25` (combinable with options, e.g. `CYPHER 5 runtime=parallel`).
- DB default: `CREATE DATABASE x SET DEFAULT LANGUAGE CYPHER 25`, `ALTER DATABASE ... SET DEFAULT LANGUAGE ...`, conf `db.query.default_language`. Before 2026.02 default Cypher 5; from 2026.02 conf ships CYPHER_25; Aura new orgs default 25.
- Cypher 5 frozen since 2025.06 (fixes only); all new features Cypher-25-only; Cypher 5 removal no earlier than two further LTS cycles. Functions/procedures (incl. APOC) are version-bound.
- Operations manual 2026.02 confirms the shipped neo4j.conf change; upgraded deployments keep their setting [V] https://neo4j.com/release-notes/database/neo4j-2026-02/ and https://neo4j.com/docs/operations-manual/current/changes-2025-2026/

## 3. Query structure / composition
### 3.1 Composed queries [V] https://neo4j.com/docs/cypher-manual/25/queries/composed-queries/
UNION, WHEN, NEXT are not ordinary clauses; WHEN and NEXT are Cypher 25, since 2025.06.
### 3.2 NEXT [V] https://www.neo4j.com/docs/cypher-manual/25/queries/composed-queries/sequential-queries/
`Q1 NEXT Q2 NEXT Q3`. Whole intermediate table is passed (row-at-a-time inside CALL). Only RETURNed variables survive (like WITH scoping). RETURN before NEXT needs aliases (`RETURN 1 AS one`). Wrap NEXT inside UNION branch or WHEN block in {}. Not usable in CALL with legacy importing WITH.
```
MATCH (c:Customer)-[:BOUGHT]->(p) RETURN c, p
NEXT
RETURN p, count(c) AS buyers
```
### 3.3 WHEN / ELSE [V] https://neo4j.com/docs/cypher-manual/25/queries/composed-queries/conditional-queries/
`WHEN pred THEN {q} [WHEN ...] [ELSE {q}]`; first true branch only; all branches same column names/count; cannot follow MATCH directly (use inside CALL/UNION). Also `CALL (*) { WHEN ... }` and conditional EXISTS/COUNT/COLLECT subqueries. After NEXT it evaluates per row.
### 3.4 LET [V] https://www.neo4j.com/docs/cypher-manual/25/clauses/let/
`LET total = a.x + b.y, k = ...` binds new variables, keeps scope (unlike WITH); no aggregation, no DISTINCT. (Introduced 2025.06 per clauses page.)
### 3.5 FILTER, FOR, FINISH [V] https://neo4j.com/docs/cypher-manual/25/clauses/
FILTER (WHERE-like standalone clause, 2025.06), FOR (= UNWIND, 2026.04), FINISH (query with no result). Cur/clauses/filter page was robots-blocked, so FILTER grammar details [S/not read].
### 3.6 GROUP BY [V] https://neo4j.com/docs/cypher-manual/25/clauses/group-by/
`RETURN m.genre AS g, avg(m.rating) AS r GROUP BY g`; also `GROUP BY ()` and `GROUP BY ALL`. 2026.07.
### 3.7 CALL subqueries [V] https://neo4j.com/docs/cypher-manual/current/subqueries/call-subquery
Page fetched described legacy importing-WITH form (unit vs returning, per-row execution). The scope-clause form `CALL (x) {...}` / `CALL (*)` appears elsewhere in verified pages (conditional queries, IN TRANSACTIONS).
### 3.8 CALL IN TRANSACTIONS [V] https://neo4j.com/docs/cypher-manual/25/subqueries/subqueries-in-transactions/
```
CALL (row) { MERGE (n:Doc {id: row.id}) } IN 4 CONCURRENT TRANSACTIONS OF 500 ROWS
  DISJOINT BY (row.id) ON ERROR RETRY FOR 5 SECONDS THEN CONTINUE REPORT STATUS AS st
```
Default 1000 rows; ON ERROR FAIL|CONTINUE|BREAK|RETRY; REPORT STATUS map {started, committed, transactionId, errorMessage}; concurrent needs slotted runtime; DISJOINT BY {NONE|AUTO|(exprs)} since 2026.06; not nestable, not in UNION.
### 3.9 Other expression additions [V] 1: map addition (2026.10), map comprehension (2026.09), string interpolation s"..." (2026.08), coll.* (2025.11), cardinality() (2026.07), PROPERTY_EXISTS() (2026.03), IS [NOT] LABELED (2026.04).

## 4. Patterns
- Quantified path patterns `((x:A)-[:R]->(z:B WHERE z.h>2)){2,4}`; quantifiers * + {n} {m,n} {m,} {,n}; inner pattern length>0; no nesting; group variables become lists [V] https://neo4j.com/docs/cypher-manual/25/patterns/reference/variable-length-paths/ and https://neo4j.com/docs/cypher-manual/current/patterns/variable-length-patterns
- Quantified relationships `(:A)-[r:R]->{2,3}(:B)`; legacy `-[*2..5]->` still works, not GQL conformant [V].
- Inline predicates prune traversal early [V].
- Match modes (after MATCH): DIFFERENT RELATIONSHIPS (default), REPEATABLE ELEMENTS (needs bounded quantifiers), Cypher 25 / 2025.06 [V] https://neo4j.com/docs/cypher-manual/25/patterns/reference/match-modes-and-path-modes/
- Path modes (per path pattern, 2026.03): WALK, TRAIL, ACYCLIC; not with REPEATABLE ELEMENTS (except WALK); not with `[*]` syntax; not in MERGE; combinable with SHORTEST from 2026.05, not with legacy shortestPath() [V].
```
MATCH p = ANY SHORTEST ACYCLIC (a:A)-->+(b:!A) RETURN p
```
- SHORTEST selectors: SHORTEST k, ALL SHORTEST, SHORTEST k GROUPS, ANY; hop-length only (no weights; use GDS) ; WHERE at MATCH is post-filter, put predicate inside parentheses to pre-filter [V] https://neo4j.com/docs/cypher-manual/25/patterns/shortest-paths/
- Label expressions `!`, `&`, `|`, `%` appear in verified examples (`!A`); full page not read [P for rest].
- Pattern reference index: primer, fixed-length, variable-length, non-linear (equijoins), shortest, unique relationships, repeated elements, acyclic [V] https://neo4j.com/docs/cypher-manual/current/patterns/reference/

## 5. Dynamic labels / types / properties [V] https://neo4j.com/blog/developer/cypher-dynamism/
`CREATE (n:$($label))`, `SET n:$(expr)`, `REMOVE n:$(expr)`, `SET n[$key] = v`, `(a)-[:$(t)]->(b)`, `$all(...)`, `$any(...)` in MATCH. Rel type cannot be changed by SET. 2025.07 allowed in label expressions, 2025.08 token-lookup index support, 2025.11 index use in dynamic MATCH/MERGE [V on 1]. Blog says the feature arrived in 5.26 and later; Cypher-only (no GQL equivalent) [V] https://neo4j.com/docs/cypher-manual/25/appendix/gql-conformance/additional-cypher/ .

## 6. VECTOR type and functions
- VECTOR value type (Cypher 25, Enterprise, 2025.10): fixed-length, dim 1..4096, coordinate types FLOAT64/FLOAT32/INTEGER64/32/16/8; storable as node/rel property only with block store format (Community cannot -> use LIST); no element access/slicing; drivers >= 6.0 [V] https://neo4j.com/docs/cypher-manual/25/values-and-types/vector/
- Functions [V] https://neo4j.com/docs/cypher-manual/current/functions/vector/ : `vector(v, dim, type)`, `vector_distance(a,b,metric)` metrics EUCLIDEAN, EUCLIDEAN_SQUARED, MANHATTAN, COSINE, DOT, HAMMING; `vector_norm(v, EUCLIDEAN|MANHATTAN)`; `vector_dimension_count(v)`; `vector.similarity.cosine/euclidean` (0..1).
- Type constraint `IS :: VECTOR<FLOAT32>(768)` (2025.10) [V] https://neo4j.com/docs/cypher-manual/25/schema/constraints/create-constraints/

## 7. Indexes [V] https://neo4j.com/docs/cypher-manual/25/indexes/syntax/
RANGE (default, composite ok), TEXT, POINT, token LOOKUP, FULLTEXT (multi-label/props, analyzer option), VECTOR. Search indexes (fulltext + vector) are queried explicitly, not planner-chosen; SEARCH supports vector since 2026.01, FULLTEXT since 2026.09 [V] https://neo4j.com/docs/cypher-manual/current/indexes/search-indexes/ (FULLTEXT SEARCH syntax not on the page).
- Vector index [V] https://www.neo4j.com/docs/cypher-manual/25/indexes/semantic-indexes/vector-indexes/ : options vector.dimensions (1..4096), vector.similarity_function cosine|euclidean, hnsw.m, hnsw.ef_construction; vector-2.0 provider supports relationship indexes + quantization; one vector index per label/property pair; not visible within same transaction.
```
CREATE VECTOR INDEX docIdx IF NOT EXISTS FOR (d:Doc|Note) ON d.embedding WITH [d.author, d.year]
  OPTIONS { indexConfig: { `vector.dimensions`: 768, `vector.similarity_function`: 'cosine' } }
CREATE VECTOR INDEX relIdx FOR ()-[r:MAPS]-() ON r.emb OPTIONS { indexConfig: { `vector.dimensions`: 64 } }
```
Multi-label / WITH filter properties verified on indexes/syntax page (2026.01) [V]; blog shows single-label WITH form, GA in 2026.02 [V] https://neo4j.com/blog/developer/vector-search-with-filters-in-neo4j-v2026-01-preview/
- Quantization: 2026.06 release notes: vector.quantization.type ('binary'), vector.default_search_expansion_factor (HFQ, preview then) [V] https://neo4j.com/release-notes/database/neo4j-2026-06/ ; leaves preview 2026.07 [V on 1].

## 8. SEARCH clause [V] https://www.neo4j.com/docs/cypher-manual/25/clauses/search
```
MATCH (m:Movie)
  SEARCH m IN ( VECTOR INDEX moviePlots FOR $q WHERE m.year > 1990 AND m.genre IN ['A','B'] LIMIT 10 ) SCORE AS s
RETURN m.title, s
```
One bound variable, one hop, one pattern part; in-index WHERE restricted (AND-joined, indexed filter props only; no OR/NOT/<>/list/string ops); LIMIT 0..2^31-1; SCORE 0..1; null query vector -> no rows (MATCH) / null (OPTIONAL MATCH). The page itself still says "Preview" while the 2026.02 notes say GA; treat as GA-with-stale-banner [V both]. The query vector may be a property of another matched node (`FOR snowWhite.embedding`) - useful for node-to-node kNN [V].

## 9. Constraints [V] https://neo4j.com/docs/cypher-manual/25/schema/constraints/create-constraints/
- Uniqueness (all editions; single/composite; node and rel).
- Existence `IS NOT NULL` (Enterprise, single property).
- Property type `IS :: STRING`, unions `IS :: STRING | LIST<STRING NOT NULL>`, `VECTOR<T>(n)` (2025.10), UUID (2026.08).
- Key `IS NODE KEY` / `IS RELATIONSHIP KEY` (composite ok).
- Endpoint/label-existence constraint types appear in SHOW CONSTRAINTS from 2026.02: NODE_LABEL_EXISTENCE, RELATIONSHIP_SOURCE_LABEL, RELATIONSHIP_TARGET_LABEL [V on 1]; their DDL is not on the constraints page (generated by graph types).

## 10. Graph types (schema-as-ontology) - EXISTS
- Overview [V] https://neo4j.com/docs/cypher-manual/current/schema/graph-types/ : Cypher 25 only, Enterprise, introduced 2026.02; page text still says Preview (GA from 2026.06 per notes). OPEN graph types: constrain only what is declared. New DB starts with empty graph type. Config `internal.dbms.graph_types` (default on).
- Commands [V] clauses page + 2026.02 notes: `ALTER CURRENT GRAPH TYPE SET | ADD | ALTER | DROP {...}`, `SHOW CURRENT GRAPH TYPE`, `... AS GRAPH` (2026.06/07; virtual graph with NodeElementType, NodeLabel, AnyLabel nodes and RELATIONSHIP_ELEMENT_TYPE, RELATIONSHIP_TYPE, IMPLIES relationships; needs SHOW CONSTRAINTS privilege) [V] https://neo4j.com/docs/cypher-manual/current/schema/graph-types/list-graph-types/
- Example grammar (from blog, preview-era) [V] https://neo4j.com/blog/developer/graph-type-schema-enforcement-made-easy-preview/ :
```
ALTER CURRENT GRAPH TYPE SET {
  (c:Crew => :Person { id :: STRING, name :: STRING NOT NULL }) REQUIRE c.id IS KEY,
  (:Crew)-[:ASSIGNED_TO => { since :: DATE }]->(:Ship)
}
```
`=>` = implied label(s), `&` joins several; relationships constrain source/target labels; ALTER requires restating the whole element; existing data must already conform; DROP removes enforcement not data. Syntax may have shifted by GA; the three manual pages with the final grammar were robots-blocked, so mark grammar [V-blog, preview-era].
- neo4j-admin import `--schema` accepts `ALTER CURRENT GRAPH TYPE SET/ADD/DROP/ALTER {...}` [V 2026.05, 2026.06 notes].
- GQL: graph types are the GQL schema mechanism; Cypher declares GG01 (open graph type) [V] https://neo4j.com/docs/cypher-manual/25/appendix/gql-conformance/

## 11. GQL conformance [V] https://neo4j.com/docs/cypher-manual/25/appendix/gql-conformance/
ISO/IEC 39075:2024; most mandatory features supported, some pending; GG01 declared. Mandatory property types BOOLEAN/FLOAT64/INTEGER64/STRING; optional DATE, DURATION, LIST, datetimes, POINT. Cypher-only: LOAD CSV, MERGE, CALL IN TRANSACTIONS, COLLECT/COUNT/EXISTS subqueries, MAP (GQL Record), VECTOR, dynamic labels/types/properties, comprehensions, indexes, constraints (GQL has graph types instead), hints, runtimes [V additional-cypher page]. Legacy `-[*]->`, shortestPath(), allShortestPaths() not GQL conformant [V].

## 12. Hooks for a sheaf / operad layer
(a) Stalks = typed vector/property spaces on nodes. VECTOR<FLOAT32>(n) property + `IS :: VECTOR<...>(n)` type constraint gives a per-label stalk with enforced dimension (Enterprise; Community falls back to LIST + vector index). Graph type element types `(c:Crew => :Person {...})` assign the stalk's typed fibre per label and `=>` gives the label-implication order (a poset of open sets / base-space refinement). Dim <= 4096; vector coordinate types give a typed grading.
(b) Restriction maps on relationships. Relationship properties may be VECTOR/LIST (relationship vector indexes under vector-2.0 prove vector rel properties are supported [V]; Community: LIST). A restriction map of matrix shape can only be stored flattened (VECTOR has no element access, no nested lists; LIST of LIST not storable as property [V, vector page: "Lists nesting VECTOR can't be stored"; GQL conformance: LIST inner type cannot be LIST]). So store matrices as flat FLOAT32 vector of length m*n plus dims in typed props, or apply learned maps outside the DB. Cypher has no matrix multiply; `vector_distance`, `vector_norm`, `vector.similarity.*`, and list `reduce()` / `FOR` / comprehension are the arithmetic available. Edge type constraints (source/target label) from graph types type the maps' domain/codomain.
(c) Consistency checks as queries. For each edge compute `vector_distance(restrict(u), v, EUCLIDEAN)` / COSINE; `LET` + `FILTER` + `GROUP BY` for residuals; quantified path patterns with group variables and `ACYCLIC`/`TRAIL` path modes enumerate cycles/triangles for cocycle (H^1-style) checks; `WHEN/ELSE` to branch on defect class; `CALL ... IN CONCURRENT TRANSACTIONS DISJOINT BY` to write residuals at scale; `SEARCH` (kNN, in-index filtered) to find candidate overlaps/gluing partners; SHOW CURRENT GRAPH TYPE AS GRAPH to query the schema itself as a graph.
(d) Composition of graph-shaped skills. `NEXT` is explicit sequential composition (typed by returned columns = morphism interface; scoping like WITH), `WHEN` is coproduct/branching, `UNION` is sum, `CALL (x) {...}` is parameterised sub-skill with explicit imports, CALL IN TRANSACTIONS is batched effectful composition. Composed pieces must agree on column names - a natural operadic arity/colour typing, but it is checked at query run/plan time, not by a user-visible type system.
(e) Schema-as-ontology enforcement. Graph types (GA 2026.06, open, Enterprise) + NODE KEY/UNIQUE/NOT NULL/type/VECTOR-dim constraints enforce typed stalks and edge endpoint labels at write time; `SHOW CURRENT GRAPH TYPE AS GRAPH` reflects the ontology as a queryable graph. Limits: open-world only (closed types not offered in the preview [V]); no cardinality or path-level (cocycle) constraints; no cross-element invariants, so sheaf gluing laws must be checks-as-queries, not constraints.
Cautions: SEARCH requires an index per label/property pair; index results are not visible inside the writing transaction; Cypher 25 only; dynamic labels defeat static planning (scan+filter) [V].
