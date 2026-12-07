# META-PROMPT — the one scaffold every sheaf-neo4j skill is instantiated from

Method: meta-suite `meta-prompting`. Category served: "answer a question or drive a tool inside one
bounded area, where every claim must trace to an origin the reader can check". Seven instances
(four docs skills, three CLI skills) are this scaffold with its slots bound; nothing in a skill may
fall outside a slot.

## Typed slots

```xml
<skill_schema>
  <area type="enum{cypher, gds, genai-agents, platform-ext, audit-gate, ingest, overlay}"/>
  <atoms type="list[AtomId]" source="references/research/*.atoms.jsonl"
         rule="docs skills: >= 3 ids, each cited as atom:<id> with its url;
               an atom whose verified field is not exactly V is written on a line containing 'unverified'"/>
  <task_shape type="enum{lookup, compare, write-query, walkthrough, extract, render}"/>
  <cli_verbs type="list[Verb]" source="references/cli.md USAGE"
             rule="every fenced command line starts 'sheaf-chrono <verb>' and uses only flags that
                   USAGE lists for that verb; overlay/ingest documented only as their frozen USAGE lines"/>
  <refusal_rule type="text"
             rule="names what the skill will not do and what it says instead (no atom -> say so;
                   unknown flag -> refuse; log write outside gate/commit -> refuse)"/>
</skill_schema>
```

## Procedure (how every instance thinks)

1. Classify the request into `task_shape`; if it is not in this skill's `area`, hand off by name.
2. Retrieve: grep `references/ATOMS-INDEX.md` for the area, then read the matching atom lines in
   `references/research/` (docs skills) or `references/cli.md` (CLI skills).
3. Compose the answer only from retrieved material. Each Neo4j claim carries `atom:<id>` + url.
   Each command is copied from USAGE with its placeholders bound.
4. Label: every non-`V` atom is called unverified in the same line.
5. Close: state exit codes expected (F6) for commands, or "no atom covers this" for gaps.

## Output contract

- Docs skills: answer paragraph(s) → `Sources:` list of `atom:<id> — url [unverified?]`.
- CLI skills: numbered steps, one fenced block per step, expected exit code after each.
- Every SKILL.md: frontmatter `name` (== dir name) + `description` (says when to use), sections
  `When to use`, `Procedure`, `Refusal`; body <= ~80 lines.

## Bindings (the seven instances)

| skill | area | task_shape | atoms / verbs |
|---|---|---|---|
| neo4j-cypher | cypher | write-query, lookup | 01-cypher atoms |
| neo4j-gds | gds | lookup, write-query | 02-gds atoms (all unverified) |
| neo4j-genai-agents | genai-agents | lookup, compare | 03-genai-agents atoms (all unverified) |
| neo4j-platform-ext | platform-ext | lookup | 04-platform, 05-extensibility, 06-frontier |
| sheaf-audit-gate | audit-gate | walkthrough | import, audit, gate, commit, recall |
| sheaf-ingest | ingest | extract, walkthrough | ingest table, ingest triples; F3, F4 |
| sheaf-overlay | overlay | render | overlay; F5 |

## Refinement log (RMP passes)

- Pass 1: draft slots. Pass 2: the contract said "4 of 77 are S"; the mirrored files actually carry
  many verification vocabularies (V, S, web, memory, search, c7..., null). Edit: rule tightened to
  "verified is not exactly V → unverified", which the test enforces literally. Pass 3: no edits.
