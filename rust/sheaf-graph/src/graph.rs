//! 1.1 ingest : JSONL → PropertyGraph. Accepts the shape of `apoc.export.json.all(…, {jsonFormat:'JSON_LINES'})` and of
//! the APOC-free query in `neo4j/cypher/export.cypher` (same shape):
//!   {"type":"node","id":"…","labels":[…],"properties":{…}}
//!   {"type":"relationship","id":"…","label":"TYPE","start":{"id":"…"},"end":{"id":"…"},"properties":{…}}
//! Laws: N1 total (every line → element or named error) · N2 canonical (sorted, no duplicate ids) · N3 closed.
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Node { pub id: String, pub labels: Vec<String>, pub props: BTreeMap<String, Value> }
#[derive(Debug, Clone, PartialEq)]
pub struct Rel { pub id: String, pub ty: String, pub start: String, pub end: String, pub props: BTreeMap<String, Value> }

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graph { pub nodes: Vec<Node>, pub rels: Vec<Rel> }

#[derive(Debug, Clone, PartialEq)]
pub struct IngestError { pub line: usize, pub reason: String }
impl std::fmt::Display for IngestError { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "line {}: {}", self.line, self.reason) } }

fn id_of(v: Option<&Value>) -> Option<String> {
    match v? { Value::String(s) => Some(s.clone()), Value::Number(n) => Some(n.to_string()),
               Value::Object(o) => id_of(o.get("id")), _ => None }
}
fn props_of(v: Option<&Value>) -> Result<BTreeMap<String, Value>, String> {
    match v { None | Some(Value::Null) => Ok(BTreeMap::new()),
              Some(Value::Object(o)) => Ok(o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
              _ => Err("properties must be an object".into()) }
}

/// Parse lines without the closure check (used for deltas, whose relationships may point into a base graph).
pub fn parse_lines(text: &str) -> Result<Graph, Vec<IngestError>> {
    let (mut g, mut errs) = (Graph::default(), vec![]);
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1; let t = raw.trim();
        if t.is_empty() { continue; }
        let v: Value = match serde_json::from_str(t) { Ok(v) => v, Err(e) => { errs.push(IngestError { line, reason: format!("not JSON: {e}") }); continue; } };
        let kind = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let props = match props_of(v.get("properties")) { Ok(p) => p, Err(e) => { errs.push(IngestError { line, reason: e }); continue; } };
        match kind {
            "node" => {
                let Some(id) = id_of(v.get("id")) else { errs.push(IngestError { line, reason: "node without id".into() }); continue; };
                let labels: Vec<String> = match v.get("labels") { Some(Value::Array(a)) if a.iter().all(|x| x.is_string()) =>
                    { let mut l: Vec<String> = a.iter().map(|x| x.as_str().unwrap().to_string()).collect(); l.sort(); l.dedup(); l }
                    None => vec![], _ => { errs.push(IngestError { line, reason: format!("node {id}: labels must be a list of strings") }); continue; } };
                g.nodes.push(Node { id, labels, props });
            }
            "relationship" => {
                let Some(id) = id_of(v.get("id")) else { errs.push(IngestError { line, reason: "relationship without id".into() }); continue; };
                let ty = v.get("label").or_else(|| v.get("relType")).and_then(|x| x.as_str());
                let Some(ty) = ty else { errs.push(IngestError { line, reason: format!("relationship {id}: missing label (its type)") }); continue; };
                let (Some(s), Some(e)) = (id_of(v.get("start")), id_of(v.get("end"))) else { errs.push(IngestError { line, reason: format!("relationship {id}: missing start/end") }); continue; };
                g.rels.push(Rel { id, ty: ty.to_string(), start: s, end: e, props });
            }
            other => errs.push(IngestError { line, reason: format!("unknown element type {other:?} (expected node or relationship)") }),
        }
    }
    canonicalize(&mut g, &mut errs);
    if errs.is_empty() { Ok(g) } else { Err(errs) }
}

fn canonicalize(g: &mut Graph, errs: &mut Vec<IngestError>) {
    g.nodes.sort_by(|a, b| a.id.cmp(&b.id)); g.rels.sort_by(|a, b| a.id.cmp(&b.id));
    for w in g.nodes.windows(2) { if w[0].id == w[1].id { errs.push(IngestError { line: 0, reason: format!("duplicate node id {}", w[0].id) }); } }
    for w in g.rels.windows(2) { if w[0].id == w[1].id { errs.push(IngestError { line: 0, reason: format!("duplicate relationship id {}", w[0].id) }); } }
}

fn closure(g: &Graph) -> Vec<IngestError> {
    let ids: BTreeSet<&str> = g.nodes.iter().map(|n| n.id.as_str()).collect();
    g.rels.iter().filter(|r| !ids.contains(r.start.as_str()) || !ids.contains(r.end.as_str()))
        .map(|r| IngestError { line: 0, reason: format!("relationship {} points at a node that is not in the graph ({} -> {})", r.id, r.start, r.end) }).collect()
}

/// 1.1 ingest with N1–N3.
pub fn ingest(text: &str) -> Result<Graph, Vec<IngestError>> {
    let g = parse_lines(text)?;
    let e = closure(&g); if e.is_empty() { Ok(g) } else { Err(e) }
}

impl Graph {
    pub fn node(&self, id: &str) -> Option<&Node> { self.nodes.binary_search_by(|n| n.id.as_str().cmp(id)).ok().map(|i| &self.nodes[i]) }
    /// base ∪ Δ: a delta element replaces the base element with the same id; the result is re-checked (N2, N3).
    pub fn merge(&self, delta: &Graph) -> Result<Graph, Vec<IngestError>> {
        let mut nodes: BTreeMap<String, Node> = self.nodes.iter().map(|n| (n.id.clone(), n.clone())).collect();
        for n in &delta.nodes { nodes.insert(n.id.clone(), n.clone()); }
        let mut rels: BTreeMap<String, Rel> = self.rels.iter().map(|r| (r.id.clone(), r.clone())).collect();
        for r in &delta.rels { rels.insert(r.id.clone(), r.clone()); }
        let g = Graph { nodes: nodes.into_values().collect(), rels: rels.into_values().collect() };
        let e = closure(&g); if e.is_empty() { Ok(g) } else { Err(e) }
    }
}
