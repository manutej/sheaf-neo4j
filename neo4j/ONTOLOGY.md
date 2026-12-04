# Sheaf Graph — law ontology v1 (operadic decomposition, depth ≤ 3) · 4 Dec 2026

A coherence and composition layer for Neo4j context graphs, over the **unmodified** sheaf-core (linked as a library,
`sheaf_cli::v1`). It fills the gaps the Neo4j research lanes found (`RESEARCH/`): Neo4j's skill and decision-trace
graphs have threshold gates (grounding ≥ 0.9, coverage ≥ 0.6), YAML skill graphs with no composition algebra, and
entity resolution with no check that overlapping facts agree. Here every one of those becomes a law with a witness.

```
cohere : PropertyGraph × SheafSchema × SkillAlgebra → CoherenceReport × Effects
```

Tiers. **R** = a named test in this crate (`rust/sheaf-graph/tests/*.rs`) · **X** = exhaustive over a stated bounded
domain (every input up to the bound, not a sample) · **S** = sampled property test (seeded; says nothing about inputs it
did not draw) · **C** = inherited sheaf-core law, cited by its test name · **P** = product policy (stated, not derived) ·
**B / H** = Bend proof / Haskell QuickCheck under the same ID — **TARGET** on this base: Bend 2 and GHC could not run in
the build workspace; they run on the Mac per the Touchstone protocol · **HOLE** = recorded gap.

Wording carried everywhere (sheaf-core ADR-008): *certified residual, numerical policy — never "proof"* for anything
floating-point.

## The tree

```
1  cohere
├─ 1.1 ingest        : JSONL → PropertyGraph
├─ 1.2 type          : SheafSchema × PropertyGraph → TypedSchema
├─ 1.3 compile       : PropertyGraph × TypedSchema → CoordSheaf            (depth-3 subtree)
│   ├─ 1.3.1 stalk     : node ↦ ⊕ coordinates of its labels
│   ├─ 1.3.2 restrict  : relationship ↦ one 1×1 row pair per agree-pair
│   └─ 1.3.3 encode    : property value ↦ ℝ (affine / ordinal / boolean)
├─ 1.4 fill          : CoordSheaf → CoordSheaf × Extension                 (harmonic extension, core)
├─ 1.5 analyze       : CoordSheaf → core Report                             (core)
├─ 1.6 localize      : core Report → Obstructions                           (relationship-level blame)
├─ 1.7 gate          : PropertyGraph × Delta → Verdict
├─ 1.8 operad        : Skill × Hole × Skill → Skill                         (typed wiring-diagram operad)
├─ 1.9 skill-sheaf   : Skill → CoordSheaf                                   (the bridge functor)
├─ 1.10 drift        : Skill × Run → DriftReport                            (run = local section)
└─ 1.11 emit         : … → Cypher 25 text + JSON files
```

## Local laws (per node)

**1.1 ingest** (APOC `apoc.export.json.all` JSONL, or the APOC-free Cypher in `cypher/export.cypher`, same shape)
- N1 total: every non-blank line becomes a node or a relationship, or a named `IngestError{line, reason}`; nothing is
  silently dropped. (R `ingest_rejects_and_names_bad_lines`)
- N2 canonical: nodes sorted by id, relationships by id; duplicate ids refused. (R `ingest_is_canonical`)
- N3 closed: every relationship endpoint is an ingested node, else refused by name. (R `ingest_rejects_dangling`)

**1.2 type** (`sheaf-schema/v1`)
- T1 every agree-pair names a coordinate that exists in the stalk of the declared `from`/`to` label. (R `schema_rejects_unknown_coord`)
- T2 gains finite and non-zero; ordinal tables finite; affine `scale` has lo < hi. (R `schema_rejects_bad_gain`)
- T3 a relationship type with no rule contributes no rows (it is topology Neo4j keeps, not a consistency claim). (P)

**1.3 compile**
- C1 one 1-dim core node per (graph node, coordinate) that takes part in at least one row; ids `"<nodeId>.<coord>"`
  (coordinate names may not contain '.' or '#', so the id is injective). A coordinate in no row carries no consistency
  claim and is left out. (R `compile_rows_match_hand_count`)
- C2 one core edge per (relationship, agree-pair) whose endpoint labels match the rule, with `Fu=[[g_u]]`,
  `Fv=[[g_v]]`, label `"<relId>#<k>"`; (δx)_e = g_v·x_v − g_u·x_u. (R `compile_rows_match_hand_count`)
- C3 grouping invariance: the coordinate-split complex equals the node-grouped complex (stalk = ⊕ coordinates, rows =
  selection rows) up to a permutation of bases, so Hᵏ, energy and per-relationship discord are the same either way.
  Proof sketch: each row has exactly one nonzero on each side, so δ is the same matrix under the coordinate basis;
  coordinates in no row add free dimensions to the grouped H⁰ only. Stated: H⁰_grouped = H⁰_split + #coordinates in no
  row, H¹ and energy equal. (X `grouping_invariance_exhaustive`: every graph on 2–3 nodes with stalk dims in {1,2} and
  1–2 relationships (multisets of ordered pairs u≠v), every agree-pair choice, gv ∈ {1,2}, gu = 1 — 4,512 cases, both
  encodings through the core.)
- C4 labels injective: `(relId, k)` ↦ label is injective. (R)
- C5 multi-label nodes: stalk = union of its labels' coordinates, deduplicated by coordinate name; a coordinate declared
  twice with different encoders is a type error. (R `multilabel_union_and_conflict`)
- 1.3.3 E-laws: affine encode is monotone and maps `scale` to [0,1]; ordinal encode is the table lookup; an unknown
  ordinal value is a missing coordinate plus a named warning, never a silent 0. (R `encode_laws`)

**1.4 fill**
- F1 boundary = exactly the observed coordinates; interior = the missing ones. (R)
- F2 boundary values unchanged by the fill. (C `extension_minimises_energy` + R `fill_keeps_boundary`)
- F3 `unique` ⇔ H⁰(X,B;F) = 0. (C `relative.rs::pinning_kills_sections_and_detects_unpinned_parts`)
- F4 maximum principle when every row on a component has g_u = g_v: each filled value lies in [min, max] of the pinned
  values on its component. (S `fill_maximum_principle`, 256 seeded graphs; B/H TARGET)
- F5 nothing missing ⇒ fill is the identity (no core call). (R)
- F6 a missing coordinate on a component with no pin is reported `unique=false`, value 0 (minimum norm), and marked
  `ungrounded` — never presented as an inference. (R `ungrounded_fill_is_marked`)

**1.5 analyze** — inherited C laws (below). Interface: `options.top ≥ |E|` so `edges_by_discord` lists every edge with
discord > 0 (C has no test for this; R `top_covers_all_edges` checks it on a fixture with |E| > 10).

**1.6 localize**
- L1 relationship discord = Σ of its rows' core discord (exact sum of the core's per-row ‖w_e‖²). (R)
- L2 flagged ⇔ relationship discord > τ (`policy.tau`, default 1e-6). (P)
- L3 node blame = Σ discord of incident rows (the core's `nodes_by_incident_discord` grouped by graph node). (R)
- L4 a flag whose rows touch a filled coordinate is tagged `inferred`; one between observed values is `observed`. (R)
- L5 each flag carries the two raw property values and their encoded values, so a reader can check it by hand. (R)

**1.7 gate** (write-ahead check on a proposed delta: new/changed nodes and relationships)
- Γ1 empty delta ⇒ ADMIT, no flags. (R `gate_empty_delta_admits`)
- Γ2 ADMIT ⇔ no witness ∧ energy(base∪Δ) − energy(base) ≤ ε, where a witness is an `observed` flag in base∪Δ that
  touches an element of Δ and is new, or worse than the same relationship's discord in base (a delta may touch an old
  conflict without being blamed for it). (P; R `gate_laws_on_loan_deltas`)
- Γ3 a REJECT names every witness relationship and the coordinate pair. (R)
- Γ4 the gate never mutates base: the verdict is a function of (base, Δ, schema, policy). (R by construction: pure fn)

**1.8 operad** (typed wiring diagrams; a skill = an operation, a `hole` step = an input slot)
- O1 well-typed: unique step ids, unique port names per box, every wire joins equal types, every target fed by exactly
  one wire, step graph acyclic. `check` returns every violation, by name. (R)
- O2 closure: f, g well-typed ∧ interface(g) = interface(f.h) ⇒ f ∘_h g well-typed; mismatch ⇒ refused, nothing built. (X)
- O3 interface preserved: interface(f ∘_h g) = interface(f). (X)
- O4 unit: f ∘_h unit(interface(f.h)) ≅ f[h ↦ pass-through] and unit(I) ∘ f ≅ f. (X)
- O5 associativity: (f ∘_h g) ∘_{h/k} k' ≅ f ∘_h (g ∘_k k'). (X)
- O6 interchange: for distinct holes h₁ ≠ h₂ of f, (f ∘_{h₁} g₁) ∘_{h₂} g₂ ≅ (f ∘_{h₂} g₂) ∘_{h₁} g₁. (X)
  ≅ = equality of canonical normal forms (steps renamed by a deterministic topological order).
  X domain for O2–O6 (`tests/common/mod.rs::domain`, 498 skills): port types {A, B}; outer inputs i0 or i0+i1; one
  outer output o0; 0–2 hole steps with ports i0 → o0; every type-correct choice of source for every target among outer
  inputs and earlier steps. Counts: O2/O3 13,340 compositions built and 444,820 refused (each refusal an interface
  mismatch); O4 every skill and hole; O5 346,840 triples; O6 90,828 pairs.

**1.9 skill-sheaf** (the bridge: a skill compiles to a sheaf; composition compiles to gluing)
- K1 nodes = outer ports and step ports (1-dim, encoded by the port type's encoder); edges = wires with identity maps.
- K2 bridge law: H⁰ and H¹ of sheaf(f ∘_h g) equal those of the glued sheaf (sheaf(f) and sheaf(g) with h's ports
  identified with g's outer ports). Reason: substitution contracts the identity-map edges through the interface ports;
  contracting a tree edge with identity maps is a homotopy equivalence. (X `k2_bridge_law_exhaustive_through_the_core`:
  all 13,340 compositions of the O-domain, both sides through sheaf-core; R on the loan skills with opaque ports.)

**1.10 drift** (a run = values recorded at step ports, e.g. Neo4j `:TraceStep` rows)
- D1 a run that agrees on every wire has zero drift. (R)
- D2 drift is located: flagged wires are exactly the wires whose two recorded endpoint values differ (encoded). Direct
  oracle compares raw values without the core. (R `drift_matches_direct_oracle`)
- D3 unrecorded ports (branches not taken, missing logs) are filled by harmonic extension, `unique` reported per run. (R)

**1.11 emit**
- E1 no injection: property keys are backtick-quoted with backticks doubled; string values are emitted as JSON-escaped
  double-quoted literals; numbers via Rust's shortest round-trip repr; no string concatenation of user text into
  clauses. (R `cypher_escapes_hostile_keys`)
- E2 idempotent writeback: `MATCH … SET` / `MERGE` only; re-running yields the same graph. (P; Mac live check TARGET)
- E3 never deletes or detaches anything. (R: the emitter has no DELETE path; test greps the output)

## Interface laws (every edge)

  ingest→type       N1 ∧ N2 ∧ N3
  type→compile      T1 ∧ T2 (compile is total on typed input)
  compile→fill      boundary/interior partition of C1's nodes (F1)
  fill→analyze      the analyzed x has no missing entries; filled entries carry their provenance
  analyze→localize  top ≥ |E| ∧ row labels from C4 are parsed back injectively
  localize→gate     the gate compares two localize runs on the same schema and policy
  operad→skill-sheaf  K2
  skill-sheaf→drift   the run's pins use the same encoders as K1

## Global laws (with compose witnesses)

- G1 determinism: same inputs ⇒ byte-identical report.json and Cypher. ⇐ N2 ∧ C4 ∧ core v1 report determinism
  (C `v1_triangle_harmonic_share_is_one_third_and_report_is_deterministic`) ∧ BTreeMap everywhere. Direct: run twice,
  compare sha256 (R `audit_is_deterministic`). Same-host only (core G1 note: dense EVD under faer global parallelism).
- G2 soundness: the flagged relationships are exactly those whose summed squared row residuals (g_v·x_v − g_u·x_u)²
  exceed τ after encoding and filling. ⇐ C2 ∧ C3 ∧ L1 ∧ L2 ∧ top law. Direct oracle: recompute (g_v·x_v − g_u·x_u)² from raw
  properties with no core call (R `soundness_matches_direct_oracle` on the loan fixture and S on 256 random graphs).
- G3 no false positives: a graph whose agree-pairs all hold has zero flags and energy 0. ⇐ G2. (R + S)
- G4 fence: reads its inputs, writes only `--out`, opens no network connection. ⇐ the binary has no network code (the
  live Neo4j path is a separate, documented cypher-shell runbook). (R: grep test on the source)
- G5 composition is coherence-preserving: if f and g each have zero drift on runs r_f, r_g that agree on the shared
  interface, the glued run on f ∘_h g has zero drift. ⇐ K2 ∧ D1. (R on the loan skills)

## Inherited core laws (tier C, sheaf-core @ 825a23b, read-only)

d²=0 — `props.rs::d_squared_is_zero` · rank-nullity — `props.rs::rank_nullity_and_euler` · per-component H⁰ policy —
`known.rs::h0_policy_is_per_component_in_cohomology0` · relative H⁰ / extension — `relative.rs` (3 tests),
`harmonic.rs::extension_minimises_energy` · report determinism — `v1.rs::v1_triangle_harmonic_share_is_one_third_and_report_is_deterministic`.

## HOLES (recorded, not hidden)

- HOLE-N1 Bend/Haskell tiers are TARGETS: no Bend 2 / GHC in the build workspace. The X tier covers bounded domains
  only; the general statements of O2–O6 and K2 need the Bend proofs.
- HOLE-N2 F4 (maximum principle) is sampled (S), not exhaustive.
- HOLE-N3 the live Neo4j round-trip (export → audit → writeback) is a runbook for the Mac; Neo4j could not run in the
  build workspace (no Docker daemon; Maven Central and Neo4j downloads blocked by policy). E2 idempotence is unverified live.
- HOLE-N4 the Neo4j-side data models are from blog posts (no canonical schema published); the fixture follows
  `neo4j-agent-memory` / create-context-graph labels, cited in RESEARCH/03.
- HOLE-N5 τ and ε are policy; their scale depends on encoder choices. Reports echo both.
- HOLE-N6 floating point: all numerics carry the core's certified residuals; nothing here is a proof about floats.
