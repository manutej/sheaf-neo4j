# REVIEW — cold read of the seven skills (meta-suite `meta-review`)

Assumption: no separate reviewer session could be spawned inside the lane's time box, so this is a
self-check performed after the skills were finished, reading each SKILL.md as a first-time user
would. The orchestrator's independent review (check M6) remains the real second pair of eyes.

Lenses: Correctness (do commands and exit codes hold?), Evidence (is every Neo4j claim cited and
labelled?), Coherence (do skills, cli.md and the contract agree?), Robustness (what breaks under
real input?), Clarity, Adversarial.

## Findings

### P1 — must fix (all closed)

| # | lens | defect | remedy | status |
|---|---|---|---|---|
| 1 | Correctness | `sheaf-audit-gate` exit codes: the contract suggests a clean import audits to 0, but `audit` on the freshly imported loan graph returns 2 (the fixture is seeded with disagreeing decisions); and a first run piped through `head` reported `gate` as 0 (the pipe's code) where the real code is 2. | Ran every step on the loan fixture; wrote the observed codes (import 0, audit 2, gate 2, commit-bad 2, commit-fix 0, recall 0 = 480000). | closed |
| 2 | Coherence | Committing the fix as a different agent than the import turns a supersession into an agent disagreement (observed: commit-fix exit 2 as `officer`, exit 0 as `loader`). | Walkthrough uses one agent throughout and says why agent matters. | closed |
| 3 | Evidence | The contract says 4 of 77 atoms are unverified (`S`), but the mirror carries many vocabularies (`web`, `memory`, `search`, `c7…`, missing). Citing a `memory`-tier GDS atom as fact would mislead. | Rule fixed as "verified is not exactly V → unverified"; every GDS/GenAI/platform citation is labelled; the test enforces it line by line. | closed |
| 4 | Robustness | `sheaf-ingest` extraction prompt asked the model to emit character offsets, which models miscount; every triple would then be rejected on the span check. | Prompt now copies the quote verbatim and derives offsets by an exact search over the document's characters; unfindable quotes are dropped. | closed |
| 5 | Coherence | `ATOMS-INDEX.md` and `cli.md` named paths outside the plugin, breaking "self-contained". | Reworded; `law_c_skill_wellformed` now scans the plugin's own text for outside paths. | closed |

### P2 — should fix (open)

- Evidence · `sheaf-overlay` describes the viewer rail and the Cypher writeback from the frozen
  design while lane A is still building them. Mitigated: the skill tells Claude to open the generated
  files and describe what is there, and to say "not implemented" if the verb is still a stub.
  Re-check against lane A's merged output (M5).
- Coherence · `sheaf-ingest` commands are unexercised (lane B in flight); exit codes are stated only
  as F6 says. Run them on lane B's fixtures after merge (M5).
- Robustness · "character offsets" is ambiguous between Unicode scalars and UTF-16 units; the prompt
  says Unicode characters. Confirm against lane B's span check.

### P3 — nice to fix (open)

- ATOMS-INDEX lines show the raw `verified` value but not the word "unverified" per line; the rule
  is stated once at the top.
- Descriptions are long; trimming would sharpen triggering.

## Blind-spot probes

- Hardest decision: whether to read "unverified" as only `S` (contract text) or as anything not `V`
  (contract rule). Chose the stricter rule; it labels almost all non-Cypher atoms unverified.
- Rejected alternative: a generated per-skill atom table. Rejected to keep skill bodies under ~80
  lines; ATOMS-INDEX does that job.
- Least confident: the overlay and ingest skills, which describe code being written in parallel.

## Lesson atom

`pattern` — Documentation that states exit codes or tool behaviour must be produced by running the
commands, not by reading the contract; the loan fixture alone disagreed with the contract-derived
codes in two places.
