# LANES — three parallel build lanes on sheaf-products (base: neo4j-coherence-layer @ a57eabd)

## 0. Before forking (orchestrator, ~3 min) — commit P0
Facts found in the repo that shape everything below:
- Working tree is dirty: `examples/bench.rs`, `src/{audit,engine,fact}.rs` are modified and uncommitted. Worktrees fork from HEAD and would not see them. Commit (or deliberately stash) first.
- `sheaf-chrono` dev-depends on `../../../sheaf-core/crates/sheaf-cli`. That only resolves if each worktree sits directly under `/home/claude/` (e.g. `/home/claude/wt-a`, `wt-b`, `wt-c`). Anywhere else, `cargo test` fails to resolve.
- `Fact` is `#[serde(deny_unknown_fields)]`. Provenance cannot be a new field; it must live in `Fact.source` (grammar in 1.2).
- `neo4j/v2/spec.json` is checked by `spec-check` (K1–K9: depth ≤ 3, every node ≥ 1 local law, executed-tier laws name an existing test fn). It is a shared file; lanes write fragments, the orchestrator folds them in.
- Only `target/debug` exists; the first `cargo test --release` in each lane is a cold build (budget a few minutes of the 25). Use `CARGO_TARGET_DIR=/tmp/lanes/target-{a,b,c}`.

P0 contents (the ONLY edit to shared files; after P0 no lane touches them):
1. `rust/sheaf-chrono/src/lib.rs`: add `pub mod ingest; pub mod overlay;`
2. Create stubs `src/overlay.rs` and `src/ingest.rs`, each exporting exactly
   `pub fn cli(args: &[String]) -> Result<(i32, String), (i32, String)>` (Ok = exit code + stdout; Err = exit code + stderr), stub returns `Err((1, "not implemented".into()))`.
3. `src/main.rs`: two arms above `"spec-check"`:
   `"overlay" => finish(sheaf_chrono::overlay::cli(rest))`, `"ingest" => finish(sheaf_chrono::ingest::cli(rest))`, one helper `finish` (print + exit), and the frozen USAGE lines:
   ```
   overlay <log.jsonl> <schema.json> [--v V | --sweep] --out overlay.json [--cypher out.cypher] [--html out.html]
   ingest  table   <data.csv|data.json> <mapping.json> <schema.json> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]
   ingest  triples <triples.jsonl> <mapping.json> <schema.json> --doc <text> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]
   ```
4. `mkdir neo4j/v2/lanes/` (fragment drop-zone).

## 1. Shared integration contract (frozen)

### 1.1 Read-only for all lanes
`src/{fact,view,engine,audit,gate,recall,spec}.rs`, `src/main.rs`, `src/lib.rs`, `Cargo.toml`, `Cargo.lock` (no new dependencies — offline-safe and no lockfile merge), all of `rust/sheaf-graph`, `sheaf-core`, `neo4j/fixtures/loan/*`, `neo4j/RESEARCH/*`, `neo4j/v2/spec.json`, existing `tests/*.rs`.
Consume these types by `use`, never re-declare them: `fact::{Fact, Log, Op, Stamp, FOREVER, assert, node, rel}`, `view::{as_of, breakpoints, Claim, Contest, Snapshot, View}`, `audit::{audit, AuditV2, Conflict, Flag, Fill, Recommendation}`, `gate::{gate, commit, Certificate}`, `recall::Recall`, `sheaf_graph::{schema::{load, check, encode, Schema}, graph::parse_lines, cypher::{lit, lit_str, checked_ident}}`.

### 1.2 Frozen wire formats
- F1 fact line: `Fact` JSONL as today (`id`/`tx` omitted on deltas; built with `fact::assert` / `fact::node` / `fact::rel`).
- F2 source grammar (`Fact.source`), the single carrier of provenance:
  - `cdc:<path>` (existing)
  - `csv:<path>#row=<n>;col=<name>` (row 1 = first data row)
  - `json:<path>#<json-pointer>`
  - `text:<doc-path>#char=<start>-<end>;sha=<first 12 hex of sha256 of the quoted span>`
- F3 `sheaf-triple/v1` line (input to B, emitted by C's extraction skill): `{"s","s_label","p","o","o_label"?,"span":{"doc","start","end"},"quote","extractor","confidence"}`. `o_label` present → relation triple; absent → property triple (`p` = prop, `o` = value).
- F4 `sheaf-mapping/v1` (B owns the type; C documents it): `{"format","tables":[{"file","label","id":"<col>|template","props":{"<prop>":{"col","type":"num|str|bool"}},"rels":[{"type","end_label","end_id":"<col>"}]}],"predicates":{"<p>":{"prop"|"rel"}}}`.
- F5 `sheaf-overlay/v1` (A owns; C documents): `{"format","schema_digest","log_digest","instants":[V…],"frames":[{"v","graph":{"nodes","rels"},"audit":<AuditV2 verbatim>}],"claims":[Claim + subject, attr, vf, vt]}`. `audit` is embedded untransformed.
- F6 exit codes as `main.rs` header: 0 ok/ADMIT · 2 conflicts/QUARANTINE · 3 invalid input · 1 usage.

### 1.3 File ownership (disjoint)
| Lane | Owns (create/modify) |
|---|---|
| A | `rust/sheaf-chrono/src/overlay.rs`, `tests/lane_a_overlay.rs`, `neo4j/viewer/**`, `neo4j/cypher/overlay-*.cypher`, `neo4j/v2/lanes/A.spec.json` |
| B | `rust/sheaf-chrono/src/ingest.rs`, `tests/lane_b_ingest.rs`, `neo4j/fixtures/ingest/**`, `neo4j/v2/lanes/B.spec.json` |
| C | `neo4j/plugin/sheaf-neo4j/**`, `rust/sheaf-chrono/tests/lane_c_plugin.rs`, `neo4j/v2/lanes/C.spec.json` |
Spec fragment shape: `{"nodes":[…],"laws":[…]}` in spec.json's own node/law schema, ids prefixed `A.`/`B.`/`C.`, parent `"1"`. Each lane: micro-commits (one task = one commit), message prefix `lane-A:` etc.

## 2. Lanes

### Lane A — Visualization
Goal: one overlay bundle (F5) rendered two ways — a single-file viewer, and the same overlay written into Neo4j as `Sheaf*` structure.
Ontology: A (lane) → A.bundle, A.viewer, A.neo4j (depth 2).

Tasks
1. `src/overlay.rs`: `pub fn build(log:&Log, schema:&Schema, schema_text:&str, instants:&[i64]) -> Overlay` — per instant: `view::as_of(.., View::All)` + `audit::audit`; `--sweep` uses `view::breakpoints` (cap 32). Serialize F5. Wire `cli`.
2. `src/overlay.rs`: `pub fn cypher(o:&Overlay, v:i64, run_id:&str) -> Result<String,String>` — MERGE-only writeback: `sheaf_block`, `sheaf_status` props on domain nodes; `(:SheafConflict {run, block, omega})-[:SHEAF_WITNESS]->` both witness nodes; `(:SheafClaim {fact, agent, source, quarantined})-[:SHEAF_CLAIMS]->` subject for contested and quarantined claims; `(:SheafFill)` for fills; first statement deletes the previous `Sheaf*` run. All identifiers via `checked_ident`, all literals via `lit`/`lit_str` (follow `sheaf_graph::cypher::writeback`).
3. `neo4j/cypher/overlay-queries.cypher`: 5 saved read queries (conflicts + witness pairs, contests, quarantined claims, fills, one block) for Browser/Bloom. Any styling syntax only if backed by a `"verified":"V"` atom in `RESEARCH/04-platform.atoms.jsonl`; otherwise omit.
4. `neo4j/viewer/template.html` (single file, inline SVG + JS, no CDN): graph canvas; block hulls; conflict edges with the witness pair highlighted; contested and quarantined claims as distinct node badges; fills dashed; valid-time slider over `instants`; left rail = numbered vertical steps (1 blocks, 2 conflicts, 3 witness pair, 4 contests, 5 quarantined, 6 fills) with hover-a-number-highlights-the-marks; click any mark → provenance card (fact id, agent, source, vf–vt).
5. `--html`: inject overlay JSON at the `/*__OVERLAY__*/` marker → `neo4j/viewer/index.html` generated from loan fixture (import graph.jsonl, commit delta-bad, delta-fix).
6. `tests/lane_a_overlay.rs` + `A.spec.json`.

Local laws
- `law_a_overlay_faithful` (A.bundle): every `frames[i].audit` equals `audit::audit` at that `v` byte-for-byte (`body()`), and every node/rel in `frames[i].graph` is in `as_of`. Test `law_a_overlay_faithful`.
- `law_a_marks_have_provenance` (A.bundle): every conflict witness, contested claim, quarantined claim and fill in the bundle resolves to ≥ 1 fact id present in the log, with non-empty `agent` and `source`. Test `law_a_marks_have_provenance`.
- `law_a_cypher_namespaced_idempotent` (A.neo4j): generated Cypher creates only labels/rel-types starting `Sheaf`/`SHEAF_`, sets only `sheaf_*` props on domain nodes, uses no bare `CREATE`, and `cypher(o,v,r) == cypher(o,v,r)`; a hostile id (backtick, quote, newline) round-trips through `lit_str` or is refused. Test `law_a_cypher_namespaced_idempotent`.
- `law_a_slider_total` (A.viewer): `instants` is sorted, deduplicated, equals `breakpoints` (capped), and has one frame each. Test `law_a_slider_total`.

Acceptance: `cargo test --release --test lane_a_overlay` green; `sheaf-chrono overlay … --sweep --out … --cypher … --html …` exits 0 on the loan log; index.html opens offline, slider changes the conflict set between pre- and post-`delta-fix` instants; quarantined `delta-bad` claims visible with source.
Do NOT: re-implement `as_of` or the audit in JS; start a Neo4j server; add a JS framework/build step; touch `sheaf_graph::cypher`; layout polish beyond a deterministic force/grid layout; restyle the v1 explainer.

### Lane B — Ingestion
Goal: tables and extracted triples become attributed fact deltas that can only enter the log through `gate`/`commit`, with the schema checked at mapping time.
Ontology: B → B.mapping, B.table, B.triples (depth 2).

Tasks
1. `src/ingest.rs`: `Mapping` (F4, `deny_unknown_fields`) + `check_mapping(&Mapping,&Schema) -> Vec<String>`: every mapped label is in `schema.labels` or flagged `"unmodelled": true`; every schema coordinate prop of a mapped label is either mapped or listed in `"absent"`; rel types exist in `schema.relations`. Violations → exit 3.
2. CSV reader (hand-written RFC 4180: quotes, escaped quotes, CRLF, embedded newline; ~60 lines, no crate) and JSON reader (array of objects, or JSONL).
3. `table`: row → `fact::node` + `fact::assert` per prop + `fact::rel` per rel, `source` per F2; typed coercion per mapping `type`, then `schema::encode` dry-run for coordinate props; failing rows go to `--rejects` as `{row, reason}`; never partially emitted.
4. `triples`: F3 line → facts; reject unless `doc[start..end] == quote` (char offsets) and `p` is in `mapping.predicates`; `source` = `text:` form with `sha`; `agent` = `--agent`; the extractor name and confidence go in the stdout report and rejects only (F2 is not extended).
5. Output: sorted by `(subject, attr, source)`, deduplicated by `content_id`; stdout = JSON report `{rows_in, facts_out, rejected, labels, unmodelled}`.
6. Fixtures `neo4j/fixtures/ingest/{orgs.csv, applications.json, mapping.json, memo.txt, triples.jsonl, triples-bad.jsonl}` on the loan schema (one row that contradicts `org-1` revenue so the gate quarantines it).
7. `tests/lane_b_ingest.rs` + `B.spec.json`.

Local laws
- `law_b_source_resolves` (B.table/B.triples): every emitted fact's `source` parses under F2 and dereferences to the exact cell / span whose value produced the fact. Test `law_b_source_resolves`.
- `law_b_rows_conserved` (B.table): `rows_in == rows_emitted + rows_rejected`; every reject has a reason; no row contributes facts and a reject. Test `law_b_rows_conserved`.
- `law_b_gate_only` (B): `ingest.rs` contains no log write (no `Log::append`, `stage`, `gate::commit`, no file open on a log path — asserted over the source text), and the contradicting fixture row run through `gate::gate` yields QUARANTINE while the clean rows ADMIT. Test `law_b_gate_only`.
- `law_b_deterministic_schema_closed` (B.mapping): same inputs → byte-identical delta; a mapping naming a label/relation outside the schema (and not `unmodelled`) is refused with exit 3 and emits nothing. Test `law_b_deterministic_schema_closed`.

Acceptance: test file green; `ingest table orgs.csv … | gate` → exit 0 for clean, 2 for the contradicting file; `ingest triples` rejects `triples-bad.jsonl` (span mismatch) with reasons; the committed bad delta appears as quarantined in `audit --view all` with a `csv:` source.
Do NOT: call an LLM or write an extractor (triples arrive extracted); infer schemas automatically; add the `csv` crate; handle Parquet/Excel/SQL; write the log; change `delta()` in main.rs; entity resolution beyond the mapping's id column.

### Lane C — Neo4j docs + skills plugin
Goal: a self-contained Claude plugin whose skills answer Neo4j questions only from cited research atoms and drive the sheaf-chrono CLI exactly as its USAGE states.
Ontology: C → C.atoms, C.skills, C.method (depth 2).

Tasks
1. Load the plugin-authoring skill available in the session (`cowork-plugin-management:create-cowork-plugin`) for the manifest/skill layout; scaffold `neo4j/plugin/sheaf-neo4j/` (manifest, `skills/`, `references/`). Do not guess the manifest shape.
2. C.atoms: copy `neo4j/RESEARCH/*.atoms.jsonl` and `*.md` byte-identical into `references/research/`; write `references/ATOMS-INDEX.md` (area → atom ids → one line), and `references/cli.md` = the USAGE block from `src/main.rs` (post-P0) verbatim + F2–F6.
3. C.method (meta-suite, each a committed artifact): `method/META-PROMPT.md` (meta-prompting: one typed-slot scaffold `{area, atoms[], task-shape, cli-verbs[], refusal-rule}` from which every skill is instantiated), `method/CRAFT.md` (meta-craft: definition of done per skill), `method/REVIEW.md` (meta-review: lenses + P1/P2/P3 findings, written after task 5 by reading the skills cold).
4. C.skills, instantiated from the scaffold: `neo4j-cypher`, `neo4j-gds`, `neo4j-genai-agents`, `neo4j-platform-ext` (docs engine: answer → cite `atom:<id>` + its `url`; atoms with `"verified":"S"` (4 of 77) must be labelled unverified; no atom → say so), and `sheaf-audit-gate` (import/audit/gate/commit/recall walkthrough on the loan fixture), `sheaf-ingest` (F3/F4, extraction prompt that emits `sheaf-triple/v1` with exact char spans), `sheaf-overlay` (F5, viewer + Cypher writeback).
5. `rust/sheaf-chrono/tests/lane_c_plugin.rs` (the typed contract; no Python validator) + `C.spec.json`.
6. Fix all P1 findings from `REVIEW.md`; leave P2/P3 listed.

Local laws
- `law_c_citations_resolve` (C.skills): every `atom:<id>` in any `SKILL.md` exists in `references/research/*.atoms.jsonl`; every Neo4j skill cites ≥ 3; every cited atom with `verified != "V"` sits on a line containing `unverified`. Test `law_c_citations_resolve`.
- `law_c_cli_matches_usage` (C.skills): every fenced `sheaf-chrono <verb> …` line uses a verb and only flags present in `main.rs` `USAGE` (read via `include_str!`). Test `law_c_cli_matches_usage`.
- `law_c_atoms_mirror_research` (C.atoms): sha256 of each `references/research/*` equals its `neo4j/RESEARCH/*` source. Test `law_c_atoms_mirror_research`.
- `law_c_skill_wellformed` (C.method): every skill dir has `SKILL.md` with `name` + `description` frontmatter, name == dir name, and a `Refusal` section; manifest parses as JSON. Test `law_c_skill_wellformed`.

Acceptance: test file green; 7 skills; META-PROMPT/CRAFT/REVIEW present with P1s closed; plugin dir has no reference outside itself (self-contained).
Do NOT: fetch live Neo4j docs or add facts not in RESEARCH; write an MCP server; reuse `tool/*.py`; document overlay/ingest flags beyond the frozen USAGE lines; publish/install the plugin; write more than ~80 lines per SKILL.md.

## 3. Global laws (root of the ontology; witnessed by lane laws)
- `law_g_provenance_total` — every element a user can see or load (overlay mark, ingested fact, skill claim) traces to an origin: fact id + agent + source (A), F2 source that dereferences (B), atom id + url (C). Witnesses: `law_a_marks_have_provenance`, `law_b_source_resolves`, `law_c_citations_resolve`.
- `law_g_gate_is_only_writer` — the log changes only through `gate::commit`; lanes A, B, C produce deltas, views and text, never log writes; quarantined claims stay visible and are never dropped. Witnesses: `law_b_gate_only`, `law_a_overlay_faithful`, orchestrator check M4.
- `law_g_contracts_frozen` — F1–F6 and the 1.1 files are identical before and after the lanes; derived artifacts are deterministic functions of (log, schema, inputs). Witnesses: `law_a_slider_total`, `law_b_deterministic_schema_closed`, `law_c_cli_matches_usage`, `law_c_atoms_mirror_research`, orchestrator check M1.

## 4. Merge order and coherence checks
Order: P0 → B → A → C (B has no upstream; A's demo gains B's quarantined ingest; C's tests read the final USAGE and reference both). With the ownership table every merge is conflict-free; a conflict means a lane broke 1.1 — reject that lane's offending commit rather than resolve by hand.

Orchestrator checks after the last merge
- M1 frozen: `git diff P0..HEAD -- rust/sheaf-chrono/src/{fact,view,engine,audit,gate,recall,spec,main,lib}.rs rust/sheaf-chrono/Cargo.* rust/sheaf-graph neo4j/RESEARCH neo4j/fixtures/loan` is empty.
- M2 `cd rust/sheaf-chrono && CARGO_TARGET_DIR=/tmp/lanes/target-main cargo test --release` — all prior suites + 3 lane suites green.
- M3 fold `neo4j/v2/lanes/{A,B,C}.spec.json` into `neo4j/v2/spec.json` (single writer), add the 3 global laws with the witness lists above, run `sheaf-chrono spec-check neo4j/v2/spec.json neo4j/ledger/ledger.jsonl rust/sheaf-chrono/tests ../sheaf-core` → exit 0 (K2 depth ≤ 3, K3, K5 acyclic witnesses, K6 test fns exist).
- M4 end-to-end thread: `import` loan graph → `ingest table` (fixture with the contradicting row) → `commit` (expect exit 2, quarantine) → `overlay --sweep --html --cypher` → the quarantined claim appears in overlay.json with a `csv:…#row=` source, and in the Cypher as a `SheafClaim` → `recall` on that subject/attr returns the accepted value with provenance.
- M5 plugin vs. reality: run each fenced command from `sheaf-audit-gate`, `sheaf-ingest`, `sheaf-overlay` skills against the fixtures; exit codes match what the skill says.
- M6 independent review: a fourth agent (not A/B/C) reviews the merged diff against sections 2–3; `grep -rn "\.py" ` over lane-owned paths returns nothing.

## 5. Not verified by this plan
No build was run (read-only, 6-minute box). Unchecked: whether `spec-check`'s K7/K8 accept new nodes without ledger rows; whether `gate` accepts deltas whose facts omit `id` exactly as `fact::assert` produces them (existing `delta()` path suggests yes); Neo4j Browser/Bloom styling syntax (deliberately left to verified atoms).
