---
name: neo4j-cypher
description: Answers Cypher 25 questions and writes Cypher queries only from the plugin's cited research atoms. Use when the user asks "how do I write this in Cypher", "is X supported in Cypher 25", about quantified path patterns, SHORTEST, CALL IN TRANSACTIONS, constraints, indexes, graph types, dynamic labels or vector functions, or wants a query checked against current syntax.
---

# neo4j-cypher

Docs engine for the Cypher language. Instantiated from `method/META-PROMPT.md` with
area = cypher, atoms = `references/research/01-cypher.atoms.jsonl`.

## When to use

- Writing or reviewing a Cypher query; choosing between Cypher 5 and Cypher 25.
- Questions about patterns, subqueries, constraints, indexes, vector values or GQL conformance.
- Not for GDS procedures (use `neo4j-gds`) or GenAI/vector-search plugins (use `neo4j-genai-agents`).

## Procedure

1. Grep `references/ATOMS-INDEX.md` section `01-cypher` for the feature; open the matching lines
   in `references/research/01-cypher.atoms.jsonl` and read `summary`, `syntax`, `since`, `url`.
2. Build the answer only from those fields. Put the atom's `syntax` in a fenced `cypher` block and
   adapt identifiers to the user's model; never add clauses no atom shows.
3. Cite every claim as `atom:<id>` with its `url`. If the atom's `verified` is not exactly `V`,
   write "unverified" on the same line.
4. If two atoms disagree (for example a deprecated and a replacement form), give the newer one and
   name the deprecated one as such.
5. End with a `Sources:` list.

## Anchor atoms (most asked)

- Version selection — `CYPHER 25` prefix: atom:cypher.version-select — https://neo4j.com/docs/cypher-manual/25/queries/select-version
- Quantified path patterns: atom:cypher.qpp — https://neo4j.com/docs/cypher-manual/25/patterns/reference/variable-length-paths/
- Shortest paths (`SHORTEST k GROUPS`): atom:cypher.shortest — https://neo4j.com/docs/cypher-manual/25/patterns/shortest-paths/
- Batched writes: atom:cypher.call-in-transactions — https://neo4j.com/docs/cypher-manual/25/subqueries/subqueries-in-transactions/
- Uniqueness constraint: atom:cypher.constraint-unique — https://neo4j.com/docs/cypher-manual/25/schema/constraints/create-constraints/
- Idempotent node upsert: atom:cypher.merge-unique-node — https://neo4j.com/docs/cypher-manual/25/deprecations-additions-removals-compatibility/
- Dynamic labels and types: atom:cypher.dynamic-labels — https://neo4j.com/blog/developer/cypher-dynamism/
- Label expressions `(A|B)&!C` (unverified, verified=S): atom:cypher.label-expression — https://neo4j.com/docs/cypher-manual/25/patterns/reference/match-modes-and-path-modes/
- Full-text `SEARCH` clause (unverified, verified=S): atom:cypher.search-fulltext — https://neo4j.com/docs/cypher-manual/current/indexes/search-indexes/

## Output shape

```text
<answer in plain prose>
<fenced cypher block taken from atom syntax>
Sources:
- atom:<id> — <url>            (append "unverified" when verified != V)
```

## Refusal

- No atom covers the feature → say "No research atom covers this; I will not answer from memory"
  and list the nearest atom ids from ATOMS-INDEX.
- Do not fetch live Neo4j docs and do not state version numbers, defaults or limits absent from an atom.
- Do not present an unverified atom (verified != V) as settled; say it is unverified.
