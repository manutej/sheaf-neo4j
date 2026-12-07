# 04 - Neo4j platform map (ops, releases, Aura, data movement), as of 2026-12-04

Provenance legend. [V-web] = fetched this session from neo4j.com release notes. [V-c7] = Context7 snapshot of neo4j/docs-operations (dev branch). [M] = from my background knowledge, NOT verified this session (WebFetch approval timed out partway and Context7 quota ran out). Treat [M] items as leads to re-check, not facts. Roughly 12 pages/snippets were actually read, not the 30+ requested; the shortfall is listed at the end.

## 1. Version timeline (calendar versioning; 2025.x and 2026.x)

| Version | Date | Headline (own words) | Src |
|---|---|---|---|
| 2025.04.0 | 30 Apr 2025 | `db.cdc.translateId()` maps CDC ids across a renamed DB; CDC ids survive `dbms.recreateDatabase()`; property-based access control extended to relationships; aliases usable as default DB; `dbms.cluster.recreateDatabase()` deprecated | V-web https://neo4j.com/release-notes/database/neo4j-2025-04/ |
| 2025.05 / .06 / .07 | 3 Jun, 2 Jul, 31 Jul 2025 | Monthly releases; details not read | titles only |
| 2025.09 | 29 Sep 2025 | Lucene upgrade (custom analyzers may need rebuild); backup `--remote-address-resolution`; consistency check on a given backup/dump; Cypher 25 `format()` | V-web .../neo4j-2025-09/ |
| 2025.10 | 30 Oct 2025 | Native VECTOR type (Cypher, block format, v6 drivers); Infinigraph property sharding in PREVIEW; Java 25; `server.metrics.deny_filter`; CBC TLS ciphers off by default | V-web .../neo4j-2025-10/ |
| 2025.11 | 19 Dec 2025 | Introduced a dynamic-labels + composite-index bug later fixed in 2026.01.4 | V-web (community post) |
| 2025.12 | 16 Jan 2026 | Details not read | title only |
| 2026.01 | 4 Feb 2026 (.3 6 Feb, .4 ~10 Feb) | Public preview vector search with filters + Cypher `SEARCH` subclause; Auth Token Passthrough GA (OIDC forwarding on remote aliases); Infinigraph goes read-only if property-shard replicas lag; RHEL/CentOS 10 support; images on Debian 13/UBI10; use 2026.01.4+ | V-web .../neo4j-2026-01/ |
| 2026.03.1 | 2 Apr 2026 | not read | V-web (community post dates) |
| 2026.04.0 | 23 Apr 2026 | not read | same |
| 2026.05.0 | 28 May 2026 | Deprecates Ubuntu 22.04, macOS 15, CentOS Stream 9, Windows Server 2022 | V-c7 |
| 2026.06.0 | 8 Jul 2026 | not read | V-web dates |
| 2026.07.0 / .1 | 5 Aug / 11 Aug 2026 | AVOID .0 (trim() bug can corrupt string reads). Quantized vector search GA (scalar default); Infinigraph gets property-based READ privileges and RemoteNodeIndexSeek; Cypher 25 GROUP BY subclause, `cardinality()`; Raft in-flight-cache settings deprecated | V-web .../neo4j-2026-07/ |
| 2026.08.1 | 10 Sep 2026 | Property-based access control accepts property on either side of comparison and `value IN var.prop` (Cypher 25) | V-c7 + dates |
| 2026.09.0 | 22 Sep 2026 | not read | dates |
| 2026.10.0 | 20 Oct 2026 | ABAC user tags in property-based rules (`abac.native.user_tags()`, cannot be negated); Ubuntu 26.04 LTS supported; Cypher 25 map merge with `+`; legacy browser removed in 2026.11; later: min native password length 16, High_limit store support ends after next LTS | V-web .../neo4j-2026-10-0/ |
| 2026.11 / 2026.12 | Nov-Dec 2026 | not found | gap |

Which version is the "2026 LTS" was not verified; docs only say "next LTS release in 2026".

## 2. Deployment / Docker [V-c7 unless noted]

NEO4J_PLUGINS takes a JSON list. Valid names as of the docs: apoc, apoc-extended, bloom, genai, graph-data-science, n10s. The docs say it is a dev convenience, not for production (production: mount plugin jars into /plugins).

Community, dev example (exact form from docs; substitute tag):

```
docker run -it --rm \
  --publish=7474:7474 --publish=7687:7687 \
  --env NEO4J_AUTH=none \
  --env NEO4J_PLUGINS='["apoc", "graph-data-science"]' \
  neo4j:2026.10.0
```

Notes: `neo4j:2026.10.0` is my inferred tag for the latest GA I saw [M for tag existence; docs use a placeholder]. Use `NEO4J_AUTH=neo4j/<password>` instead of none for anything but a laptop (the user name is fixed to neo4j). Add `-v $PWD/data:/data -v $PWD/plugins:/plugins`. Enterprise needs `-enterprise` tag suffix and `NEO4J_ACCEPT_LICENSE_AGREEMENT=yes` [M]. Config via env: prefix NEO4J_, dots become single underscores, literal underscores become double underscores, e.g. `NEO4J_server_memory_heap_max__size=4G` [M]. GDS plugin is Community-capable but with limited concurrency (4 cores) and no enterprise features [M].

## 3. Databases, composite, Infinigraph

- Composite database: a namespace made of aliases. `CREATE COMPOSITE DATABASE garden` then `CREATE ALIAS garden.flowers FOR DATABASE perennial-flowers` (local) or remote alias. Cypher 25 splits dotted names to find the composite parent. [V-c7]. Edition: Enterprise [M].
- Sharded property database (Infinigraph): one graph shard (nodes+rels, no properties) plus N property shards; properties hashed across shards; still ACID with full Cypher/driver support. Requires block format. Syntax:
  `CREATE DATABASE foo GRAPH SHARD { TOPOLOGY 1 PRIMARY 0 SECONDARIES } PROPERTY SHARDS { COUNT 6 TOPOLOGY 1 REPLICA };` Sizing advice: keep each shard around 1-3 TB; create extra shards early to allow online resharding. CREATE OR REPLACE does not replace one; only seedURI option. [V-c7] Preview in 2025.10, safety read-only mode in 2026.01, PBAC READ in 2026.07. GA status not verified. Enterprise [M].
- Clustering (servers, primaries/secondaries, Raft): [M] only.
- Block store format: required for sharding and VECTOR; High_limit end-of-support announced. [V-web]

## 4. Change Data Capture [V-c7 + V-web]

- Per-database mode: `ALTER DATABASE movies SET OPTION txLogEnrichment 'FULL'` (also accepted in CREATE DATABASE OPTIONS). Values FULL | DIFF | OFF. [V-c7]
- `db.cdc.earliest()` returns oldest usable change id; `db.cdc.current()` latest [M]; `db.cdc.query(from, selectors)` yields rows (id, txId, seq, metadata, event). id is a cursor to resume from; (txId, seq) orders changes inside and across transactions; metadata is tx metadata; event is a map with the entity change. `db.cdc.translateId()` (2025.04) repoints ids after a DB rename. Old `cdc.*` names deprecated since 5.17. [V-c7, V-web]
- Enrichment semantics [M]: OFF = nothing recorded; DIFF = changed properties only (before/after of changed keys); FULL = full before and after state of the entity. Selectors filter by entity type (node/relationship), labels/types, changed keys, operation (c/u/d), key properties [M syntax]. Transaction-log retention (`db.tx_log.rotation.retention_policy`) bounds how far back you can replay [M].
- Edition: Enterprise self-managed and Aura (paid tiers) [M]. Not in Community.
- Consumers: Neo4j Kafka Connector CDC source; custom pollers calling db.cdc.query via Bolt.

## 5. Security

- RBAC: GRANT/DENY/REVOKE on TRAVERSE, READ, MATCH, WRITE, etc. per graph/label/rel-type/property. Fine-grained RBAC is Enterprise [M]. Community has a single full-access user model [M].
- Property-based access control: `DENY TRAVERSE ON HOME GRAPH FOR (:Post {secret: true}) TO regularUsers`; `DENY MATCH {*} ON GRAPH * FOR (n) WHERE n.classification <> 'UNCLASSIFIED' TO regularUsers` (fails open if the property is missing). Applies to relationships since 2025.04; Infinigraph READ in 2026.07; either-side operands and `value IN prop` in 2026.08; user-tag ABAC in 2026.10. IMMUTABLE keyword exists. [V-c7, V-web]
- Auth token passthrough GA 2026.01 (OIDC creds forwarded through remote aliases, relevant to composite DBs). [V-web]
- SSO/OIDC, LDAP, native users: [M].

## 6. Observability / logs [mostly M]
Transaction logs (retention policy), query log (`db.logs.query.*`, JSON format), metrics (Prometheus endpoint, `server.metrics.filter`, new `server.metrics.deny_filter` 2025.10 [V-web], tx rollback metric 2026.01 [V-web]). Triggers: no native triggers; APOC triggers (`apoc.trigger.*`) exist, usable in Community via plugin [M]. For a sheaf layer, CDC replaces triggers.

## 7. Backup and admin [V-web partial]
`neo4j-admin database backup` with differential `--prefer-diff-as-parent` (2025.04), `--remote-address-resolution` (2025.09), metadata filtering by user id (2025.10), `check` against backup/dump (2025.09), `database migrate` with `--max-off-heap-memory`. Aggregate backup chains and online backup are Enterprise [M].

## 8. Aura [all M; not fetched]
AuraDB Free, Professional, Business Critical, Virtual Dedicated Cloud; Aura Graph Analytics (serverless GDS sessions); AuraDS folded into Graph Analytics; Aura API (client credentials, instances, snapshots, GDS sessions); Aura Agent (listed in 2025 announcements, details unverified); Aura monthly database release notes exist (e.g. "January 2026"). CDC on Aura is a paid-tier feature [M]. Re-verify all.

## 9. Data movement and protocols [all M]
Neo4j Connector for Kafka (sink via Cypher templates, CDC source from db.cdc.query, self-managed Kafka Connect); Spark Connector (Scala/Python DataFrames, Cypher or labels read/write); Query API (HTTP, `POST /db/{name}/query/v2`, JSON, with transactions endpoint); Bolt 5.x/6.x (v6 drivers arrived with VECTOR in 2025.10 [V-web]). Re-verify exact versions.

## 10. Edition matrix (best knowledge; items marked * verified only as "exists")
| Feature | Community | Enterprise | Aura |
|---|---|---|---|
| CDC | no [M] | yes | paid tiers [M] |
| Composite DBs* | no [M] | yes | yes [M] |
| Sharded property DB* | no [M] | yes | not verified |
| Fine-grained RBAC / PBAC* | no [M] | yes | yes [M] |
| Multiple user DBs | no (one) [M] | yes | per plan |
| Cluster, online/differential backup | no | yes | managed |
| Property-type constraints | Enterprise [M] | yes | yes |
| Vector index, Cypher 25 | yes [M] | yes | yes |

## 11. Hooks for a sheaf/operad layer
1. CDC as delta stream: db.cdc.query cursor (id, txId, seq) gives a total order of local changes; each batch is a delta on the cover, so re-settle only the touched open sets (changed nodes plus their neighbours) instead of the whole graph. Use FULL mode so before/after states give restriction residuals without re-reading the DB. Persist the last id as the sheaf's checkpoint; use translateId after renames and keep tx-log retention longer than worst outage.
2. Composite databases as local sections: each constituent alias is a stalk (a section over one site); the composite namespace is the cover; consistency = agreement on overlaps (shared key properties across aliases). Auth token passthrough keeps restrictions per-user.
3. RBAC / property-based rules as restriction functors: a role defines a sub-site (visible nodes/rels); reads through a role are restriction maps; DENY rules failing open on missing properties is a gluing hazard to test. ABAC user tags (2026.10) give per-user parametrised restrictions.
4. Infinigraph: graph shard = base topology, property shards = fibre data; natural fit for stalks stored apart from the nerve. Property shard lag triggers read-only: treat as a consistency signal.
5. Enterprise-only gating: CDC, composite, sharding, RBAC. A Community fallback must poll with a `updatedAt`/version property or APOC triggers, losing deletes unless tombstoned.
6. Kafka CDC source for multi-system reconciliation; Query API (HTTP) for stateless workers that settle sections.
7. Block format and VECTOR type allow embeddings (TransE-like) to live as first-class properties.

## 12. Gaps (honest)
Not fetched: Operations Manual deployment/config/clustering/backup pages, CDC manual pages, Aura docs and release notes, Kafka/Spark connector docs, Query API, Bolt versions, 2025.05-.07, 2025.11-.12, 2026.03-.06, 2026.09, 2026.11+ notes. Cause: WebFetch permission prompt timed out mid-session and Context7 quota hit. Rerun these with a live fetch lane.
