# Sheaf Graph — law ontology v1.2 (operadic decomposition, depth ≤ 3) · 5 Dec 2026

v1.1 = v1 after the independent review (`REVIEW.md`): every law now names a test that exists, states only what that
test establishes, and the review's findings are fixed (regressions in `tests/review_regressions.rs`) or recorded as HOLES.
v1.2 = after the reviewer's re-check: N1–N5 fixed (two-write ill-typed bypass, coordinate names, log-space holonomy,
component-witness matching, Γ3), with seven more regression tests — 56 tests in all.

A coherence and composition layer for Neo4j context graphs, over the **unmodified** sheaf-core (linked as a library,
`sheaf_cli::v1`). It fills the gaps the Neo4j research lanes found (`RESEARCH/`): Neo4j's skill and decision-trace
graphs have threshold gates (grounding ≥ 0.9, coverage ≥ 0.6), YAML skill graphs with no composition algebra, and
entity resolution with no check that overlapping facts agree.

```
cohere : PropertyGraph × SheafSchema × SkillAlgebra → CoherenceReport × Effects
```

Tiers. **R** = a named test in `rust/sheaf-graph/tests/` (exact function name given) · **X** = exhaustive over a stated
bounded domain · **S** = seeded samples (says nothing about inputs it did not draw) · **C** = inherited sheaf-core law,
cited by its test name · **P** = product policy (stated, not derived) · **B / H** = Bend proof / Haskell QuickCheck —
**TARGET**: neither could run in the build workspace · **HOLE** = recorded gap.

Wording carried everywhere (sheaf-core ADR-008): *certified residual, numerical policy — never "proof"* for floats.

## The tree

```
1  cohere
├─ 1.1 ingest        : JSONL → PropertyGraph
├─ 1.2 type          : SheafSchema × PropertyGraph → TypedSchema
├─ 1.3 compile       : PropertyGraph × TypedSchema → CoordSheaf            (depth-3 subtree)
│   ├─ 1.3.1 stalk     : node ↦ ⊕ coordinates of its labels
│   ├─ 1.3.2 restrict  : relationship ↦ one 1×1 row pair per agree-pair
│   └─ 1.3.3 encode    : property value ↦ ℝ | missing | ill-typed
├─ 1.4 fill          : CoordSheaf → CoordSheaf × Extension                 (harmonic extension, core)
├─ 1.5 analyze       : CoordSheaf → core Report                             (core)
├─ 1.6 localize      : core Report → Flags × ComponentConflicts × Blame
├─ 1.7 gate          : PropertyGraph × Delta → Verdict
├─ 1.8 operad        : Skill × Hole × Skill → Skill                         (typed wiring-diagram operad)
├─ 1.9 skill-sheaf   : Skill → CoordSheaf                                   (the bridge functor)
├─ 1.10 drift        : Skill × Run → DriftReport                            (run = partial section)
└─ 1.11 emit         : … → Cypher 25 text + JSON files
```

## Local laws

**1.1 ingest** (the shape of `neo4j/cypher/export.cypher`; APOC `apoc.export.json.all` JSONL has the same shape, but see HOLE-N7)
- N1 total: every non-blank line becomes an element or a named `IngestError{line, reason}`. (R `ingest_rejects_and_names_bad_lines`; duplicate and dangling errors carry line 0 — HOLE-N9)
- N2 canonical: sorted by id; duplicate ids refused (a numeric id 1 and a string id "1" are the same id). (R `ingest_is_canonical`)
- N3 closed: every relationship endpoint is a node, else refused by name; deltas may point into a base. (R `ingest_rejects_dangling`)

**1.2 type** (`sheaf-schema/v1`; unknown fields anywhere are refused)
- T1 every agree-pair names a coordinate of the declared `from`/`to` label. (R `schema_rejects_unknown_coord`)
- T2 gains finite non-zero; affine lo < hi; ordinal tables non-empty and finite. (R `schema_rejects_bad_gain`)
- T3 a relationship type with no rule contributes no rows (topology only). (P)
- T4 safe names: labels, property names, relationship types and coordinate names are non-empty with no backslash or control character,
  so they can be emitted as backtick-quoted identifiers that Cypher does not escape-interpret. (R `p1_5_names_with_backslashes_or_controls_are_refused`, `n2_coordinate_names_and_nested_maps_are_refused`)
- T5 no silent defaults: misspelt fields are errors, never defaults. (R `p2_9_unknown_fields_are_refused`)

**1.3 compile**
- C1 one 1-dim core node per (graph node, coordinate) that takes part in at least one row; ids `"<nodeId>.<coord>"`
  (coordinate names exclude '.' and '#'). A coordinate in no row carries no consistency claim. (R `compile_rows_match_hand_count`)
- C2 one core edge per (relationship, agree-pair) whose endpoint labels match, `Fu=[[g_u]]`, `Fv=[[g_v]]`, label
  `"<relId>#<k>"`; (δx)_e = g_v·x_v − g_u·x_u. (R `compile_rows_match_hand_count`)
- C3 grouping invariance: H⁰_grouped = H⁰_split + #coordinates in no row; H¹ and energy equal. Each row has one non-zero
  per side, so δ is the same matrix in the coordinate basis. (X `grouping_invariance_exhaustive`: 2–3 nodes, stalk dims
  {1,2}, 1–2 relationships over ordered pairs u≠v, every agree-pair choice, gv ∈ {1,2}, gu = 1 — 4,512 cases, both
  encodings through the core. Per-relationship discord is not compared there; it is implied by equal δ.)
- C4 labels injective and parsed back. (R `compile_rows_match_hand_count`)
- C5 multi-label union; a coordinate declared differently on two labels is an error. (R `multilabel_union_and_conflict`)
- E1–E3 encode: affine monotone onto [0,1] at its bounds; ordinal = lookup; absent/null = missing; anything present but
  unreadable (wrong JSON type, off-table ordinal, |raw| or |encoded| > 1e75) = **ill-typed**, recorded and reported,
  never treated as missing. (R `encode_laws`, `p1_3_gate_rejects_unreadable_values_in_the_delta`, `encoded_magnitude_is_bounded_too`)

**1.4 fill**
- F1 boundary = observed coordinates; interior = missing (ill-typed coordinates are interior *and* reported). (R `fill_keeps_boundary_and_grounds_from_neighbours`)
- F2 boundary values unchanged. (C `extension_minimises_energy` + R `fill_keeps_boundary_and_grounds_from_neighbours`)
- F3 uniqueness per filled value: `unique` ⇔ the value is the only minimiser. For scalar stalks with non-zero gains a
  component with ≥ 1 recorded value has trivial relative H⁰ (a section vanishing at one node vanishes along every
  edge); an unpinned component has H⁰ = 1 iff every cycle's gain product is 1 (trivial holonomy), else 0 — then the
  value 0 is forced, and unique. `unique` is computed from the gains as given, in log-magnitude and sign (exact up to a
  1e-9 tolerance on summed logs, no overflow on long chains); the core's dim H⁰(X,B;F) is a **numerical** rank and can
  differ on badly scaled gains — the report carries both and says which is which. On well-scaled inputs they agree:
  h0_relative = number of unpinned components with trivial holonomy. (R `p2_1_uniqueness_follows_holonomy_not_grounding`,
  `ungrounded_fill_is_marked_and_h0_relative_counts_unpinned_components`, `n3_holonomy_is_exact_on_long_gain_chains` (paths to 20,000 edges); C `relative.rs`)
- F4 maximum principle with equal gains per row: each grounded filled value lies in [min, max] of its component's
  recorded values. (S `fill_maximum_principle_sampled`, 256 graphs; the review added 5,932 checks with gains {1,3,−2} on
  cyclic multigraphs, 0 violations; B/H TARGET)
- F5 nothing missing ⇒ identity, no core call. (R `f5_nothing_missing_means_no_fill_and_no_core_call`)
- F6 an ungrounded value is reported with `grounded = false`, `decoded = null`, value 0 (minimum norm, or forced by F3). (R)
- F7 the core's `converged` flag is read; a non-converged solve is a warning on the report. (by construction; never observed false)

**1.5 analyze** — inherited C laws. Interface: `options.top ≥ |E|` (R `top_covers_all_edges`, |E| = 26). The product
asks the core for k = 1 and no null replicates: it reads H⁰/H¹, energy, discord and the extension only.

**1.6 localize**
- L1 relationship discord = Σ of its rows' core discord. (R `soundness_matches_direct_oracle_on_loan`)
- L2 flagged ⇔ relationship discord > τ. (P)
- L3 blame = Σ discord of incident rows, per graph node, recomputed from the core's per-row discord (Σ blame = 2·energy). (R `l3_blame_sums_incident_discord`)
- L4 `inferred` iff a row touches a filled value, else `observed`. (R `l4_l5_inferred_tagging_and_raw_values`)
- L5 each flag carries raw and encoded values for both ends. (R `l4_l5_inferred_tagging_and_raw_values`)
- L6 component conflict: a component whose fill energy exceeds τ with no observed flag in it is reported with its
  recorded values — a contradiction cannot dilute below τ by passing through many missing values. (R `p2_7_contradictions_cannot_dilute_through_missing_values`, 1,200-node path)
- L7 verdict: `coherent` ⇔ no flags ∧ no component conflict ∧ no ill-typed value ∧ energy ≤ ε. Exit 0 only then. (R `p2_7_…`, `p1_3_…`)

**1.7 gate**
- Γ1 empty Δ ⇒ ADMIT. (R `gate_laws_on_loan_deltas`)
- Γ2 ADMIT ⇔ no witness ∧ energy(base∪Δ) − energy(base) ≤ ε. Witnesses: an unreadable value on any schema coordinate
  of a Δ node (in a row or not), or any unreadable value new to the complex after Δ (so it cannot enter over two
  writes); an `observed` flag touching Δ that is new or worse (a relationship whose endpoints or type changed under the
  same id is new); a component conflict touching Δ whose energy exceeds every predecessor sharing a recorded
  coordinate by more than ε, or that has no predecessor. (R `gate_laws_on_loan_deltas`, `p1_3_…`, `n1_illtyped_value_cannot_enter_over_two_writes`,
  `p2_6_a_repointed_relationship_is_judged_as_new`, `p2_7_…`, `n4_touching_an_old_contradiction_is_not_blamed`)
- Γ3 every REJECT names something: its witnesses, or — when only the energy rule fires — the relationships whose discord
  rose, largest first (energy is their sum, so a rise always has one). (R `n5_every_reject_names_something`)
- Γ4 pure. (by construction)

**1.8 operad** (typed wiring diagrams; skills are operations, `hole` steps are the input slots)
- O1 `check` returns every violation by name and never panics: unique step ids, step ids free of '.', '$', backslash and
  control characters; unique port names; every wire joins equal types; every target fed exactly once; acyclic. (R `o1_check_names_every_violation`, `p1_1_check_never_panics_on_wires_into_unknown_boxes`)
- O2 closure: f, g well-typed ∧ h a **hole** of f ∧ interface(g) = interface(h) ∧ freshness (no step of f is named
  `h/<id of a step of g>`) ⇒ f ∘_h g well-typed; otherwise refused, nothing built. (X `o2_o3_closure_and_interface_exhaustive`; R `p2_3_and_p2_4_operad_names_and_holes`)
- O3 interface(f ∘_h g) = interface(f). (X)
- O4 unit: with `unit(B)` = the one-box diagram of box type B wired straight through, f ∘_h unit(h) equals f after
  renaming h/u ↦ h, and unit(f) ∘_u f equals f after stripping "u/". (X `o4_unit_laws_exhaustive`)
- O5 associativity, O6 interchange — on the nose: compose's deterministic `h/<id>` naming makes both sides equal after
  sorting (`normal()` sorts; it renames nothing, so ≅ here is equality, stronger than isomorphism). (X `o5_associativity_exhaustive`, `o6_interchange_exhaustive`)
  X domain (`tests/common/mod.rs::domain`, 498 skills): port types {A, B}; outer inputs i0 or i0+i1; one outer output
  o0; 0–2 hole steps with ports i0 → o0; every type-correct source choice. O2/O3 13,340 built, 444,820 refused (each an
  interface mismatch); O5 346,840 triples; O6 90,828 pairs. The review re-ran O2–O6 on a wider sampled domain
  (multi-port and zero-port holes, pass-through, fan-out, unconsumed outputs, three types): 0 failures.

**1.9 skill-sheaf**
- K1 nodes = typed port ends (`src:` what a box emits, `tgt:` what a box consumes); edges = wires, identity maps.
  Opaque types carry no stalk. (R)
- K2 bridge: H⁰/H¹ of sheaf(f ∘_h g) equal those of sheaf(f) ⊔ sheaf(g) glued at h. (X `k2_bridge_law_exhaustive_through_the_core`, 13,340; R `k2_holds_with_opaque_ports_on_the_loan_skills`)
  **What K2 does and does not say (REVIEW P2-2):** with every target fed once, each component of a skill sheaf is a
  star on a source end, so H¹ = 0 always and H⁰ counts typed source ends on both sides — K2 is a counting identity for
  this sheaf, and the exhaustive run cannot fail on H¹. It has content only once steps carry restriction maps between
  their inputs and outputs (HOLE-N8).

**1.10 drift** (a run = values recorded at port ends, e.g. from `:ReasoningStep` rows)
- D0 drift refuses a skill that fails `check`, a run recorded for another skill, any run key that names no port end of
  the skill, a run with no typed value, and a τ that is not finite and ≥ 0; recorded opaque ends are listed as
  "recorded, not checked". (R `p1_2_…`, `p2_8_drift_is_strict_about_its_inputs`, `drift_refuses_half_misspelt_runs_and_lists_opaque_ends`)
- D1 a run that agrees on every wire has zero drift. (R `drift_matches_direct_oracle_and_g5`)
- D2 a wire drifts ⇔ (x_to − x_from)² > τ on the encoded scale, after fill; with both ends recorded this is exactly
  the wires whose recorded values differ by more than √τ. (R `drift_matches_direct_oracle_and_g5` — fixture
  differences are ≥ 0.3, so `!=` and `> τ` agree there; a difference below √τ passes by policy)
- D3 unrecorded port ends are filled; `filled` lists grounded ones, `ungrounded` the rest. (R `drift_matches_direct_oracle_and_g5`)
- D4 an unreadable recorded value is reported (`illtyped`), and the verdict is not `faithful`. (R `p1_3_gate_rejects_unreadable_values_in_the_delta`)

**1.11 emit**
- E1 no injection: identifiers backtick-quoted with backticks doubled, and every identifier passes T4 (the loader refuses
  map-valued properties, whose keys would need quoting, and a user property named `sg_id`); string values are
  JSON-escaped double-quoted literals; user text never appears in a comment except reduced to printable ASCII; run ids
  given on the CLI must match `[A-Za-z0-9._:-]+`. (R `cypher_escapes_hostile_keys_and_never_deletes`, `p1_4_no_user_text_can_end_a_comment`, `p1_5_names_with_backslashes_or_controls_are_refused`)
- E2 idempotent for identical input (MATCH/MERGE/SET); a re-run under the same id marks that run's earlier
  obstructions `superseded` before writing new ones. (R `p2_10_rerun_supersedes_its_earlier_obstructions`; live check TARGET)
- E3 the emitter writes no DELETE/DETACH/REMOVE/DROP. (R `cypher_escapes_hostile_keys_and_never_deletes`, `emitters_load_and_skill_shapes`)
- E4 types: integers stay INTEGER (u64 above i64::MAX becomes FLOAT); numeric coordinates get `IS :: INTEGER | FLOAT`
  constraints. (R `cypher_literals_keep_integer_and_float_types`, `p2_12_huge_integers_are_not_emitted_as_cypher_integers`, `p1_6_constraints_admit_the_fixtures_integers`)

## Interface laws

  ingest→type       N1 ∧ N2 ∧ N3
  type→compile      T1 ∧ T2 ∧ T4 ∧ T5 (compile is total on typed input)
  compile→fill      boundary/interior partition (F1); ill-typed coordinates carried forward, not dropped
  fill→analyze      no missing entry in x; provenance kept per value
  analyze→localize  top ≥ |E| ∧ C4 labels parse back
  localize→gate     both audits on the same schema and policy; rels compared by (id, start, end, type)
  operad→skill-sheaf  K2 (counting identity today, see above)
  skill-sheaf→drift   the run's pins use the same type encoders as K1

## Global laws

- G1 determinism: same inputs ⇒ byte-identical report.json and writeback.cypher (same host). (R `audit_is_deterministic` in
  process; the review confirmed byte identity of both files across CLI runs and with reversed input lines)
- G2 soundness: the flagged relationships are exactly those whose summed squared row residuals exceed τ after encoding
  and filling. (R `g2_independent_oracle_on_loan` — reads the JSONL and schema as plain JSON, shares no product code,
  covers the 23 relationships whose ends are recorded; R `soundness_matches_direct_oracle_on_loan` and S
  `soundness_and_no_false_positives_sampled` check the core path through the product's own compile and fill)
- G3 no false positives: a graph whose agree-pairs all hold has no flag and zero energy. (S `soundness_and_no_false_positives_sampled`)
- G4 fence: no network code. (R `fence_no_network_code`)
- G5 composition preserves faithfulness: faithful runs of f and of g that agree on h's interface glue to a faithful
  run of f ∘_h g. Follows from compose fusing exactly the identity wires through the interface — not from K2, which is
  a statement about dimensions only. (R `g5_glued_faithful_runs_are_faithful`)

## Inherited core laws (tier C, sheaf-core @ 825a23b, read-only; 70/70 green on rustc stable 1.97)

d²=0 — `props.rs::d_squared_is_zero` · rank-nullity — `props.rs::rank_nullity_and_euler` · per-component H⁰ policy —
`known.rs::h0_policy_is_per_component_in_cohomology0` · relative H⁰ / extension — `relative.rs` (3 tests),
`harmonic.rs::extension_minimises_energy` · report determinism — `v1.rs::v1_triangle_harmonic_share_is_one_third_and_report_is_deterministic`.

## HOLES

- HOLE-N1 Bend/Haskell tiers are TARGETS; X covers bounded domains only.
- HOLE-N2 F4 is sampled, not exhaustive.
- HOLE-N3 live Neo4j round-trip is a runbook for the Mac (no Docker daemon, Neo4j downloads blocked here): E2 live,
  and whether `IS :: INTEGER | FLOAT` is accepted on the target version, are unverified.
- HOLE-N4 Neo4j publishes no canonical decision-trace schema; the fixture follows blog-post labels (RESEARCH/03).
- HOLE-N5 τ and ε are policy and depend on encoder scale; reports echo both.
- HOLE-N6 floats: certified residuals only.
- HOLE-N7 APOC export ids vs the writeback's `coalesce(sg_id, elementId)` rule: unverified; use `export.cypher`.
- HOLE-N8 K2 is a counting identity until steps carry input→output restriction maps.
- HOLE-N9 duplicate-id and dangling-endpoint errors report line 0.
- HOLE-N10 cost: the core's dense path is cubic per component — measured by the review (ring, release): 1,000 nodes
  0.4 s, 2,000 6 s, 4,000 24 s; `gate` runs two audits. Not yet split per component or bounded in the CLI.
- HOLE-N11 skill persistence (`skill-cypher`) is MERGE-only: steps and wires of an earlier version of a skill remain.
- HOLE-N12 L6 skips a component that already has an observed flag, so a second diluted contradiction there is not named
  separately; `recorded` lists every recorded value of the component, not a minimal contradicting subset.
- HOLE-N13 writeback stores component conflicts and ill-typed values as JSON text on the run node, not as obstruction nodes.
- HOLE-N14 export re-reads `sheaf_*` properties written back onto user nodes, so the graph digest changes after a writeback.
- HOLE-N15 writeback matches each row with a full scan (`coalesce(x.sg_id, elementId(x))`) and inlines its data.
