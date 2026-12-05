# Independent review — sheaf-graph (branch `neo4j-coherence-layer`) · 4 Dec 2026

Reviewer did not write the code. Scope: `neo4j/ONTOLOGY.md`, `rust/sheaf-graph/src/*.rs`, `rust/sheaf-graph/tests/*.rs`,
`neo4j/fixtures/loan/*`, `neo4j/cypher/*.cypher`, against sheaf-core @ 825a23b (read-only).

## Verdict

**Not ready to rely on as a gate or as a Cypher emitter; the mathematics and the operad are sound.**
The shipped suite passes (29 tests; the counts in ONTOLOGY — 498 / 13,340 / 444,820 / 346,840 / 90,828 / 4,512 — reproduce).
Compose, C3, F4 and the fill grounding argument held up under extra probing. What fails:

- two panics reachable from the CLI on malformed skill files (exit 101, not 3);
- the write-ahead gate ADMITs a conflicting write when the value is ill-typed (a string `"0.75"` for `0.75`);
- user text is spliced into Cypher comments, so a newline in `--run` or a skill name emits an executable statement, and `E1` is false as stated;
- the constraint emitter contradicts the loader's own integer typing;
- several laws marked **R** have no test, K2's H¹ half cannot fail, and F6 / D2 / D3 / G5 are stated more strongly than the code or tests support.

Probes live in `/home/claude/review-probes/` (inputs + `probe/` scratch crate, binary
`/home/claude/sheaf-core/target/release/review-probe <misc|f4|gate|overflow|operad|perf|bigfill>`).
`SG` below = `/home/claude/sheaf-core/target/release/sheaf-graph`, `FX` = `neo4j/fixtures/loan`.
Nothing was run against a live Neo4j (none available); findings that depend on server behaviour say so.

---

## P1 — wrong result / panic / injection / false claim

### P1-1 `check` panics on a wire into an unknown box
- **Where:** `src/operad.rs:90` — `indeg.get_mut(b.as_str()).unwrap()` in the Kahn loop. Line 88 guards the same lookup with `if let`; line 90 does not. `edges` (line 83) holds every wire with `a != $in && b != $out`, valid or not.
- **Repro:** `SG check /home/claude/review-probes/bad-wire.json` (wire `x.y → nostep.i`) → `panicked at src/operad.rs:90:119: called Option::unwrap() on a None value`, exit 101. A wire `x.y → $in.a` hits the same line. `compose` and `bridge` call `check` first, so they inherit it.
- **Why it matters:** O1 says `check` "returns every violation, by name"; here it aborts instead. Documented exit for invalid input is 3.
- **Fix:** only push an edge when both boxes are steps (or `if let Some(d) = indeg.get_mut(..)`), and add the case to `o1_check_names_every_violation`.

### P1-2 `drift` panics on a skill that was never type-checked
- **Where:** `src/skillsheaf.rs:39` — `split(e).unwrap()` in `skill_sheaf`; `drift` (`:101`) and `main.rs:103` never call `Skill::check`.
- **Repro:** `SG drift /home/claude/review-probes/nodot.json s /home/claude/review-probes/run-empty.json` (a wire whose `from` is `"nodot"`) → `panicked at src/skillsheaf.rs:39:59`, exit 101. `SG check` on the same file correctly reports two violations (exit 2); `SG skill-cypher` on it silently drops the bad wire and persists the rest.
- **Fix:** `drift` and `skill-cypher` should refuse a skill with `check() != []` (exit 3); make `skill_sheaf` total (`let Some(..) = split(e) else { continue }`).

### P1-3 The gate ADMITs a conflicting write if the value is ill-typed or off-table
- **Where:** `src/compile.rs:69` (`Enc::Bad` → "treated as missing") + `src/gate.rs:28` (only `observed` flags can be witnesses) + `src/main.rs` gate branch (warnings never printed).
- **Repro:** `FX/delta-bad.jsonl` is rejected (r-95, 0.75 vs 0.6, exit 2). Same delta with the number quoted — `/home/claude/review-probes/delta-bad-string.jsonl`, `"max_risk_used":"0.75"`:
  `SG gate FX/graph.jsonl delta-bad-string.jsonl FX/schema.json` → `ADMIT`, exit 0, nothing else on stdout. The nested report has the warning `…expected a number, got "0.75"; treated as missing` and a *fill* of `dec-8.max_risk = 0.6` — the gate replaced the agent's value with the neighbour's and found no disagreement.
- The same happens with an ordinal outside the table (`"HIGH"` for `"high"`), in `gate`, `audit` and `drift` (`run-offtable.json` → `faithful`, exit 0).
- **Why it matters:** an agent (or a serialisation quirk) defeats the write-ahead check by changing the JSON type. This is the product's headline use.
- **Fix:** in `gate`, any `Enc::Bad` on an element of Δ is a REJECT reason (a typing witness). In `audit`, count ill-typed values in the summary and exit non-zero or at least print them. Never fill a coordinate that has a recorded-but-unreadable value without marking the flag `observed-illtyped`.

### P1-4 User text spliced into Cypher comments: newline ⇒ injected statement; E1 and its test are wrong
- **Where:** `src/cypher.rs:33` (`// … run {run_id} …`) and `src/cypher.rs:78` (`// sheaf-graph skill {}`, `sk.name`).
- **Repro (run id):** `SG audit FX/graph.jsonl FX/schema.json --out out-inj --run $'r1\nMATCH (n) DETACH DELETE n;'` → `out-inj/writeback.cypher` line 2 is `MATCH (n) DETACH DELETE n; · graph sha256 …` outside any comment.
- **Repro (skill name, from a file):** `SG skill-cypher /home/claude/review-probes/inj-skill.json $'s\nMATCH (n) DETACH DELETE n;\n//'` → line 2 of the output is the bare statement `MATCH (n) DETACH DELETE n;`. `SG check` on that file prints `ok`.
- **Claims contradicted:** E1 "no string concatenation of user text into clauses"; E3 "never deletes" (the emitter has no DELETE path, but it will carry one). The test `cypher_escapes_hostile_keys_and_never_deletes` strips every line starting with `//` before looking for `DELETE`, and only tries a `"` in the run id, so it cannot see this.
- **Fix:** never put user text in comments (or replace `\r`, `\n`, U+2028/2029, U+0085 and control characters first); validate run ids and skill names against `[A-Za-z0-9._:∘\[\]-]+` or emit them only as literals. Better: emit one parameterised statement plus a JSON parameter file.

### P1-5 `ident()` does not neutralise `\uXXXX` inside backtick-quoted names
- **Where:** `src/cypher.rs:15`. Only literal backticks are doubled.
- **Repro:** `SG load-cypher /home/claude/review-probes/hostile.jsonl` (label is the 6 characters ``` followed by `) DETACH DELETE n //`) emits ``CREATE (:`L`) DETACH DELETE n //` {…})``. The same path serves property keys, relationship types (`load`) and schema labels / props (`constraints`).
- **Evidence:** the Cypher manual's naming page lists `\uxxxx` as an allowed character representation *inside a name quoted by backticks* (neo4j/docs-cypher `syntax/naming.adoc`, same page warns that backticked names with unsanitised input are open to injection). So at minimum the emitted identifier does not denote the input name; on servers that replace Unicode escapes before tokenising, ``` closes the identifier. **Not executed against a server** — severity on Cypher 25 specifically needs the Mac live check.
- **Fix:** in `ident`, also rewrite `\u` (e.g. `\` → `\`, or refuse names containing `\u`); add the case to the E1 test.

### P1-6 `constraints` emits `IS :: FLOAT` for properties the tool itself loads as INTEGER
- **Where:** `src/cypher.rs:67` (`Number | Affine → "FLOAT"`) vs `src/cypher.rs:22` (integers stay INTEGER) and `schema.rs` `encode` (accepts any JSON number).
- **Repro:** `SG constraints FX/schema.json` → ``REQUIRE n.`stated_revenue` IS :: FLOAT``, ``n.`annual_revenue` IS :: FLOAT``; `neo4j/cypher/load-loan.cypher:8` creates ``{`stated_revenue`: 480000}`` (INTEGER). RUNBOOK §6 pipes the constraints into the database loaded in §2. A property-type constraint cannot be created over existing values of another type, so that step should fail on the project's own fixture. **Not executed** (Enterprise/Aura only).
- **Fix:** emit `IS :: INTEGER | FLOAT` for `number` / `affine`; add a test that every fixture value satisfies the emitted type.

### P1-7 Laws marked **R** with no test, and R names that do not exist
Observed by grep over `tests/*.rs`:
- **No assertion at all:** F5 (no-missing ⇒ identity), L3 (blame — the word `blame` never appears in the tests), L4 (`inferred` tagging in `audit` — every loan flag is `observed`; the string `inferred` is not in the tests), L5 (`u_raw` / `v_raw` never read), Γ3's "coordinate pair", `constraints()`, `skill()`, `load()`.
- **L3 wording:** says "the core's `nodes_by_incident_discord` grouped by graph node"; `coherence.rs:114-117` recomputes blame locally and never reads that field.
- **Names cited that are not test names:** `gate_empty_delta_admits` (does not exist; Γ1 is one line inside `gate_laws_on_loan_deltas`), `fill_keeps_boundary`, `ungrounded_fill_is_marked`, `fill_maximum_principle`, `soundness_matches_direct_oracle`, `drift_matches_direct_oracle`, `cypher_escapes_hostile_keys` (all prefixes of longer names).
- **G5** "R on the loan skills": the test runs one prepared run on the composite. It never builds `r_f`, `r_g` and glues them. The stated derivation "⇐ K2 ∧ D1" is also not valid: K2 equates dimensions of H⁰/H¹ and says nothing about a particular section; G5 follows from `compose`'s wire fusion, not from K2.
- **G2 oracle is not independent:** `direct_discord` calls the product's own `compile` and `fill` and reads `cs.rows` — not "raw properties". A wrong row direction, coordinate or gain in `compile` would pass. The S half never has a missing value, so fill is not exercised there.
- **Fix:** rename tier R → "R (named)" only where a test exists; mark the rest HOLE; give G2 a hand-written oracle that reads the JSONL and schema directly.

---

## P2 — edge-case defect or misleading wording

### P2-1 F6 / F3 / the h0_relative test: "no pin ⇒ unique=false" is false with non-trivial holonomy
- **Where:** ONTOLOGY F6; `coherence.rs:65-75`; test `ungrounded_fill_is_marked_and_h0_relative_counts_unpinned_components` (comment: "dim H0(X,B;F) = number of components with no recorded value").
- **Repro:** `SG audit /home/claude/review-probes/holo.jsonl /home/claude/review-probes/holo-schema.json --out out-holo` — an unpinned triangle with gains 1·1·2 plus a pinned edge. Report: `fills_ungrounded: 3`, `h0_relative: 0` (the core certifies the extension unique), summary says "nothing recorded on its component".
- **Math:** for scalar stalks a component has H⁰ = 1 iff every cycle's gain product is 1, else 0. "Pinned ⇒ relative H⁰ trivial" is true (checked, and proved: a section vanishing at one node vanishes along every non-zero edge). The converse the test asserts holds only for trivial holonomy. Here 0 is the *forced* value, not an arbitrary minimum-norm pick.
- Also: there is no `unique` field anywhere in `AuditReport` or `DriftReport` (grep), so F3 "`unique` ⇔ …" and D3 "`unique` reported per run" describe output that does not exist. Past the core's dense cap `h0_relative` is `None` (`review-probe bigfill`, n = 2000) — indistinguishable from the "nothing to ground on" `None` at `coherence.rs:69`.
- **Fix:** restate F6 as "component with no pin ⇒ `ungrounded`; unique iff its holonomy is non-trivial"; report `unique: Option<bool>` and why it is `None`.

### P2-2 K2 as tested cannot fail on H¹, and H⁰ is a counting identity
- **Proof:** O1 feeds every target by exactly one wire, so every `tgt:` node has degree 1 and every component of `skill_sheaf` is a star centred on a `src:` node; `glue` adds tree edges only. With identity maps H¹ = 0 on both sides, always; H⁰ = number of typed source ends, and both sides count `in(f) + out(other steps of f) + out(steps of g)`.
- **Observed:** `review-probe operad` — 10,675 compositions on a wider domain (0–2 ports per side, zero-port holes 1,756, inner pass-through 1,320, unconsumed hole outputs 6,180, opaque + typed): `k2_fail=0 h1_nonzero=0`.
- So K2 is true, but "both sides through sheaf-core" over 13,340 cases tests a tautology. The sheaf has no maps across a step (inputs and outputs of a box are unrelated), so it cannot see anything about composition beyond wires.
- **Fix:** say so in K2, or give steps restriction maps (then H¹ can be non-zero and the law has content).

### P2-3 `bridge` fails on a well-typed pair because of an id collision
- **Where:** `skillsheaf.rs:65-71` — glue ids are `"{h}/$in.p"`; an outer step may legally be named `h/$in`.
- **Repro:** `SG check /home/claude/review-probes/collide.json` → `ok f`, `ok g`; `SG bridge collide.json f h g` → `core refused the spec: P_INPUT_01 spec: nodes: duplicate id`, exit 3.
- **Fix:** reserve `/$in` and `/$out` suffixes in `check`, or namespace glue nodes with a character step ids cannot contain.

### P2-4 `compose` substitutes into non-hole steps, and O2 omits its freshness precondition
- **Where:** `operad.rs:124-130`. `Kind::Hole` is never tested.
- **Repro (`review-probe misc`):** composing a pass-through into a `script` step `calc` succeeds and deletes the step. Separately, `f2` (steps `h`, `h/x`) and `g2` (step `x`) are both well-typed with matching interface, and `compose` returns `Err(["renamed step h/x collides with an outer step"])` — a refusal O2 as written does not allow ("f, g well-typed ∧ interface match ⇒ well-typed"; the test asserts every refusal is an interface mismatch only because the domain has no `/` ids).
- **Fix:** refuse `kind != hole` (or state that any box is substitutable); add "no outer id of the form `h/…`" to O2.

### P2-5 ≅ is not what ONTOLOGY says; O4 wording
- ONTOLOGY: "≅ = equality of canonical normal forms (steps renamed by a deterministic topological order)". `operad.rs:96` only sorts; it renames nothing (`review-probe misc`: renaming one step `x → y` makes `normal()` differ). The tests therefore prove something *stronger* (equality on the nose given the `h/…` naming), which is fine — but the doc describes a different relation, and `normal()` would wrongly separate isomorphic skills if used elsewhere.
- O4 says `f[h ↦ pass-through]`; `unit_for` is the one-box identity diagram (correct), not a pass-through.

### P2-6 Gate: a relationship re-pointed under the same id is compared with its old self
- **Where:** `gate.rs:29` — "worse" looks up `before.discord_by_rel[rel id]`.
- **Repro (`review-probe gate`, case `rewire-same-id`):** base `r: a(0) → b(1)` (discord 1); Δ re-points `r` to `d(0.9) → a(0)`. Result `ADMIT`, no witness, energy 1 → 0.81, while `after` has an `observed` flag on `r` of 0.81 between a pair that did not conflict before.
- **Fix:** key the comparison on `(id, start, end, type)`; a changed endpoint makes the flag new.

### P2-7 Gate REJECT with no witness; verdict ignores energy; contradictions dilute through missing values
- `review-probe gate`, `reject-without-witness`: a(0) – b(missing) – c(0), Δ sets a = 1 → `REJECT`, `witnesses=[]`, only reason "total inconsistency energy rises by 0.500000". Γ3 gives the caller nothing to point at; both flags are `inferred`.
- `SG audit /home/claude/review-probes/inferred.jsonl holo-schema.json` (0 – missing – 1): verdict `conflicts-inferred-only`, **exit 0**. Two recorded values contradict each other through one unrecorded hop and the process reports success.
- `review-probe bigfill`: path with ends 0 and 1, interior missing. n = 300 → 299 inferred flags; n = 2000 → **`coherent`, 0 flags**, energy 5.0e-4 (per-row discord 1/(n−1)² drops under τ once n > 1001). The verdict depends on how many missing nodes sit between the two contradicting records.
- **Fix:** add a component-level witness (pinned values on one component that cannot be jointly extended: energy of the fill > ε ⇒ name the pinned coordinates); make `coherent` require energy ≤ ε; decide and document the exit code for inferred-only.

### P2-8 Drift: D2 is not "exactly the wires whose values differ"
- τ is on the *squared* encoded difference: `SG drift FX/skills.json composite.json /home/claude/review-probes/run-smalldiff.json` (0.82 vs 0.8205) → `faithful`, energy 2.5e-7. Anything within 1e-3 passes at the default. The test's oracle uses `!=`, the code uses `> tau`; they agree only on the fixture.
- `run.skill` is never compared with the skill (`run-wrongskill.json` → `faithful`, 0 warnings).
- Every key misspelt (`run-typokeys.json`, `source:` for `src:`) → `faithful`, exit 0, 11 warnings on stdout JSON only.
- `--tau nan` parses and turns the shipped drift fixture `faithful` (`main.rs:107`).
- **Fix:** refuse a run whose `skill` differs; exit non-zero when no value matched a port; reject non-finite / negative τ; restate D2 with τ.

### P2-9 Schema typos are accepted silently
- **Where:** `schema.rs:29-49` — no `deny_unknown_fields`.
- **Repro:** `SG audit /home/claude/review-probes/two.jsonl /home/claude/review-probes/typo-schema.json --out out-typo` with `polcy`, `encod`, `gain_v`, `relatoins` → `coherent`, exit 0. A mistyped gain silently becomes 1, a mistyped encoder becomes `number`, a mistyped `policy` gives default τ.
- **Fix:** `#[serde(deny_unknown_fields)]` on `Schema`, `Policy`, `Coord`, `Agree`, `Rule` (and `Skill`, `Step`, `Port`, `Wire`, `Run`).

### P2-10 Default run id ignores the schema; stale obstructions accumulate
- **Where:** `main.rs:62` — `audit-<graph sha[..12]>`.
- **Repro:** audit the loan graph with `FX/schema.json` and with `/home/claude/review-probes/schema-tau.json` (τ = 0.5): both writebacks are `run audit-bac47efc9ad4`; the first creates a `SheafObstruction` MERGE block, the second none. Applied in that order, the second run leaves the first run's four obstruction nodes attached to the same `SheafRun` whose properties now say `flags: 0`. E2 ("re-running yields the same graph") holds only for identical input.
- **Fix:** derive the id from graph + schema sha; or have writeback mark the run's previous obstructions superseded (a `SET`, still no delete).

### P2-11 Cost: dense core, cubic growth
- `review-probe perf` (ring, release build): 500 nodes 0.10 s · 1,000 0.41 s · 2,000 6.0 s · 4,000 24 s. `bigfill`: 2,000-node path 24 s, 3,000 50 s. Every `audit` also asks the core for spectral options (`k: 6`, `null_reps: 4`, `compile.rs:86`) it never reads. `gate` runs two audits. Nothing in ONTOLOGY or the CLI states a size limit.
- **Fix:** state the bound; set `null_reps: 0`, `k: 0` if the core allows; audit per connected component.

### P2-12 Integers above i64 are emitted as Cypher integers
- `cypher.rs:22`: `is_u64()` → `n.to_string()`. `SG load-cypher hostile.jsonl` emits `` `big`: 18446744073709551615 ``. Cypher INTEGER is 64-bit signed; **not executed**, but that literal is out of range.
- **Fix:** emit u64 > i64::MAX as a float or refuse it by name.

---

## P3 — polish

1. `graph.rs:64-71`: duplicate-id and dangling errors carry `line: 0` (`SG audit dup.jsonl …` → "line 0: duplicate node id 1"). N1 promises `IngestError{line, reason}`; keep the first-seen line. Numeric id `1` and string `"1"` collide by design — say so.
2. `main.rs:19-20`: `--out` with no value is ignored (`SG gate … --out` → `ADMIT`, exit 0, nothing written); unknown `--flags` swallow the next argument.
3. Exit codes: `check` FAIL and `compose` refusal exit 2 (documented meaning: conflicts), while they are invalid input; panics exit 101.
4. `gate.rs:37`: "rises by 0.000000 (> epsilon 0.000000001)" for a 2.5e-7 rise (`review-probe gate`, `sub-tau`) — use `{:e}`.
5. A single property above 1e75 makes the core refuse the whole audit (`bigx.jsonl` → exit 3, message names `x`, not the node). Catch it in `encode` and name the node.
6. Skill `types` are not validated like schema T2: `{"affine":[1,1]}` reaches the core as NaN (`affine-bad.json` → "x: not a number"). An unlisted type name is silently opaque, so a typo disables drift on that wire.
7. `load()` emits nested maps, lists containing null, empty keys `` `` `` and empty relationship types (`hostile.jsonl` output) — not storable / not valid names. Fine for the fixture, not for an arbitrary export.
8. `cypher.rs:68`: constraint names are sanitised to `_`, so labels `A_B`+`c` and `A`+`B_c` collide and `IF NOT EXISTS` hides the second. Two coordinates on one property with different encoders give contradictory constraints.
9. `cypher.rs:42`: `MATCH ()-[r]->() WHERE coalesce(r.sg_id, elementId(r)) = row.id` is a full relationship scan per row; all data is inlined in the statement text rather than passed as parameters.
10. `export.cypher` has no filter for `SheafRun` / `SheafObstruction` / `WITNESS`, so a re-export after writeback ingests the tool's own nodes and the `sheaf_*` properties (read from the query text).
11. `skill()` MERGE-only persistence keeps steps and wires of earlier versions of a skill.
12. `coherence.rs:74`: `position()` per filled value is quadratic; `cypher.rs:40` `find` per relationship likewise.
13. `schema.rs:97`: ordinal decode of a tie picks the alphabetically first key (0.5 between `low` 0 and `high` 1 is shown as "high" in `summary.md`). Show the number when the nearest entry is not within a tolerance.
14. `fill` ignores the core's `converged` flag (grep: no `converged` in `src/`). It was `true` in every probe (CG route up to 2,998 iterations, max error 5e-13); it should still be checked.
15. C3 says "per-relationship discord are the same either way"; the X test compares H⁰, H¹ and energy only. The enumeration over-counts (ordered, not multisets) — harmless.
16. `audit_is_deterministic` compares two in-process runs of the JSON only; G1 also claims the Cypher. (It does hold — see below.)

---

## Things checked and found sound

- **Build / suite:** `cargo test --release` — 21 + 8 tests pass; every count quoted in ONTOLOGY reproduces; the six cited core tests exist under those names at core commit 825a23b.
- **C3 (coordinate split):** statement and H⁰ correction are right (δ is block-identical; unused coordinates add free dimensions to grouped H⁰ only). 4,512 cases confirmed.
- **Fill grounding:** "component with ≥ 1 pin ⇒ relative H⁰ = 0 for non-zero scalar gains" is true (proof above); the per-component split used by `fill` is valid because the Laplacian is block-diagonal over components. Boundary values are untouched.
- **F4:** true as stated, including equal *non-unit* gains, per-row different gains (weights g²), negative equal gains, cycles and multi-edges. Shipped sampler is not vacuous: 554 filled+grounded values over 225 of 256 graphs, 441 strictly interior. Extra probe with gains {1, 3, −2} on cyclic multigraphs: 5,932 checks, 0 violations.
- **Operad `compose`:** closure, interface preservation, right unit, associativity and interchange hold on a sampled domain well outside the X domain (multi-port and zero-port holes, pass-through inner wires, fan-out, unconsumed hole outputs, three types): 10,675 built, 7,691 associativity triples, 5,999 interchange pairs, 0 failures, 0 unexpected refusals. No panic path found in `compose` once `check` passes. The X tests are not vacuous (counts asserted > 0).
- **X-tier domain descriptions** for O2–O6 and C3 match the generators; their limits (one-in/one-out holes, all steps holes, gu = 1) are stated honestly.
- **Gate:** Γ1; a delta that only adds a relationship between two conflicting existing nodes → REJECT with the witness; a new conflict offset by a fix elsewhere → still REJECT (witness rule); relabelling a node out of the schema → rows vanish, ADMIT (consistent with T3); self-loop across two coordinates is checked; sub-τ rises are caught by the energy rule; pure function, no mutation.
- **Determinism:** two CLI runs give byte-identical `report.json` and `writeback.cypher`; so does the input with its lines reversed (N2). `load-cypher` regenerates `cypher/load-loan.cypher` byte for byte.
- **Numerics:** overflow is refused by the core (|value| > 1e75) rather than producing NaN, so the `partial_cmp().unwrap()` sorts were not reachable with NaN in any probe. `top ≥ |E|` is honoured (core filter is `discord > 0`).
- **Cypher literals:** `1e-7`, `1e21` lex as `DECIMAL_DOUBLE` in the Cypher 25 lexer grammar (neo4j/neo4j `Cypher25Lexer.g4`); string values are JSON-escaped double-quoted literals and survived `"`, `}`, `//`; map keys are backtick-quoted; integers vs floats keep their type; no DELETE / DETACH / REMOVE / DROP is generated by the emitter itself; the MERGE / SET shapes are idempotent for identical input.
- **Ingest:** N1–N3 behave as tested; empty file → coherent, exit 0; missing `--out` → usage, exit 1.
- **Fence:** no network code in `src/` (grep), consistent with G4.

## Not verified (needs the Mac / a live server)

- Whether Cypher 25 turns ``` inside a backticked name into a closing backtick (P1-5) — only the documented "`\uxxxx` is interpreted inside backticks" was confirmed.
- That `IS :: FLOAT` creation fails on the loaded fixture (P1-6) and that the u64 literal is rejected (P2-12).
- APOC `apoc.export.json.all` ids vs the writeback's `coalesce(sg_id, elementId)` match rule — ONTOLOGY 1.1 accepts APOC exports, but if APOC writes legacy numeric ids the writeback will match nothing, silently. Worth one live check.
