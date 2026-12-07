// sheaf overlay — saved read queries for Neo4j Browser / Bloom over the structure written by
// `sheaf-chrono overlay … --cypher` (labels SheafConflict, SheafClaim, SheafFill; rel types SHEAF_WITNESS,
// SHEAF_CLAIMS, SHEAF_FILLS; domain props sheaf_block, sheaf_status). Read-only. No styling: no verified
// platform atom backs a styling syntax (neo4j/RESEARCH/04-platform.atoms.jsonl).

// 1. Conflicts and their witness pairs (the two nodes whose values disagree most in the block)
MATCH (c:SheafConflict)-[w:SHEAF_WITNESS]->(n)
RETURN c.block AS block, c.omega AS omega, c.kind AS kind, w.side AS side, n, c.witness_u AS u, c.witness_v AS v
ORDER BY c.omega DESC, block, side;

// 2. Contested claims: one key, several agents, different values
MATCH (k:SheafClaim {contested: true})-[:SHEAF_CLAIMS]->(n)
RETURN n, k.attr AS attr, k.value AS value, k.agent AS agent, k.source AS source, k.fact AS fact
ORDER BY attr, agent;

// 3. Quarantined claims: kept, reported, not applied — with their provenance
MATCH (k:SheafClaim {quarantined: true})-[:SHEAF_CLAIMS]->(n)
RETURN n, k.attr AS attr, k.value AS value, k.agent AS agent, k.source AS source, k.fact AS fact, k.vf AS vf, k.vt AS vt
ORDER BY k.agent, k.fact;

// 4. Fills: values the structure implies for missing or omitted properties
MATCH (f:SheafFill)-[:SHEAF_FILLS]->(n)
RETURN n, f.prop AS prop, f.decoded AS decoded, f.grounded AS grounded, f.unique AS unique, f.block AS block
ORDER BY f.coord;

// 5. One block: its member nodes, their status, and any conflict found on it ($block = a block key)
MATCH (n) WHERE $block IN n.sheaf_block
OPTIONAL MATCH (c:SheafConflict {block: $block})
RETURN n, n.sheaf_status AS status, c.omega AS omega, c.witness_u AS u, c.witness_v AS v;
