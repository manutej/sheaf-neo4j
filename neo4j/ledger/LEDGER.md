# Ledger — adversarial panel, 5 Fable seats · 5 Dec 2026

126 rows from five independent seats (MATH, SCALE, TIME, FRONT, ADV), each row falsifiable: evidence observed (probe output, file:line or a read source) and a test that decides it. Merged by theme below; full rows in `ledger.jsonl`, seat narratives in `<seat>.md`, probes under `/home/claude/ledger-probes/`.

Severity: **45 P1**, 65 P2, 16 P3. Kinds: defect 55, gap 39, law 23, opportunity 9.

## Verdict of the panel

Today the system is a deterministic, write-side consistency checker over one snapshot. It is ahead of every surveyed memory system in one place — located, deterministic contradiction detection — and behind in time, read path, scale and adversarial robustness. Four of five seats independently converged on the same design move: **an append-only, bitemporal, attributed fact log is the primitive; the property graph is a derived as-of view; the gate is a commit protocol over the log; the unit of computation, caching, parallelism and sharding is the content-addressed block.**

## Θ1 Time: append-only bitemporal fact log, as-of functor

31 rows · 16 P1 · seats: math, scale, time, frontier, adversary

| id | sev | kind | claim |
|---|---|---|---|
| ADV-02 | P1 | defect | A delta may overwrite any existing node wholesale, so an agent can erase other agents' recorded values; energy falls, the gate ADMITs, and the fill then reports the attacker's surviving value as the inferred truth. |
| ADV-20 | P1 | gap | The target is bitemporal; the current model has no time at all — a delta destroys what it replaces, a superseded value and a contradiction are the same thing, and an old delta can be replayed. |
| FRONT-01 | P1 | defect | The gate has no time model, so a legitimate knowledge update (a later value for the same attribute) is rejected as a contradiction. |
| FRONT-02 | P1 | defect | An update is an in-place overwrite keyed by id, so the earlier value is destroyed; there is no transaction-time axis, so the target's 'bitemporal' property does not exist in any form. |
| MATH-03 | P1 | gap | There is no time in the model: a write overwrites, so a retraction is indistinguishable from 'never recorded', and a contradiction can be erased by deleting one side, with ADMIT and no trace. |
| MATH-08 | P1 | law | The right object for temporal memory is a functor from rectangles of the bitemporal plane to graphs-with-sheaf, G(R) = the facts that hold throughout R; it is contravariant, determined by points, and fill energy is antitone along it. |
| TIME-01 | P1 | defect | A legitimate knowledge update is indistinguishable from a contradiction: with no valid time, two values that were each true at different times are compared as if simultaneous. |
| TIME-02 | P1 | defect | base ∪ Δ replaces a node wholesale, so an update is also a silent retraction of every property it does not repeat, and erasing evidence lowers energy and is ADMITted. |
| TIME-03 | P1 | defect | Arrival order is the only order: a late-arriving older fact overwrites the newer one and becomes 'current'. |
| TIME-06 | P1 | defect | Deletes cannot be expressed, and a delete-shaped line is silently read as 'replace this node with an empty one'. |
| TIME-19 | P1 | law | The primitive is an append-only log of facts; a property graph is a derived snapshot of it. |
| TIME-20 | P1 | law | T1: as-of is a monotone, idempotent restriction — the snapshot functor from the poset of log prefixes. |
| TIME-21 | P1 | law | T2: per (subject, property, agent), the facts visible at any tx have pairwise disjoint valid intervals. |
| TIME-22 | P1 | law | T3: replay determinism — every snapshot and every report is a function of the log as a set of stamped facts, independent of arrival order, batching and duplication. |
| TIME-23 | P1 | law | T4: an audit as of tx t depends only on facts with tx <= t — the past is not rewritten by later knowledge. |
| TIME-24 | P1 | law | T5: supersession, correction and retraction are three different operations with different as-of behaviour, and the system must keep them apart. |
| FRONT-13 | P2 | gap | Nothing can be forgotten: there is no retraction, expiry, decay or erasure operation, and the emitter is forbidden from deleting. |
| MATH-09 | P2 | law | Monotonicity in transaction time must be a law on the log, not on the graph: the as-of graph is not monotone (facts end), but the log is a prefix order and every historical answer depends only on a prefix. |
| MATH-10 | P2 | law | Supersession is a new section over a later transaction interval, not a restriction map: it changes the base complex of later slices and leaves earlier slices untouched; a 'restriction along time' exists only as an optional persistence edge whose discord is the recorded change. |
| MATH-11 | P2 | law | 'When did a contradiction appear / disappear' has a well-defined answer for the component obstruction (it rises only at assertions and falls only at retractions), but not for per-relationship flags, which appear and disappear under pure insertions. |
| MATH-12 | P2 | gap | A gate that checks only the current instant misses contradictions created in other valid-time intervals by a late-arriving or back-dated fact. |
| SCALE-22 | P2 | gap | The target is bitemporal but the ontology has no time at all, and without a content-addressed component store every as-of query is a full re-audit. |
| TIME-07 | P2 | defect | Closing a fact's validity the way Graphiti does (invalid_at / expired_at) and adding its successor does not retire the contradiction: the stale fact still pins the sheaf. |
| TIME-09 | P2 | gap | An audit record has no position in time: no tx, no basis, no valid-time point, so runs cannot be ordered and 'when did this contradiction begin and end' has no answer. |
| TIME-10 | P2 | gap | Time is not a value the schema can read: there is no datetime or duration encoder, so a timestamp on a coordinate is ill-typed and elsewhere it is ignored. |
| TIME-16 | P2 | gap | There is no clock model, so once several agents stamp facts, clock skew decides which belief is 'later'. |
| TIME-25 | P2 | law | T6: every contradiction has a lifetime — a union of grid cells in (valid, tx) — and 'when it began and ended' is computed, not remembered. |
| TIME-27 | P2 | opportunity | The frontier move is to put valid time into the sheaf's base space instead of bolting timestamps onto edges: a persistent fact is a section over an interval, and agreement across time is a restriction map. |
| MATH-13 | P3 | gap | The schema (gains, encoders, tau) is itself a time-varying fact; auditing an old slice with today's schema silently changes historical verdicts. |
| TIME-17 | P3 | gap | A run names its skill by name only, so a run recorded under one version of a skill is judged against whatever version is loaded. |
| TIME-18 | P3 | defect | Harmonic fill grounds a missing value from every recorded value on its component regardless of when each was true, so an expired fact can ground a 'current' fill. |

## Θ2 Gate as a commit protocol (basis, locality, order, closure, quarantine)

20 rows · 12 P1 · seats: math, scale, time, frontier, adversary

| id | sev | kind | claim |
|---|---|---|---|
| ADV-01 | P1 | defect | The gate is first-writer-wins: a false value written where nothing is recorded yet is ADMITted, and the true value that arrives later is REJECTed and named as the offender. |
| ADV-03 | P1 | defect | The shipped rejected write (delta-bad) is ADMITted if the same delta also strips the labels of the node it contradicts, or types its checking relationship with a type that has no rule. |
| ADV-05 | P1 | defect | A new contradiction through a filled value is ADMITted when the same delta lowers energy elsewhere, because inferred flags are never witnesses and L6 skips any component that already holds an observed flag. |
| ADV-06 | P1 | defect | An existing conflict is cover for arbitrary rewrites: the witness rule compares only the size of a flag's discord, so values can be moved anywhere that keeps the size unchanged. |
| ADV-07 | P1 | gap | Two gates on the same base admit two deltas whose union is not admissible, and nothing binds a verdict to the base it was computed on. |
| ADV-25 | P1 | law | The gate needs three algebraic laws it does not have today — order independence, closure, and locality — and each one is falsified by a probe above. |
| MATH-02 | P1 | defect | Gate admission is not closed under concurrent writes: two deltas each ADMITted against the same base can merge into a contradicting state, and the verdict depends on arrival order (write skew). |
| SCALE-01 | P1 | defect | The gate's verdict on a write depends on unrelated conflicts elsewhere in the graph: the same delta is REJECTed on a clean base and ADMITted once the base holds an old conflict of energy 4e6. |
| SCALE-03 | P1 | defect | The gate does two full audits (up to four full core analyses) whatever the size of the write, so a 1-node write costs as much as re-auditing the whole graph twice. |
| TIME-04 | P1 | defect | The gate has no basis: fed post-commit CDC, where the exported base already contains the change, a write it would have rejected is ADMITted. |
| TIME-05 | P1 | defect | Two agents gated against the same base can both be ADMITted and jointly commit a contradiction (write skew). |
| TIME-26 | P1 | law | The gate must be a function of (log, basis, Δ, valid scope), with verdicts that are replay-stable and monotone in what they blame. |
| ADV-04 | P2 | defect | An ADMIT that checked nothing is indistinguishable from an ADMIT that checked the write: a misspelt label or property makes the conflicting value invisible and the gate prints the same single word. |
| ADV-08 | P2 | defect | A sequence of ADMITs walks a value arbitrarily far in steps of √ε, the end state fails the product's own audit, and the same end value written in one step is REJECTed — the gate's verdict is path-dependent and ADMIT is not closed under composition. |
| ADV-10 | P2 | defect | The energy rule compares two global float sums, so one old large-scale conflict anywhere in the base switches it off for every later write below τ. |
| FRONT-10 | P2 | gap | A binary gate throws away the rejected information; current practice keeps both sides of a contradiction, so a reject-only memory goes stale exactly when the world changes. |
| MATH-21 | P2 | defect | The gate's energy budget is relative to a moving base, so a sequence of admitted writes accumulates unbounded inconsistency (an ε-ratchet); the accumulated state is only refused when someone closes the loop. |
| TIME-11 | P2 | defect | The gate's notion of 'the same relationship' ignores properties, so a relationship whose validity or provenance changed is 'the same', and every correction issued under a fresh id is 'new'. |
| TIME-12 | P2 | defect | A delta is a set keyed by id, so a batch with two events for one element is refused, and intra-batch order is discarded by sorting. |
| MATH-22 | P3 | defect | Flags are not monotone in evidence, so 'new or worse flag' is not a stable witness: adding consistent structure elsewhere in a component can raise or clear a flag on an untouched relationship. |

## Θ3 Obstruction measure and thresholds (length-free, norms, no fabricated blends)

11 rows · 3 P1 · seats: math, scale, frontier

| id | sev | kind | claim |
|---|---|---|---|
| FRONT-06 | P1 | defect | When versions of a fact disagree, fill returns their energy-minimising blend, a value nobody asserted, marked grounded and unique; served through recall this is a fabricated memory. |
| MATH-01 | P1 | defect | L6's sentence 'a contradiction cannot dilute below tau by passing through many missing values' is false: the fill energy of two contradicting pins joined by n missing values is (difference)^2/(n+1), so it falls below any fixed tau once n+1 > difference^2/tau. |
| MATH-04 | P1 | defect | G5 as stated is false for tau > 0: two faithful runs that agree exactly on the hole's interface glue to a run with verdict `drift`, because compose fuses two wires into one and squared residuals do not obey the triangle inequality. |
| MATH-05 | P2 | defect | The report's two uniqueness statements contradict each other on perfectly well-scaled gains whenever an unpinned cycle's holonomy is within about 1e-6 of 1; the disagreement is governed by the holonomy defect, not by scaling. |
| MATH-06 | P2 | defect | A gain pair carries two things at once — the constraint (the ratio gu:gv) and its weight (the magnitude) — so the same constraint written at a different magnitude changes which relationships are flagged and where missing values are filled. |
| MATH-18 | P2 | law | Once solves are iterative or overlapping-Schwarz, a threshold verdict is sound only with two-sided energy bounds; a convergence flag does not say on which side of tau the true minimum lies. |
| MATH-20 | P2 | defect | Three thresholds on one squared scale mix intensive and extensive quantities: total energy grows with graph size, so `coherent ⇔ energy ≤ ε` cannot hold at scale under any measurement noise, and a relationship with k agree-pairs is flagged sooner than k relationships with one pair each. |
| FRONT-16 | P3 | defect | The gate's epsilon gives numeric facts almost no tolerance, so rounding or paraphrase noise from any extractor ('about 480k' vs 480,900) is rejected as a contradiction. |
| MATH-19 | P3 | defect | The verdict label `conflicts-inferred-only` is returned when nothing was inferred: every value recorded, no flag, energy above epsilon. |
| MATH-24 | P3 | defect | A linear sheaf has a distinguished origin, so 'the value 0 is forced and unique' on an unpinned component with non-trivial holonomy is a statement about the encoder's origin, not about the data; the constraints the schema means are affine. |
| SCALE-23 | P3 | gap | The iteration cap is fixed, so on a long enough chain the fill will stop unconverged and F7 downgrades that to a warning. |

## Θ4 Parallel, incremental, content-addressed block engine

25 rows · 7 P1 · seats: math, scale, frontier, adversary

| id | sev | kind | claim |
|---|---|---|---|
| ADV-13 | P1 | defect | One cheap, perfectly coherent delta makes the gate unusable: cost is superlinear in the largest component, there is no size or time bound, and once admitted the cost is charged to every later gate call by every agent. |
| MATH-17 | P1 | law | Fill and obstruction compose exactly by Schur complement on shared boundary values: the boundary quadratic form of a glued region is the sum of the parts' forms with the shared coordinates eliminated — this is the composition law that lets a giant component be solved in parallel pieces, and it is an operad algebra with real content. |
| SCALE-02 | P1 | defect | An audit runs the whole core analysis twice and throws away the stage that costs ~95% of it: the product reads only h0.dim, h1.dim, energy, per-row discord and the extension, while the core also computes a spectrum, a Hodge split and L1 checks on each call. |
| SCALE-04 | P1 | defect | A component's filled values and discords depend on unrelated components, because the core solves the fill over the whole graph and switches from dense Cholesky to CG on the total number of missing coordinates. |
| SCALE-05 | P1 | gap | The system does not scale with cores today: a second core changes audit time by at most 14%. |
| SCALE-12 | P1 | opportunity | Content-hashed components make incremental recompute cheap enough that compile, not numerics, becomes the cost of a gate. |
| SCALE-13 | P1 | opportunity | The right unit of work is the interior block (missing coordinates connected through missing coordinates) plus its recorded rim, not the connected component: recorded values cut a giant component into thousands of small independent solves. |
| FRONT-09 | P2 | defect | Gating one new fact costs two full audits of the whole graph, so write latency grows with memory size and does not meet interactive or 'scales with compute' targets. |
| FRONT-19 | P2 | gap | The target says 'scaling in parallel with compute' but the audit is one sequential pass with a dense cubic solve per component, and no scaling figure exists beyond a few thousand nodes. |
| MATH-15 | P2 | law | Audit decomposes exactly over connected components of the coordinate graph (cohomology, flags and fills are disjoint unions), but total energy is not bit-identical between the whole and the sum of parts, so naive parallel reduction breaks G1 byte-determinism. |
| MATH-16 | P2 | defect | HOLE-N10 mislocates the cost: the core already works block by block, so many small components are cheap today; the cubic wall is the largest single component, which per-component splitting cannot help. |
| SCALE-06 | P2 | law | Per-component dispatch through the unmodified core gives near-linear speedup on the 2 cores available and bit-identical results at every thread count tried. |
| SCALE-07 | P2 | defect | The core's v1 report is not byte-identical across thread counts on dense components; ADR-017 fixed this for m1 only, and the product's G1 holds only because it does not read the affected fields. |
| SCALE-08 | P2 | defect | Audit time is quadratic in the number of components that have no recorded value. |
| SCALE-09 | P2 | gap | Cost per component has no bound: it follows the component's conditioning (diameter), not its size, and HOLE-N10 records the symptom without a law. |
| SCALE-10 | P2 | defect | Peak memory is 12-15 KB per coordinate, three quarters of it copies made before any linear algebra. |
| SCALE-11 | P2 | defect | The product talks to the linked core through a JSON string, and the core then runs an SVD on every 1x1 edge map. |
| SCALE-14 | P2 | gap | Nothing in the design handles one interior block too large for one core or one machine, and hub coordinates in a schema make such blocks likely. |
| SCALE-15 | P2 | defect | Output size is linear in the graph, and a gate verdict embeds both full audits: a 1-node write returns 48.7 MB. |
| SCALE-16 | P2 | gap | Ingest is whole-file, keeps every property of every node, and the gate copies the base graph, so an export larger than RAM cannot be audited. |
| SCALE-17 | P2 | gap | There is no path across machines, though the quantities the product reports are sums over components and need only a fixed fold to merge. |
| SCALE-18 | P2 | defect | The core's dense caps are cliffs: above 1,500 missing coordinates in one block the uniqueness certificate is dropped, and just below the cap the dense route is slower and 4.5x larger than the iterative route just above it. |
| SCALE-20 | P2 | law | G1 as written ('same inputs ⇒ byte-identical, same host') is too weak for a parallel, incremental, sharded engine and should be replaced by a named determinism contract. |
| SCALE-19 | P3 | defect | On many-small-component graphs about half the audit is product-side bookkeeping on strings, not mathematics. |
| SCALE-21 | P3 | law | Scaling laws are untestable by wall clock in CI; the engine must count its work and report it. |

## Θ5 Provenance, trust, scope, erasure, operations

19 rows · 1 P1 · seats: time, frontier, adversary

| id | sev | kind | claim |
|---|---|---|---|
| ADV-19 | P1 | gap | No fact carries a source, so the gate cannot tell 'agent note, unverified' from a system of record; and the obvious fix — trust as gains — turns low trust into a mute button and lets many low-trust nodes outvote one anchor. |
| ADV-09 | P2 | gap | An agent avoids every check by building its own consistent island: nothing says there is one Policy, so a private Policy node with the value the agent wants makes the shipped bad decision admissible. |
| ADV-11 | P2 | defect | Affine coordinates accept values outside their declared range, so the declared bounds are a scale, not a check. |
| ADV-12 | P2 | gap | Whoever supplies the schema file sets the verdict: τ and ε have no upper bound and no pinning, and the gate prints nothing that tells an operator which policy produced an ADMIT. |
| ADV-14 | P2 | defect | The writeback is six independent auto-commit statements with the run node written first, so a crash or a failed MATCH part-way leaves a SheafRun that claims a verdict whose obstructions, flags and fills are missing or belong to the previous run. |
| ADV-15 | P2 | defect | The audit's three output files are written in place one after another, so a failure leaves report.json and writeback.cypher from the new run beside a summary from the old one, with nothing marking the directory as incomplete. |
| ADV-16 | P2 | defect | Flags written onto user relationships are never cleared, and the supersede step cannot fire across audits because the default run id changes with every graph change — so the database keeps showing conflicts that no longer exist. |
| ADV-17 | P2 | gap | Element identity is an agent-writable property (sg_id) with no uniqueness constraint: one node carrying another's sg_id stops every later audit, and the writeback's match rule would write blame, fills and witnesses onto both. |
| ADV-18 | P2 | gap | There is no way to honour an erasure request: raw user values are copied onto tool-owned nodes that the export hides and the emitter never deletes, and the target design (append-only bitemporal log, digests over content) makes this worse unless it is designed in. |
| ADV-21 | P2 | gap | An operator cannot reconstruct why a write was admitted: ADMIT prints one word, the gate keeps no decision log, and warnings (including a non-converged fill) never reach stdout or block an ADMIT. |
| ADV-22 | P2 | defect | The runbook says only ADMIT deltas reach `write-cypher`, but no such command exists; the only loader is CREATE-only for an empty database, so what the gate judged (replace-by-id) is not what any available write would do. |
| ADV-26 | P2 | gap | Of the recorded holes, N10, N11, N12, N14 and N15 are exploitable today; N13 hides evidence from operators; N9 is cosmetic; N7 and N8 could not be attacked here. |
| FRONT-11 | P2 | gap | Provenance stops at a whole-graph hash; a conflict names two nodes and raw values but not the source episode or span each came from, so 'which two memories disagree and where did each come from' cannot be answered. |
| FRONT-17 | P2 | opportunity | There is no notion of user, session, agent or tenant scope, which every deployed memory layer has as namespacing; a sheaf can do strictly more by making scopes a cover with checked restriction maps. |
| TIME-08 | P2 | defect | Supersession is keyed on run id, and the default run id changes whenever the graph changes, so obstructions from an earlier graph state stay live forever and per-node blame goes stale. |
| TIME-13 | P2 | defect | The tool writes its results onto user nodes and relationships, so with CDC on, each audit emits change events for the elements it audited and the audit-of-a-delta loop feeds itself. |
| TIME-14 | P2 | gap | Facts have no author, so 'what did agent A believe at time T' and 'two agents disagree' versus 'one agent changed its mind' cannot be told apart. |
| TIME-15 | P2 | gap | An append-only, never-delete design has no erasure path, and the tool copies raw user values into derived nodes that would survive erasure of the source. |
| ADV-24 | P3 | gap | Idempotence across tool versions is undefined: the run node records neither the tool version nor the report format, and the default run id ignores both, so a newer build silently overwrites an older build's verdict under the same id with different semantics. |

## Θ6 An operad with content (step relations, black-boxing)

5 rows · 1 P1 · seats: math, frontier, adversary

| id | sev | kind | claim |
|---|---|---|---|
| MATH-07 | P1 | law | The operad is syntactic: a step relates its inputs to its outputs by nothing, so composition can neither preserve nor break consistency; giving each step a linear relation makes cohomology depend on what is substituted, and then the bridge law has content. |
| ADV-23 | P2 | defect | Removing a step from a skill does not remove it from the persisted procedural graph: an agent reading the graph still finds the retired step wired to the output, and the persisted skill no longer satisfies O1. |
| FRONT-22 | P2 | opportunity | Typed operadic composition of skills is ahead of anything in the memory products surveyed, but it is disconnected from memory and its bridge law is a counting identity, so it earns no measurable advantage yet. |
| MATH-23 | P2 | gap | The coordinate-split encoding cannot express a constraint that mixes coordinates (total = a + b, a rotation, a unit conversion with offset), which typed step semantics and realistic schemas need; and the exact uniqueness test F3 exists only for scalar stalks. |
| MATH-25 | P3 | gap | No law connects the three compositions the target needs (skills by substitution, memory regions by gluing, time by concatenating intervals); each is checked by a separate ad-hoc statement, so nothing forces them to commute. |

## Θ7 Read path, capability and evaluation

15 rows · 5 P1 · seats: math, time, frontier

| id | sev | kind | claim |
|---|---|---|---|
| FRONT-03 | P1 | gap | The system has no read path: nothing takes a question or a key and returns memories, so it is a write-side checker, not a memory. |
| FRONT-04 | P1 | gap | Input must already be a typed property graph; there is no path from dialogue or documents to facts, and every public memory benchmark starts from raw conversation. |
| FRONT-05 | P1 | gap | There is no result on any external benchmark, so 'frontier' is currently an unfalsifiable claim. |
| FRONT-14 | P1 | opportunity | Contradiction handling is where every published memory system scores worst, and it is the one capability this design already has in located, deterministic form; this is the only place a near-term frontier claim is reachable. |
| FRONT-20 | P1 | law | The honest frontier claim available is 'best published conflict resolution with located witnesses, at non-inferior update/temporal accuracy', and it is decided by three public subsets plus one ablation. |
| FRONT-07 | P2 | defect | Stalks are real-valued only (number, bool, affine, ordinal), so open-vocabulary and free-text facts, which are most of conversational memory, cannot be represented and are refused. |
| FRONT-08 | P2 | gap | Conflict detection only works across relationships that already exist, so two unresolved records of the same entity that contradict each other audit as coherent; entity resolution is assumed, not provided or checked. |
| FRONT-12 | P2 | gap | There is no consolidation or background ('sleep-time') pass; the systems with the top published long-memory scores are built around one. |
| FRONT-15 | P2 | gap | Agents cannot use the Rust runtime as memory: its only surface is a file CLI, and the one MCP server in the repo is Python with six analysis tools and no remember or recall. |
| MATH-14 | P2 | opportunity | The closest temporal agent-memory prior art stores four timestamps per edge but decides invalidation by LLM comparison with no deterministic check; a sheaf obstruction gives the missing validator and the candidate set for supersession. |
| TIME-28 | P2 | opportunity | The product has no temporal acceptance test, while the field's benchmarks score exactly the abilities the design lacks. |
| FRONT-18 | P3 | opportunity | No published retriever uses consistency as a ranking or abstention signal; coherence-tagged recall would be new and is directly measurable on abstention and contradiction categories. |
| FRONT-21 | P3 | law | Published memory scores are not comparable across vendors, so any number this project reports needs its full protocol attached or it will be discounted like the others. |
| FRONT-23 | P3 | law | Four existing properties are genuinely ahead of the surveyed systems and should be kept as v2 global laws: deterministic verdicts, every reject names a witness, unreadable values never pass as missing, and no flag on an agreeing graph. |
| FRONT-24 | P3 | gap | The schema is a hand-written, closed file with no versioning or migration, while conversational memory needs new entity and attribute types continuously. |

