# CRAFT — constitution and Definition of Done for sheaf-neo4j skills

Method: meta-suite `meta-craft`. Medium: instructions-for-Claude (markdown) with a typed Rust
contract. Stakes: load-bearing (the skills answer questions users will act on, and drive a log).

## Constitution (the rules that bite here)

1. **Cite or say nothing.** A Neo4j claim without `atom:<id>` + url is not shipped; a gap is said aloud.
2. **Unverified is a label, not a footnote.** Any atom whose `verified` is not `V` is called unverified on the same line.
3. **USAGE is the only CLI truth.** Commands are copied from `references/cli.md`; no invented flags, no flags from memory.
4. **The gate is the only writer.** Skills never tell the user to edit `log.jsonl` by hand; quarantined facts stay visible.
5. **Mirror, don't paraphrase.** `references/research/` is byte-identical to its source; summaries live only in ATOMS-INDEX.
6. **Short and imperative.** A skill body is <= ~80 lines of directives; detail goes in `references/`.
7. **Self-contained.** No path outside the plugin directory; fixtures are named through a variable the user sets.

## Slop vs craft

| slop | craft |
|---|---|
| "Neo4j supports X" from memory | `atom:cypher.qpp` + url, or "no atom covers this" |
| quietly citing a `memory`-tier atom as fact | "(unverified)" on that line |
| `--format json` because it seems plausible | only flags listed in USAGE |
| "then append the fixed fact to the log" | `sheaf-chrono commit …` and read the exit code |
| copying atoms into the skill body | cite ids; atoms stay in references |

## Definition of Done (evidence, per skill)

- [ ] `SKILL.md` exists; frontmatter `name` == directory name; `description` says when to use it.
- [ ] Has `## Refusal` section stating what it refuses and what it says instead.
- [ ] Docs skill: >= 3 `atom:<id>` citations, all resolving (`law_c_citations_resolve`).
- [ ] Every non-V citation line contains "unverified" (same law).
- [ ] Every fenced `sheaf-chrono` line parses against USAGE (`law_c_cli_matches_usage`).
- [ ] CLI walkthrough exit codes were observed by running them on the loan fixture, not guessed.
- [ ] Mirror hashes equal (`law_c_atoms_mirror_research`); manifest parses (`law_c_skill_wellformed`).
- [ ] Proof: `cargo test --release --test lane_c_plugin` green, output pasted in the lane report.
