//! 1.1 ingest : Files → RawCorpus. A folder of Markdown notes with front matter, or a JSON corpus file.
//!
//!   ---
//!   id: note-id            kind: source | claim | topic       status: verified | partly verified | ...
//!   parent: source-id      assertive: 1 (or true)             about: [topic-a, topic-b]
//!   same_slug: [other-id]
//!   ---
//!   body with [[wikilinks]]  → related edges
//!
//! N1 (total, non-lossy): every `parent`, `about`, `same_slug` entry and every [[wikilink]] becomes an edge, or a named
//! entry in `ingest_errors` (dangling target, self-link) — nothing is silently dropped. A `parent` that is not a note stays
//! an edge, so validate refuses it: a claim is checked against its parent, and without one it is not checked at all. N2 (canonical): nodes sorted by
//! id, edges de-duplicated on (type, u, v) and sorted, so the same folder always yields the same RawCorpus.
use crate::types::*;
use std::collections::BTreeMap;
use std::path::Path;

pub fn load(path: &Path) -> Result<RawCorpus, String> {
    if path.is_dir() { load_markdown_folder(path) } else { load_json(path) }
}

pub fn load_json(path: &Path) -> Result<RawCorpus, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("corpus json: {e}"))
}

pub fn load_markdown_folder(folder: &Path) -> Result<RawCorpus, String> {
    let mut files: Vec<_> = std::fs::read_dir(folder).map_err(|e| format!("read dir {}: {e}", folder.display()))?
        .filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "md").unwrap_or(false)).collect();
    files.sort();
    let mut c = RawCorpus::default();
    for f in &files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("read {}: {e}", f.display()))?;
        let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let (fm, body) = front_matter(&text);
        let id = req_scalar(&stem, "id", fm.get("id"), &stem)?;
        let kind = req_scalar(&id, "kind", fm.get("kind"), "source")?;
        let status = req_scalar(&id, "status", fm.get("status"), "unverified")?;
        let assertive = if kind == "claim" { fm.get("assertive").map(|v| assertive(&id, v)).transpose()?.unwrap_or(0) } else { 0 };
        let parents = fm.get("parent").map(list).unwrap_or_default();
        if kind == "claim" {
            if parents.is_empty() { c.ingest_errors.push(format!("claim without parent: {id}")); }
            for p in parents { c.edges.push(RawEdge { u: p, v: id.clone(), ty: "claim_of".into() }); }
        } else {
            for p in parents { c.ingest_errors.push(format!("parent on non-claim {kind}:{id}->{p}")); }
        }
        for t in fm.get("about").map(list).unwrap_or_default() { c.edges.push(RawEdge { u: id.clone(), v: t, ty: "about".into() }); }
        for s in fm.get("same_slug").map(list).unwrap_or_default() { c.edges.push(RawEdge { u: id.clone(), v: s, ty: "same_slug".into() }); }
        let (links, wl_errs) = wikilinks(&id, &body);
        c.ingest_errors.extend(wl_errs);
        for l in links { c.edges.push(RawEdge { u: id.clone(), v: l, ty: "related".into() }); }
        c.nodes.push(RawNode { id, kind, status, assertive });
    }
    canonicalise(&mut c);
    Ok(c)
}

/// Read strictly: a word taken for 0 would turn an overclaim into a hedge.
fn assertive(id: &str, v: &Fm) -> Result<u8, String> {
    match scalar(v).unwrap_or_default().to_ascii_lowercase().as_str() {
        "1" | "true" => Ok(1),
        "0" | "false" => Ok(0),
        _ => Err(format!("corpus invalid:\n  {id}: assertive must be 1, 0, true or false, got {v:?}")),
    }
}

/// N1 + N2: dangling / self links become named errors, except a claim's parent (validate refuses it); the rest is a sorted set.
fn canonicalise(c: &mut RawCorpus) {
    let ids: std::collections::BTreeSet<&str> = c.nodes.iter().map(|n| n.id.as_str()).collect();
    let mut keep: BTreeMap<(String, String, String), RawEdge> = BTreeMap::new();
    let mut errs = std::mem::take(&mut c.ingest_errors);
    for e in c.edges.drain(..) {
        if e.ty != "claim_of" && (!ids.contains(e.u.as_str()) || !ids.contains(e.v.as_str())) { errs.push(format!("dangling link {}:{}->{}", e.ty, e.u, e.v)); continue; }
        if e.ty != "claim_of" && e.u == e.v { errs.push(format!("self-link {}:{}", e.ty, e.u)); continue; }
        keep.insert((e.ty.clone(), e.u.clone(), e.v.clone()), e);
    }
    c.edges = keep.into_values().collect();
    c.nodes.sort_by(|a, b| a.id.cmp(&b.id));
    errs.sort(); errs.dedup();
    c.ingest_errors = errs;
}

// ---------------------------------------------------------------------------------------------- parsing
#[derive(Debug, Clone)]
enum Fm { Scalar(String), List(Vec<String>) }
fn scalar(v: &Fm) -> Option<String> { match v { Fm::Scalar(s) => Some(s.clone()), Fm::List(_) => None } }
fn req_scalar(ctx: &str, field: &str, v: Option<&Fm>, default: &str) -> Result<String, String> {
    match v {
        None => Ok(default.to_string()),
        Some(Fm::Scalar(s)) => Ok(s.clone()),
        Some(Fm::List(l)) => Err(format!("corpus invalid:\n  {ctx}: {field} must be a string, got {l:?}")),
    }
}
fn list(v: &Fm) -> Vec<String> {
    match v {
        Fm::List(l) => l.clone(),
        Fm::Scalar(s) => { let s = s.trim(); if s.is_empty() { vec![] } else { vec![s.to_string()] } }
    }
}

fn front_matter(text: &str) -> (BTreeMap<String, Fm>, String) {
    let mut fm = BTreeMap::new();
    let t = text.strip_prefix("\u{feff}").unwrap_or(text);
    let Some(rest) = t.strip_prefix("---") else { return (fm, text.to_string()) };
    let Some(nl) = rest.find('\n') else { return (fm, text.to_string()) };
    if !rest[..nl].trim().is_empty() { return (fm, text.to_string()); }
    let rest = &rest[nl + 1..];
    let Some(end) = rest.find("\n---") else { return (fm, text.to_string()) };
    let block = &rest[..end];
    let mut body = &rest[end + 4..];
    if let Some(nl) = body.find('\n') { body = &body[nl + 1..]; } else { body = ""; }
    for line in block.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim();
        let val = if v.starts_with('[') && v.ends_with(']') {
            Fm::List(v[1..v.len() - 1].split(',').map(|x| x.trim().trim_matches(|c| c == '\'' || c == '"').trim().to_string()).filter(|x| !x.is_empty()).collect())
        } else { Fm::Scalar(v.trim_matches(|c| c == '\'' || c == '"').to_string()) };
        fm.insert(k.trim().to_string(), val);
    }
    (fm, body.to_string())
}

fn wikilinks(id: &str, body: &str) -> (Vec<String>, Vec<String>) {
    let (mut links, mut errs) = (vec![], vec![]);
    let mut i = 0;
    let n = body.len();
    while i < n {
        let Some(rel) = body[i..].find("[[") else { break };
        let after = i + rel + 2;
        let tail = &body[after..];
        let close = tail.find("]]");
        let nl = tail.find('\n');
        let next_open = tail.find("[[");
        let end_rel = [nl, next_open].into_iter().flatten().min().unwrap_or(tail.len());
        if let Some(c) = close {
            if c < end_rel {
                let inner = &tail[..c];
                let target = inner.split(|ch| ch == '|' || ch == '#').next().unwrap_or("").trim();
                if !target.is_empty() { links.push(target.to_string()); }
                else { errs.push(format!("blank wikilink in {id}")); }
                i = after + c + 2;
                continue;
            }
        }
        let snippet = tail[..end_rel].trim();
        errs.push(format!("unclosed wikilink in {id}: [[{snippet}"));
        i = after + end_rel;
    }
    (links, errs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn front_matter_lists_and_links() {
        let (fm, body) = front_matter("---\nid: a\nabout: [t1, 't2']\n---\nsee [[b|alias]] and [[c#sec]]");
        assert_eq!(scalar(fm.get("id").unwrap()).unwrap(), "a");
        assert_eq!(list(fm.get("about").unwrap()), vec!["t1", "t2"]);
        assert_eq!(wikilinks("a", &body), (vec!["b".to_string(), "c".to_string()], vec![]));
    }
    #[test]
    fn dangling_is_named_not_dropped() {
        let mut c = RawCorpus { nodes: vec![RawNode { id: "a".into(), kind: "source".into(), status: "verified".into(), assertive: 0 }],
                                edges: vec![RawEdge { u: "a".into(), v: "zzz".into(), ty: "related".into() }, RawEdge { u: "a".into(), v: "a".into(), ty: "related".into() }], ingest_errors: vec![] };
        canonicalise(&mut c);
        assert!(c.edges.is_empty());
        assert_eq!(c.ingest_errors, vec!["dangling link related:a->zzz", "self-link related:a"]);
    }
}
