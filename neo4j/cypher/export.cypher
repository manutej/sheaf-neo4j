// sheaf-graph export: one row per element, in the JSONL shape `sheaf-graph` ingests (no APOC needed).
// Ids are coalesce(x.sg_id, elementId(x)) — the same rule the generated writeback uses to find elements again.
// Run through the Query API (Neo4j 5.19+) and flatten with jq — see neo4j/RUNBOOK.md:
//   curl -s -u neo4j:$PW -H 'Content-Type: application/json' \
//        -d "$(jq -Rs '{statement: .}' neo4j/cypher/export.cypher)" \
//        http://localhost:7474/db/neo4j/query/v2 | jq -c '.data.values[][0]' > graph.jsonl
// The tool's own write-back (SheafRun, SheafObstruction, SheafSkill, SheafStep and their relationships) is excluded.
CYPHER 25
MATCH (n) WHERE NOT any(l IN labels(n) WHERE l IN ['SheafRun', 'SheafObstruction', 'SheafSkill', 'SheafStep'])
RETURN {type: 'node', id: coalesce(n.sg_id, elementId(n)), labels: labels(n), properties: properties(n)} AS row
UNION ALL
MATCH (a)-[r]->(b)
WHERE NOT any(l IN labels(a) + labels(b) WHERE l IN ['SheafRun', 'SheafObstruction', 'SheafSkill', 'SheafStep'])
RETURN {type: 'relationship', id: coalesce(r.sg_id, elementId(r)), label: type(r),
        start: {id: coalesce(a.sg_id, elementId(a))}, end: {id: coalesce(b.sg_id, elementId(b))},
        properties: properties(r)} AS row
