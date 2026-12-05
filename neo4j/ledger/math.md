# MATH seat — mathematical correctness of the law ontology, and the v2 mathematics

25 rows in `math.jsonl`. Every probe is in `/home/claude/ledger-probes/math` (scratch crate depending on
`sheaf-graph` by path; `./target/release/math-probe [A|B|C|D|E|F|G|H|H2|I|J|T]`; full output in `probe-output.txt`).
No repo file was edited.

## Top 5 findings

1. **L6 is false as written (MATH-01, P1).** Fill energy between two contradicting pins through n missing values is
   Δ²/(n+1). At τ = ε = 0.05, pins 0 and 1 through 30 missing values give energy 0.0323 and verdict `coherent`.
   The default τ = 1e-6 only hides this until n ≈ 10⁶. The length-free quantity is the distance from the recorded
   values to the restrictions of global sections (0.5 for every n here).
2. **The gate is not safe under concurrent writes (MATH-02, P1).** Two deltas, each ADMITted against the same base,
   merge into a state with energy 0.5 and a component conflict; either order of arrival rejects the second. Deltas on
   disjoint components commute. This is the law a parallel writer needs and it is not in the ontology.
3. **G5 is false for τ > 0 (MATH-04, P1).** Two `faithful` runs agreeing exactly on the interface glue to a `drift`
   run (0.0049 + 0.0049 → 0.0196 on the fused wire). Squared residuals do not satisfy the triangle inequality; the
   residual norm does.
4. **There is no time, and deleting evidence clears a contradiction (MATH-03, P1).** A delta that removes b.x turns
   `conflicts` (energy 1) into `coherent` with gate ADMIT, and b.x is then filled from its former opponent.
5. **The report contradicts itself near trivial holonomy (MATH-05, P2).** For an unpinned triangle with gains
   1, 1, 1+δ and δ in [3e-9, 1e-6], the fill says `unique` while the core says h0_relative = 1 and h0 = 2 (exact: 0
   and 1). F3's "they agree on well-scaled inputs" is wrong — these gains are well scaled.

Also measured: the same constraint at a different gain magnitude changes flags and fills (MATH-06); the verdict
`conflicts-inferred-only` appears with zero fills (MATH-19); 60 admitted writes accumulate 54 ε (MATH-21); flags
vanish under pure insertions in 33 of 489 steps while min-energy never decreases (MATH-11, MATH-22); HOLE-N10
mislocates the cost — 8 rings of 250 take 0.28 s in one call, one ring of 2,000 takes 6.2 s (MATH-16).

## The design move

Make **one composition law carry the whole product**: black-boxing is functorial. A piece of memory, a skill and a
time interval are each an "open" object with a boundary, and the thing reported about it (its boundary quadratic
form / its input–output relation / its fact set) composes exactly:

| what composes | black box | composition | probe |
|---|---|---|---|
| memory regions | Schur complement S_∂ on shared coordinates | add, eliminate the shared ones | G: exact to 2.9e-13 |
| skills | linear relation on outer ports (image of H⁰) | relation substitution at the hole | I: (4,0) untyped; (1,1) vs (0,0) typed |
| time | facts holding throughout a rectangle | intersection; energy antitone | T: 420 rectangles, 0 violations |

That single move fixes three things at once: K2 gains content (HOLE-N8), a giant component can be solved in parallel
pieces with an exactness condition (HOLE-N10), and temporal queries become restrictions along a functor instead of
overwrites.

Second move: **state every threshold on a quantity that composes**. Residual norms (not squares) for drift; distance
to sections (not fill energy) for contradictions; obstruction per component (not flags) for witnesses and for
"when did it appear". Total energy is reported, never thresholded.

## Temporal object, precisely

- Fact = (cell, payload, V = [vs, ve), X = [ts, te)). P = valid × transaction time. G(R) = facts with R ⊆ V × X.
- G : Rect(P)ᵒᵖ → Graph (inclusions). Smaller rectangle, more facts, fewer sections, higher obstruction.
- Supersession is a **new section over a later transaction interval**. It is not a restriction map. It closes the old
  fact's te and never changes a slice with t < ts. A map "along time" exists only as an optional inertia edge whose
  discord *is* the recorded change.
- "When did the contradiction appear" = bars of the class ∂(x_B) ∈ H¹(G_t, B_t; F) along the zigzag of slices.
  Born only at assertions, dies only at retractions (probe F: monotone in 489/489 insert-only steps).
- Not verified this session: the interval-decomposition theorem for zigzag modules (I read only the abstract of
  arXiv 0812.0197). Prior art read: Zep/Graphiti (arXiv 2501.13956) has the four timestamps and no deterministic
  validator.

## Laws for the v2 ontology

**Global**
- COMP — black-boxing is functorial (instances K2′, DD1, AS1/AS2) and the space and time decompositions commute (COMP-X). (MATH-25)
- TX1 append-only log; TXM1 as-of answers are immutable; TXM2 report id = hash(log prefix, v, schema as-of t, policy). (MATH-03, -09)
- PD1 audit = disjoint union over coordinate components; PD2 canonical summation order ⇒ byte-identical for any thread count. (MATH-15)
- CERT1 every thresholded number is an interval [E_lo, E_hi]; verdicts are conflict / clear / undecided. (MATH-18)
- THR1 verdict invariant under splitting relationships and under adding disjoint coherent components. (MATH-20)

**Interface**
- operad → skill-sheaf: K2′ ext(f ∘_h g) = ext(f[h := ext(g)]), with the Mayer–Vietoris sequence as the dimension form. (MATH-07)
- region → region: DD1 bb(A ∪_Γ B) = Schur_Γ(bb(A) ⊕ bb(B)); DD2 exact iff each piece has H⁰(Ω, ∂Ω; F) = 0. (MATH-17)
- as-of → audit: AS1 functoriality, AS2 G(R) = ∩ G(p), AS3 obstruction antitone, AS4 finitely many cells. (MATH-08)
- gate → log: Γ5 locality, Γ6 commutation on disjoint components, Γ7 per-component serial order, ΓT every valid cell met by Δ, Γ8 anchored budget. (MATH-02, -12, -21)
- fill → analyze: F3′ three-valued uniqueness (free / forced-fragile / forced-robust) with the gap stated. (MATH-05)

**Local**
- 1.6 L6′ obstruction(B) = dist²(x_B, res_B H⁰); L7′ separate `sub-threshold-residual`; MIN1 minimal contradicting pin sets. (MATH-01, -19, -14)
- 1.3 C6 invariance under row rescaling (ratio and weight separated); C7 matrix agree rules; F3″ holonomy-group fixed subspace. (MATH-06, -23)
- 1.10 D2′ / G5′ drift on residual norm, additive bound σ_f + σ_g, path-product bound with typed steps. (MATH-04)
- 1.12 SUP1–SUP4 supersession; 1.13 PER1–PER3 obstruction bars; SCH1–SCH2 schema as a temporal fact. (MATH-10, -11, -13)
- 1.4 AFF1–AFF2 affine sheaf; an unpinned non-trivial-holonomy cycle is a schema finding, not a unique fill. (MATH-24)

## Limits of this seat's evidence

- Probes are small and seeded; they refute v1 statements and support v2 laws on the cases run, nothing more.
- DD1 was checked on one two-region chain; Schwarz methods were not run. CERT1's dual bound is stated, not implemented.
- K2′ was shown to have content with scalar step laws on one composite; the exhaustive run is the proposed falsifier.
