# Law ontology v2 — operadic decomposition of Product 1 (depth 3), after three adversarial reviews (2 Nov 2026)

`audit : Corpus × Seed → Audit × Effects`. Laws attach at three depths: GLOBAL (root), INTERFACE (edge), LOCAL (node).
A global law ships only with its compose witness; a disagreement between the direct oracle and the derivation means an
interface law is missing. Tiers: B = Bend (kernel-checked) · H = Haskell QuickCheck under the same ID (exact Rational;
BLOCKED on this base: no haskell/ yet — every H below is a TARGET, not a receipt) · R = sheaf-core test, cited by name ·
I = fixture · P = product policy (stated, not derived) · HOLE = two oracles can disagree, recorded.

## The tree (11 nodes; edge colors named)

1  audit : Corpus × Seed → Audit × Effects                G1 determinism · G2 flag soundness · G3 no false positives · G4 baseline monotone · G5 fence
1.1  ingest   : Files → Graph                              N1 total and non-lossy: every [[link]]/parent becomes an edge or a named ingest error (I); N2 canonical: nodes sorted by id, edges a set keyed by (type,u,v), both adapters (I)
1.2  validate : Graph → ValidGraph                         V1 refuse unknown status/kind/endpoint/self-loop/DUPLICATE EDGE, item named (I → lift to B next)
1.3  fill     : ValidGraph → Spec × Extension              (depth-3 subtree; the fill stalk is 1-dim on topics)
1.3.1  pin        : ValidGraph → Boundary                   F2 every non-topic pinned at its (s, a) (I)
1.3.2  encode_fill: ValidGraph → FillSpec                   F1' MixedSpec encoder: 1-dim topic stalks, [[g]] rows on topic ends (B: TARGET, L1' not yet stated)
1.3.3  extend     : FillSpec × Boundary → Extension         F3 unique ⇔ H⁰(X,B;F)=0 (R: relative.rs tests `pinning_kills_sections_and_detects_unpinned_parts`, `empty_boundary_equals_absolute_h0_on_the_catalogue`); F4 boundary fixed: values[i].boundary ⇒ value == pin (R)
1.3.4  substitute : Spec × Extension → Spec                 F5 filled topic s ∈ [min, max] of pinned neighbours (maximum principle; H TARGET, R prop test TARGET); an edgeless topic gets 0 and unique=false
1.4  encode   : ValidGraph → Spec                          L1 sound · L3 count · L13 no self-loop · L14 endpoints in range (B)
1.5  analyze  : Spec → Report                              inherited R laws cited by TEST NAME (below); Product 1 runs it twice (fill spec, then substituted spec)
1.6  detect   : Report → Flags                             D1=L8 · D2=L9 · D3=L10 · D4=L11 · D5=L12 · D7=L15 levels pinned · D8=L16 discord = gap² (B); D6 discord(core) = (Δlevel)² on the status lattice (I: 210 cases, |diff| ≤ 1e-9); D9 post-fill rule on `about`/`related` edges touching a topic: flag ⇔ 16·(Δs)² > 0.5 with Δs real (P + H TARGET) — HOLE-1
1.7  verdict  : Report → Verdict                           1.7.1 quantize: Report → (zero: Bool, exact_pm, harm_pm) with zero := energy_xlx ≤ EPS and pm := ⌊1000·share⌋, gate ≥ 51 (P; H TARGET: rounding commutes with the threshold) — HOLE-2; 1.7.2 decode: L4–L7, L17 boundary rows (B). Product 1 note: w := δx (core A9) so harmonic ≡ 0 and only Consistent/Local are reachable; the four-way decoder serves products 3/6.
1.8  record   : Flags × Verdict × Report × CorpusHash × Extension → Audit   R1 flag map injective on labels (follows from N2); R2 audit carries format, corpus sha256, rule_hash = sha256(LAWS.bend L8–L17 text), law/proof hashes (I); R3 report written to disk ⊆ core Report (no `_tool`) (I)
1.9  diff     : Audit × Audit → Diff                       Δ3 new(prev, Nil) = Nil · Δ4 new(Nil, cur) = cur · Δ5 has_head (B); Δ2 new(a,a) = Nil (OPEN); Δ6 refuse unless both audits share format and rule_hash (I); key = label (type,u,v) — Bend Flag.edge:Nat is an index model and must become a label type before Δ2 is proven (HOLE-3)
1.10 emit     : Audit × Diff → Effects                     X1 exit 0 / 2 (new ≠ ∅) / 3 (invalid corpus) / 4 (selftest failed); X2 writes only out/{report.json, audit.json, flags.csv, summary.md, studio.html}; G5's effect signature lives here

## Interface laws (every edge)
  ingest→validate        N1 ∧ N2 (I)
  validate→fill          ≥ 1 pin and ≥ 1 topic, else fill is identity and unique := true by convention (I)
  validate→encode        I-1 validated_encodes_valid (B; corollary of L1, documentation value only) + L14 (B)
  fill→substitute        F4 boundary fixed (R) ∧ F5 range (H/R TARGET)
  encode→analyze         Edges.ok = True ⇒ core v1::parse accepts (I: every fixture parses) ∧ options.top ≥ |E| (I, computed) ∧ thread count pinned for the dense EVD (see G1)
  analyze→detect         edges_by_discord = exactly the edges with discord > 0 GIVEN top ≥ |E| (R: none asserts it — I fixture with |E| > 10 required); absence ⇒ 0
  analyze→verdict        exact + harmonic = 1 only up to 2·cert·‖x*‖/‖w‖ and only when hodge.converged (R: `hodge_components_orthogonal_and_sum` is on the dense path, NOT v1 — v1 bound is an I check); verdict.kind must gate on converged
  detect/verdict→record  labels injective (N2); Report color = exactly report.rs::Report (verdict is NOT computed inside analyze)
  record→diff            Δ6 same format + rule_hash
  diff→emit              exit code function of Diff only

## Global laws with compose witnesses (corrected)
  G1 determinism: same Corpus, Seed, thread count ⇒ byte-identical audit.json/report.json  ⇐ N2 ∧ R3 ∧ core v1 report determinism (R: `v1_triangle_harmonic_share_is_one_third_and_report_is_deterministic`) ∧ dense EVD/SVD run under faer GLOBAL parallelism in the v1 path (ADR-017 P-CONC-01 fixed m1 only) ⇒ cross-host identity is NOT derived: same-host only, or pin threads = 1, or raise a sheaf-core issue to pass Par::Seq in smallest_dense/svd_full. Direct oracle: rerun + sha256 (I).
  G2 flag soundness (lattice edges): flagged ⇔ statuses differ / level(src) ≠ assert_level  ⇐ V1 ∧ N2 ∧ L1 ∧ L14 ∧ (encode→analyze incl. top ≥ |E|) ∧ F4 ∧ D6 ∧ L8/L9. Direct: 210-case run (I).
  G2' flag soundness (topic edges): flagged ⇔ 16·(Δs)² > 0.5 with filled s  ⇐ F5 ∧ D9. Direct: topic fixture with a sub-threshold filled edge (I, TARGET). HOLE-1 stands until D9 has an H oracle.
  G3 no false positives: Consistent(Corpus) := equal statuses within every component ∧ claims assertive ⇔ source verified, hedged ⇔ unverified ∧ topics present ⇒ zero flags and verdict Consistent  ⇐ L10 ∧ L12 ∧ L15 ∧ extension energy 0 ⇒ every residual 0 (R: `extension_minimises_energy` + I) ∧ quantize(zero) ∧ L4. Direct: consistent fixture with ≥ 1 topic and ≥ 1 hedged claim on an unverified source (I).
  G4 baseline monotone: unchanged corpus ⇒ new = ∅ and exit 0  ⇐ Δ2 (OPEN) ∧ G1 ∧ Δ6 ∧ same Seed. STATUS: OPEN (ships without witness until Δ2 is proven on a label-keyed Flag).
  G5 fence: reads corpus, links sheaf-cli as a library, writes only out/  ⇐ effect signature in interface.lock (NOT YET EMITTED) ∧ hook guard. STATUS: OPEN; current runtime (Python) spawns a subprocess and violates the language policy.

## Core laws inherited at tier R (test names, sheaf-core @ 825a23b)
  d² = 0 or NotAComplex — sheaf-cohom/tests/props.rs::d_squared_is_zero · rank-nullity + Euler — props.rs::rank_nullity_and_euler · Hodge orthogonality/Pythagoras (dense path) — props.rs::hodge_components_orthogonal_and_sum · per-component H⁰ policy — known.rs::h0_policy_is_per_component_in_cohomology0, v1.rs::v1_two_scale_components_use_local_zero_cut · Lanczos = dense — spectral.rs::lanczos_matches_dense_on_larger_fixtures · relative H⁰ / extension — relative.rs (3 tests), sheaf-solve/tests/harmonic.rs::extension_minimises_energy · thread independence (m1 only) — sheaf-cohom/tests/adversarial.rs::m1_h0_bitwise_independent_of_thread_count · admission — sheaf-cli/tests/v1.rs::adversarial_* 
  Abstract shadows (OPEN leaves, statable in Bend over the dof graph D(n, es)): h0_memory == b0(D) with b0 a Nat component count, and h1 + n0 == h0 + n1 (n0 = 2n, n1 = |es|); for identity encoders h0 == d·b0(G). Product note: on the memory encoding H⁰ counts the unused assertiveness coordinate of every non-claim (sample: 7 = 1 + 6) — report h0 − #non-claims, or encode non-claims with 1-dim stalks.

## HOLES (recorded)
  HOLE-1 filled-topic detection: real-valued s gated at 0.5 vs lattice laws L8/L10 (P until D9 has an H oracle)
  HOLE-2 verdict quantization: f64 share > 0.05 vs per-mille Nat; fixed to ⌊1000·share⌋ ≥ 51 (H TARGET); EPS absolute 1e-12 is not scale-aware (P)
  HOLE-3 diff key: Bend Flag.edge index vs runtime label (Δ2 must wait for the label model)
  HOLE-4 Bend Nat discord vs core f64 — equality checked exhaustively on the lattice (≤ 1e-9), never proven
  HOLE-5 self-loop rejection exists three times (Bend ends_ok, runtime validate, core complex.rs); only Bend's is proven
  HOLE-6 the contract hash 7128f2b4… pins the m1 crate, which the product never calls; the v1 path (v1.rs, report.rs, relative/spectral/hodge_graph, tol.rs) must be pinned by file hashes or the binary hash in interface.lock
  HOLE-7 harmonic-extension floating point (certified residual only)

## SPEC lineage (what is inherited vs product-defined)
  Inherited from SPEC v1.18 R-DETECT-19: related/same_slug = g²(s_u−s_v)², claim_of = g²(a_claim−s_source)², status levels, g = 4.
  Product-defined (own IDs, NOT in the SPEC): P-DETECT-1 `about` and `logged` read s on both ends (the SPEC's logged map is a learned Procrustes block); P-DETECT-2 claims and topics carry their own s (SPEC gives status to sources only). R-NONID-04 is vacuous here (1×2 rows are not identity pairs) and the v1 path does not enforce it; the identity encoders (products 3/6) are v1-only by design.

Gates: bend PROOF.bend (ALL PROOFS CHECK) · --verdict (kernel) · bend OPEN.bend (exactly Δ9) · bend/mutate.sh (26/26 killed, E1 equivalent survives) · contract_exhaustive (210 cases, now rust tests). Generated matrix: bend/MUTATION.md. Δ8 diff_new_disjoint proven 3 Nov 2026 by the first live tnh cycle (triple-noether-harness/experiments/dogfood-1).
