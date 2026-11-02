//! 1.2 validate : RawCorpus → Corpus. V1: refuse unknown status / kind / edge type, unknown endpoint, self-loop,
//! duplicate node id, duplicate edge — each refusal names the item. Only a corpus that passes is ever encoded, so the
//! encoder's precondition (LAWS.bend L1 / I-1: endpoints valid) holds by construction.
use crate::types::*;
use std::collections::BTreeSet;

pub fn validate(raw: &RawCorpus) -> Result<Corpus, Vec<String>> {
    let mut errs = vec![];
    let mut nodes: Vec<Node> = vec![];
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for n in &raw.nodes {
        if !seen.insert(n.id.as_str()) { errs.push(format!("duplicate node id {}", n.id)); }
        let kind = Kind::parse(&n.kind); let status = Status::parse(&n.status);
        if kind.is_none() { errs.push(format!("{}: unknown kind {:?}", n.id, n.kind)); }
        if status.is_none() { errs.push(format!("{}: unknown status {:?}", n.id, n.status)); }
        if n.assertive > 1 { errs.push(format!("{}: assertive must be 0 or 1, got {}", n.id, n.assertive)); }
        if let (Some(kind), Some(status)) = (kind, status) {
            nodes.push(Node { id: n.id.clone(), kind, status, assertive: kind == Kind::Claim && n.assertive == 1 });
        }
    }
    let mut edges: Vec<CEdge> = vec![];
    let mut seen_e: BTreeSet<(String, String, String)> = BTreeSet::new();
    for e in &raw.edges {
        let Some(ty) = EdgeType::parse(&e.ty) else { errs.push(format!("edge {}:{}->{}: unknown type", e.ty, e.u, e.v)); continue };
        if !seen.contains(e.u.as_str()) || !seen.contains(e.v.as_str()) { errs.push(format!("edge {}:{}->{}: unknown endpoint", e.ty, e.u, e.v)); continue; }
        if e.u == e.v { errs.push(format!("edge {}:{}->{}: self-loop", e.ty, e.u, e.v)); continue; }
        if !seen_e.insert((e.ty.clone(), e.u.clone(), e.v.clone())) { errs.push(format!("edge {}:{}->{}: duplicate", e.ty, e.u, e.v)); continue; }
        if ty == EdgeType::ClaimOf {
            // claim_of reads s on the source and a on the claim: the v end must be a claim
            if let Some(v) = nodes.iter().find(|n| n.id == e.v) { if v.kind != Kind::Claim { errs.push(format!("edge claim_of:{}->{}: target is a {}, not a claim", e.u, e.v, v.kind.name())); continue; } }
        }
        edges.push(CEdge { ty, u: e.u.clone(), v: e.v.clone() });
    }
    if !errs.is_empty() { return Err(errs); }
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    edges.sort();
    Ok(Corpus { nodes, edges, ingest_errors: raw.ingest_errors.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raw(nodes: &[(&str, &str, &str)], edges: &[(&str, &str, &str)]) -> RawCorpus {
        RawCorpus { nodes: nodes.iter().map(|(i, k, s)| RawNode { id: i.to_string(), kind: k.to_string(), status: s.to_string(), assertive: 0 }).collect(),
                    edges: edges.iter().map(|(t, u, v)| RawEdge { ty: t.to_string(), u: u.to_string(), v: v.to_string() }).collect(), ingest_errors: vec![] }
    }
    #[test]
    fn names_every_refusal() {
        let r = raw(&[("a", "source", "verified"), ("a", "blob", "maybe"), ("b", "topic", "unverified")],
                    &[("related", "a", "a"), ("knows", "a", "b"), ("related", "a", "zz"), ("about", "a", "b"), ("about", "a", "b"), ("claim_of", "a", "b")]);
        let errs = validate(&r).unwrap_err();
        for want in ["duplicate node id a", "a: unknown kind \"blob\"", "a: unknown status \"maybe\"", "edge related:a->a: self-loop",
                     "edge knows:a->b: unknown type", "edge related:a->zz: unknown endpoint", "edge about:a->b: duplicate", "edge claim_of:a->b: target is a topic, not a claim"] {
            assert!(errs.iter().any(|e| e == want), "missing {want:?} in {errs:?}");
        }
    }
    #[test]
    fn canonical_order() {
        let r = raw(&[("b", "source", "verified"), ("a", "source", "verified"), ("t", "topic", "unverified")], &[("related", "b", "a"), ("about", "a", "t")]);
        let c = validate(&r).unwrap();
        assert_eq!(c.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), vec!["a", "b", "t"]);
        assert_eq!(c.edges[0].label(), "related:b->a");
        assert_eq!(c.edges[1].label(), "about:a->t");
    }
}
