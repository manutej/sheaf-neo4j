//! The specification checker (SPEC §0): the v2 ontology is a machine-readable file, and its structural
//! self-consistency is a theorem this module checks, not a claim. Rules (each violation is named):
//!   K1 unique node, law and hole ids            K2 every node's parent exists; depth ≤ 3; one root
//!   K3 every node has ≥ 1 local law             K4 every edge joins existing siblings and has ≥ 1 interface law
//!   K5 every global law has a non-empty witness list of existing law ids; the witness graph is acyclic
//!   K6 laws of tier R/X/S name a test fn that exists in the given test sources; tier C names a sheaf-core test
//!   K7 every P1 ledger row is addressed by ≥ 1 existing law or hole
//!   K8 laws in executed nodes have an executed tier (R/X/S/C/P); laws in target nodes have TARGET/B/H/HOLE
//!   K9 every law's scope exists (a node id, 'from->to' edge, or 'root'); every law in an edge's list exists and is interface-level
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub signature: String,
    pub parent: Option<String>,
    #[serde(default = "exec")]
    pub status: String,
}
fn exec() -> String {
    "executed".into()
}
#[derive(Debug, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub laws: Vec<String>,
}
#[derive(Debug, Deserialize)]
pub struct Law {
    pub id: String,
    pub level: String,
    pub scope: String,
    #[serde(default)]
    pub statement: String,
    pub tier: String,
    #[serde(default)]
    pub test: Option<String>,
    #[serde(default)]
    pub witness: Vec<String>,
    #[serde(default)]
    pub ledger: Vec<String>,
}
#[derive(Debug, Deserialize)]
pub struct Hole {
    pub id: String,
    #[serde(default)]
    pub statement: String,
    #[serde(default)]
    pub ledger: Vec<String>,
}
#[derive(Debug, Deserialize)]
pub struct Spec {
    pub version: String,
    pub root: String,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    pub laws: Vec<Law>,
    #[serde(default)]
    pub holes: Vec<Hole>,
    #[serde(default)]
    pub addresses: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Default)]
pub struct Report {
    pub violations: Vec<String>,
    pub nodes: usize,
    pub laws: usize,
    pub holes: usize,
    pub tests_named: usize,
    pub p1_rows: usize,
}

fn depth(id: &str) -> usize {
    id.split('.').count() - 1
}

/// `tests`: the text of every test source; `core_tests`: text of sheaf-core sources; `ledger`: ledger.jsonl text.
pub fn check(spec: &Spec, tests: &str, core_tests: &str, ledger: &str) -> Report {
    let mut v = vec![];
    let mut ids = BTreeSet::new();
    for n in &spec.nodes {
        if !ids.insert(n.id.clone()) {
            v.push(format!("K1 duplicate node id {}", n.id));
        }
    }
    let mut law_ids = BTreeSet::new();
    for l in &spec.laws {
        if !law_ids.insert(l.id.clone()) {
            v.push(format!("K1 duplicate law id {}", l.id));
        }
    }
    let mut hole_ids = BTreeSet::new();
    for h in &spec.holes {
        if !hole_ids.insert(h.id.clone()) || law_ids.contains(&h.id) {
            v.push(format!("K1 duplicate hole id {}", h.id));
        }
    }
    let nodes: BTreeMap<&str, &Node> = spec.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    // K2
    let roots: Vec<&Node> = spec.nodes.iter().filter(|n| n.parent.is_none()).collect();
    if roots.len() != 1 || roots[0].id != spec.root {
        v.push(format!(
            "K2 exactly one root {} expected, found {:?}",
            spec.root,
            roots.iter().map(|n| &n.id).collect::<Vec<_>>()
        ));
    }
    for n in &spec.nodes {
        if let Some(p) = &n.parent {
            if !nodes.contains_key(p.as_str()) {
                v.push(format!("K2 node {} has missing parent {p}", n.id));
            } else if !n.id.starts_with(&format!("{p}.")) || depth(&n.id) != depth(p) + 1 {
                v.push(format!("K2 node {} is not a direct child id of {p}", n.id));
            }
        }
        if depth(&n.id) > 3 {
            v.push(format!("K2 node {} is deeper than 3", n.id));
        }
        if n.status != "executed" && n.status != "target" {
            v.push(format!("K2 node {} has status {:?}", n.id, n.status));
        }
    }
    // K3 + K9 scopes
    let edge_key = |e: &Edge| format!("{}->{}", e.from, e.to);
    let edges: BTreeMap<String, &Edge> = spec.edges.iter().map(|e| (edge_key(e), e)).collect();
    let laws: BTreeMap<&str, &Law> = spec.laws.iter().map(|l| (l.id.as_str(), l)).collect();
    for l in &spec.laws {
        match l.level.as_str() {
            "global" => {
                if l.scope != "root" && !nodes.contains_key(l.scope.as_str()) {
                    v.push(format!("K9 global law {} has scope {}", l.id, l.scope));
                }
            }
            "interface" => {
                if !edges.contains_key(&l.scope) {
                    v.push(format!(
                        "K9 interface law {} has scope {} which is not an edge",
                        l.id, l.scope
                    ));
                }
            }
            "local" => {
                if !nodes.contains_key(l.scope.as_str()) {
                    v.push(format!(
                        "K9 local law {} has unknown scope {}",
                        l.id, l.scope
                    ));
                }
            }
            o => v.push(format!("K9 law {} has level {o:?}", l.id)),
        }
    }
    for n in &spec.nodes {
        if !spec
            .laws
            .iter()
            .any(|l| l.level == "local" && l.scope == n.id)
            && !(n.id == spec.root && spec.laws.iter().any(|l| l.level == "global"))
        {
            v.push(format!("K3 node {} ({}) has no local law", n.id, n.name));
        }
    }
    // K4
    for e in &spec.edges {
        match (nodes.get(e.from.as_str()), nodes.get(e.to.as_str())) {
            (Some(a), Some(b)) => {
                if a.parent != b.parent {
                    v.push(format!("K4 edge {} joins non-siblings", edge_key(e)));
                }
            }
            _ => v.push(format!("K4 edge {} has a missing endpoint", edge_key(e))),
        }
        if e.laws.is_empty() {
            v.push(format!("K4 edge {} has no interface law", edge_key(e)));
        }
        for id in &e.laws {
            match laws.get(id.as_str()) {
                Some(l) if l.level == "interface" => {}
                Some(_) => v.push(format!(
                    "K9 edge {} lists {id}, which is not an interface law",
                    edge_key(e)
                )),
                None => v.push(format!("K9 edge {} lists unknown law {id}", edge_key(e))),
            }
        }
    }
    // K5
    for l in &spec.laws {
        if l.level == "global" && l.witness.is_empty() {
            v.push(format!("K5 global law {} has no compose witness", l.id));
        }
        for w in &l.witness {
            if !laws.contains_key(w.as_str()) {
                v.push(format!("K5 law {} cites unknown witness {w}", l.id));
            }
        }
    }
    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    fn dfs<'a>(
        id: &'a str,
        laws: &BTreeMap<&'a str, &'a Law>,
        st: &mut BTreeMap<&'a str, u8>,
        v: &mut Vec<String>,
    ) {
        match st.get(id) {
            Some(1) => {
                v.push(format!("K5 witness cycle through {id}"));
                return;
            }
            Some(2) => return,
            _ => {}
        }
        st.insert(id, 1);
        if let Some(l) = laws.get(id) {
            for w in &l.witness {
                if laws.contains_key(w.as_str()) {
                    dfs(w.as_str(), laws, st, v);
                }
            }
        }
        st.insert(id, 2);
    }
    for l in &spec.laws {
        dfs(l.id.as_str(), &laws, &mut state, &mut v);
    }
    // K6 + K8
    let mut named = 0;
    for l in &spec.laws {
        let node_status = if l.level == "interface" {
            l.scope
                .split("->")
                .next()
                .and_then(|a| nodes.get(a))
                .map(|n| n.status.as_str())
        } else if l.scope == "root" {
            nodes.get(spec.root.as_str()).map(|n| n.status.as_str())
        } else {
            nodes.get(l.scope.as_str()).map(|n| n.status.as_str())
        };
        let executed_tier = ["R", "X", "S", "C", "P"].contains(&l.tier.as_str());
        match node_status {
            Some("executed") if !executed_tier => v.push(format!(
                "K8 law {} sits in an executed node but has tier {}",
                l.id, l.tier
            )),
            Some("target") if executed_tier && l.tier != "P" => v.push(format!(
                "K8 law {} sits in a target node but claims tier {}",
                l.id, l.tier
            )),
            _ => {}
        }
        if ["R", "X", "S"].contains(&l.tier.as_str()) {
            match &l.test {
                Some(t) if tests.contains(&format!("fn {t}(")) => named += 1,
                Some(t) => v.push(format!(
                    "K6 law {} names test {t}, which does not exist",
                    l.id
                )),
                None => v.push(format!(
                    "K6 law {} has tier {} but names no test",
                    l.id, l.tier
                )),
            }
        }
        if l.tier == "C" {
            match &l.test {
                Some(t) if core_tests.contains(&format!("fn {t}(")) => {}
                t => v.push(format!(
                    "K6 law {} cites core test {:?}, not found in sheaf-core",
                    l.id, t
                )),
            }
        }
    }
    // K7
    let mut p1 = 0;
    for line in ledger.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(r) = serde_json::from_str::<Value>(line) else {
            v.push("K7 ledger line is not JSON".into());
            continue;
        };
        if r["severity"] != "P1" {
            continue;
        }
        p1 += 1;
        let id = r["id"].as_str().unwrap_or("?");
        match spec.addresses.get(id) {
            Some(xs) if !xs.is_empty() => {
                for x in xs {
                    if !laws.contains_key(x.as_str()) && !hole_ids.contains(x) {
                        v.push(format!("K7 ledger {id} is addressed by unknown {x}"));
                    }
                }
            }
            _ => v.push(format!("K7 P1 ledger row {id} is not addressed")),
        }
    }
    Report {
        violations: v,
        nodes: spec.nodes.len(),
        laws: spec.laws.len(),
        holes: spec.holes.len(),
        tests_named: named,
        p1_rows: p1,
    }
}
