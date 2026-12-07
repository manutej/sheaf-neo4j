//! as_of : Log × V × T × View → Snapshot (SPEC 1.2). The property graph is derived, never stored.
//! Per key (subject, attr), in order:
//!   1 visible    — facts of the view with stamp ≤ T (Accepted view: quarantined facts excluded)
//!   2 authority  — a retract or supersede acts on its target only if both are by the same agent; otherwise it is
//!                  inert on the target and listed in warnings (VIS-AUTH); a cross-agent supersede still speaks as its
//!                  own agent's claim
//!   3 withdrawn  — an effective retract removes its target at every V; an effective supersede g closes its target f
//!                  from g.vf on (f hidden at every V ≥ g.vf): supersession truncates (T5)
//!   4 per agent  — among the rest valid at V, the greatest (stamp, id) speaks for that agent (T2)
//!   5 across     — one value ⇒ the value; different values ⇒ CONTESTED: a property is omitted (so the fill can say what
//!                  the structure favours), structure keeps the incumbent (earliest stamp) so a contest never erases a
//!                  node, a label or a row (RES-CONTEST, MAT-STRUCT); claims listed by (agent, fact id) (RES-SYM)
//!   6 materialise — a canonical v1 Graph; whatever cannot be placed is listed in warnings (MAT-TOTAL)
use crate::fact::{Fact, Log, Op, Stamp};
use rayon::prelude::*;
use serde::Serialize;
use serde_json::Value;
use sheaf_graph::graph::{Graph, Node, Rel};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum View {
    Accepted,
    Claims,
}
/// v1 name kept for callers: the Claims view.

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Claim {
    pub fact: String,
    pub agent: String,
    pub source: String,
    pub value: Value,
    pub tx: Stamp,
    pub quarantined: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Contest {
    pub subject: String,
    pub attr: String,
    pub claims: Vec<Claim>,
    pub resolution: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub v: i64,
    pub t: Option<Stamp>,
    pub view: View,
    #[serde(skip)]
    pub graph: Graph,
    pub contested: Vec<Contest>,
    /// (subject, attr) → the supporting fact ids of the value in the graph (provenance; several agents may agree)
    pub provenance: BTreeMap<(String, String), Vec<String>>,
    /// (subject, attr) → the supporting claims (fact id, agent, source, stamp, quarantined) (PR1)
    pub supporting: BTreeMap<(String, String), Vec<Claim>>,
    /// quarantined claims valid at V on keys (Accepted view only): kept, reported, not applied
    pub challengers: BTreeMap<(String, String), Vec<Claim>>,
    pub warnings: Vec<String>,
}

pub fn claim(f: &Fact) -> Claim {
    Claim {
        fact: f.id.clone(),
        agent: f.agent.clone(),
        source: f.source.clone(),
        value: f.value.clone(),
        tx: f.stamp().clone(),
        quarantined: f.quarantined,
    }
}

/// Steps 2–4: per key, the surviving claim of each agent, sorted by (agent, id). Keys are independent: grouped by
/// key and resolved in parallel; the BTreeMap output does not depend on the schedule.
fn survivors<'a>(
    facts: &[&'a Fact],
    v: i64,
    warnings: &mut Vec<String>,
) -> Vec<((String, String), Vec<&'a Fact>)> {
    let by_id: HashMap<&str, &Fact> = facts.iter().map(|f| (f.id.as_str(), *f)).collect();
    let mut retracted: std::collections::HashSet<&str> = Default::default();
    let mut closed_from: HashMap<&str, i64> = HashMap::new();
    // a withdrawal is an action, not evidence: a quarantined retract or supersede withdraws nothing, in either view
    // (its supersede value still speaks as a claim in the Claims view)
    for f in facts.iter().filter(|f| !f.quarantined) {
        if let (Op::Retract | Op::Supersede, Some(t)) = (f.op, f.target.as_deref()) {
            match by_id.get(t) {
                Some(g) if g.agent == f.agent => {
                    if f.op == Op::Retract {
                        retracted.insert(t);
                    }
                }
                Some(g) => warnings.push(format!(
                    "fact {} by {} cannot {:?} fact {} of {} ({} {}): inert on its target",
                    f.id, f.agent, f.op, g.id, g.agent, g.subject, g.attr
                )),
                None => {}
            }
        }
    }
    // a supersede truncates its target only while the supersede itself stands (a retracted supersede undoes it)
    for f in facts.iter().filter(|f| !f.quarantined) {
        if let (Op::Supersede, Some(t)) = (f.op, f.target.as_deref()) {
            if by_id.get(t).is_some_and(|g| g.agent == f.agent)
                && !retracted.contains(f.id.as_str())
            {
                let e = closed_from.entry(t).or_insert(f.vf);
                *e = (*e).min(f.vf);
            }
        }
    }
    let mut live: Vec<&Fact> = facts
        .par_iter()
        .copied()
        .filter(|f| {
            f.op != Op::Retract
                && f.valid_at(v)
                && !retracted.contains(f.id.as_str())
                && !closed_from.get(f.id.as_str()).is_some_and(|&c| v >= c)
        })
        .collect();
    live.par_sort_unstable_by(|a, b| {
        (a.subject.as_str(), a.attr.as_str()).cmp(&(b.subject.as_str(), b.attr.as_str()))
    });
    let mut bounds = vec![0usize];
    for i in 1..live.len() {
        if (live[i].subject.as_str(), live[i].attr.as_str())
            != (live[i - 1].subject.as_str(), live[i - 1].attr.as_str())
        {
            bounds.push(i);
        }
    }
    if !live.is_empty() {
        bounds.push(live.len());
    }
    let groups: Vec<((String, String), Vec<&'a Fact>)> = bounds
        .par_windows(2)
        .map(|w| {
            let g = &live[w[0]..w[1]];
            let mut best: BTreeMap<&str, &Fact> = BTreeMap::new();
            for f in g {
                match best.get(f.agent.as_str()) {
                    Some(b) if (b.stamp(), &b.id) >= (f.stamp(), &f.id) => {}
                    _ => {
                        best.insert(f.agent.as_str(), f);
                    }
                }
            }
            let cs: Vec<&Fact> = best.into_values().collect(); // BTreeMap by agent ⇒ sorted by agent (one per agent)
            ((g[0].subject.clone(), g[0].attr.clone()), cs)
        })
        .collect();
    groups // sorted by (subject, attr): live was sorted by it
}
/// What one surviving key contributes to a snapshot (computed per key, in parallel)
/// Values agree when they are equal JSON, or equal numbers (480000 and 480000.0 are one value).
pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) if a.is_number() && b.is_number() => x == y,
        _ => a == b,
    }
}
struct KeyOut {
    key: (String, String),
    value: Option<Value>,
    provenance: Option<Vec<String>>,
    supporting: Option<Vec<Claim>>,
    contest: Option<Contest>,
}

pub fn as_of(log: &Log, v: i64, t: Option<&Stamp>, view: View) -> Snapshot {
    as_of_facts(log.facts(), &[], v, t, view)
}

/// as_of over committed facts plus staged ones (the gate's "after" view, with no copy of the log).
pub fn as_of_facts(
    base: &[Fact],
    staged: &[Fact],
    v: i64,
    t: Option<&Stamp>,
    view: View,
) -> Snapshot {
    let all = || base.iter().chain(staged.iter());
    let visible: Vec<&Fact> = all()
        .filter(|f| t.is_none_or(|t| f.stamp() <= t))
        .filter(|f| view == View::Claims || !f.quarantined)
        .collect();
    let mut warnings = vec![];
    let surv = survivors(&visible, v, &mut warnings);
    // a subject is a node or a relationship, never both: when @labels and @rel claims meet on one subject, the kind
    // claimed first stays (as for any structural contest) and the other is a contest on "@kind" (MAT-STRUCT, G-NOERASE c)
    let mut kinds: HashMap<&str, [Option<(&Stamp, &str)>; 2]> = HashMap::new();
    for ((s0, a0), cs) in &surv {
        let k = match a0.as_str() {
            "@labels" => 0,
            "@rel" => 1,
            _ => continue,
        };
        let first = cs.iter().map(|f| (f.stamp(), f.id.as_str())).min().unwrap();
        kinds.entry(s0.as_str()).or_default()[k] = Some(first);
    }
    let mut losers: HashMap<(String, String), Vec<Claim>> = HashMap::new();
    for ((s0, a0), cs) in &surv {
        if let Some([Some(l), Some(r)]) = kinds.get(s0.as_str()) {
            let lose = if l < r { "@rel" } else { "@labels" };
            if a0 == lose {
                losers.insert(
                    (s0.clone(), a0.clone()),
                    cs.iter().map(|f| claim(f)).collect(),
                );
            }
        }
    }
    let mut kind_claims: HashMap<String, Vec<Claim>> = HashMap::new();
    for ((s0, a0), cs) in &surv {
        if a0.starts_with('@')
            && kinds
                .get(s0.as_str())
                .is_some_and(|k| k[0].is_some() && k[1].is_some())
        {
            kind_claims
                .entry(s0.clone())
                .or_default()
                .extend(cs.iter().map(|f| claim(f)));
        }
    }
    let outs: Vec<KeyOut> = surv
        .into_par_iter()
        .map(|((s, a), cs)| {
            if losers.contains_key(&(s.clone(), a.clone())) {
                let mut claims = kind_claims[&s].clone();
                claims.sort_by(|x, y| (&x.agent, &x.fact).cmp(&(&y.agent, &y.fact)));
                return KeyOut {
                    contest: Some(Contest {
                        subject: s.clone(),
                        attr: "@kind".into(),
                        claims,
                        resolution:
                            "a subject is a node or a relationship: the kind claimed first is kept",
                    }),
                    key: (s, a),
                    value: None,
                    provenance: None,
                    supporting: None,
                };
            }
            let first = cs[0];
            if cs.iter().all(|c| same_value(&c.value, &first.value)) {
                return KeyOut {
                    value: Some(first.value.clone()),
                    provenance: Some(cs.iter().map(|c| c.id.clone()).collect()),
                    supporting: Some(cs.iter().map(|c| claim(c)).collect()),
                    contest: None,
                    key: (s, a),
                };
            }
            let structural = a.starts_with('@');
            let (value, provenance) = if structural {
                let inc = cs
                    .iter()
                    .min_by(|x, y| (x.stamp(), &x.id).cmp(&(y.stamp(), &y.id)))
                    .unwrap();
                (Some(inc.value.clone()), Some(vec![inc.id.clone()]))
            } else {
                (None, None)
            };
            let contest = Contest {
                subject: s.clone(),
                attr: a.clone(),
                claims: cs.iter().map(|f| claim(f)).collect(),
                resolution: if structural {
                    "incumbent kept (structure is never erased by a contest)"
                } else {
                    "omitted; the fill reports which claim the structure favours"
                },
            };
            KeyOut {
                key: (s, a),
                value,
                provenance,
                supporting: None,
                contest: Some(contest),
            }
        })
        .collect();
    let mut contested = vec![];
    let mut provenance = BTreeMap::new();
    let mut values: BTreeMap<(String, String), Value> = BTreeMap::new();
    let mut supporting: BTreeMap<(String, String), Vec<Claim>> = BTreeMap::new();
    for o in outs {
        // keys arrive sorted: BTreeMap inserts at the end
        if let Some(v) = o.value {
            values.insert(o.key.clone(), v);
        }
        if let Some(p) = o.provenance {
            provenance.insert(o.key.clone(), p);
        }
        if let Some(c) = o.contest {
            contested.push(c);
        }
        if let Some(sp) = o.supporting {
            supporting.insert(o.key, sp);
        }
    }
    let mut challengers: BTreeMap<(String, String), Vec<Claim>> = BTreeMap::new();
    if view == View::Accepted && all().any(|f| f.quarantined) {
        let everything: Vec<&Fact> = all().filter(|f| t.is_none_or(|t| f.stamp() <= t)).collect();
        let mut ignore = vec![];
        for (k, cs) in survivors(&everything, v, &mut ignore) {
            let q: Vec<Claim> = cs
                .iter()
                .filter(|f| f.quarantined)
                .map(|f| claim(f))
                .collect();
            if !q.is_empty() {
                challengers.insert(k, q);
            }
        }
    }
    let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
    for ((s, a), val) in &values {
        if a == "@labels" {
            let mut labels: Vec<String> = val
                .as_array()
                .map(|l| {
                    l.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            labels.sort();
            labels.dedup();
            nodes.insert(
                s.clone(),
                Node {
                    id: s.clone(),
                    labels,
                    props: BTreeMap::new(),
                },
            );
        }
    }
    let mut rels: BTreeMap<String, Rel> = BTreeMap::new();
    for ((s, a), val) in &values {
        if a == "@rel" {
            let g = |k: &str| {
                val.get(k)
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string()
            };
            let (ty, st, en) = (g("type"), g("start"), g("end"));
            if nodes.contains_key(&st) && nodes.contains_key(&en) && !nodes.contains_key(s) {
                rels.insert(
                    s.clone(),
                    Rel {
                        id: s.clone(),
                        ty,
                        start: st,
                        end: en,
                        props: BTreeMap::new(),
                    },
                );
            } else {
                warnings.push(format!("relationship {s} ({st} -> {en}) is not placed: an endpoint is not a node at this point, or the id is also a node"));
            }
        }
    }
    for ((s, a), val) in values {
        if a.starts_with('@') {
            continue;
        }
        if let Some(n) = nodes.get_mut(&s) {
            n.props.insert(a, val);
        } else if let Some(r) = rels.get_mut(&s) {
            r.props.insert(a, val);
        } else {
            warnings.push(format!("property {a} of {s} is not placed: {s} has no visible @labels or @rel at this point"));
        }
    }
    Snapshot {
        v,
        t: t.cloned(),
        view,
        graph: Graph {
            nodes: nodes.into_values().collect(),
            rels: rels.into_values().collect(),
        },
        contested,
        provenance,
        supporting,
        challengers,
        warnings,
    }
}

/// The connected region (over every @rel claim, of any validity) of `seeds`: covers the region at every valid instant.
/// The subjects reachable from `seeds` through @rel claims of any validity whose type `follow` accepts (the types that
/// carry agree rows): every block holding a seed lies inside it. Relationships of rule-less types join no block and are
/// not followed (a hub reached only through them does not pull its whole neighbourhood in).
pub fn region(
    base: &[Fact],
    staged: &[Fact],
    seeds: &BTreeSet<String>,
    follow: &dyn Fn(&str) -> bool,
) -> BTreeSet<String> {
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for f in base.iter().chain(staged.iter()).filter(|f| {
        f.attr == "@rel"
            && f.op != Op::Retract
            && f.value
                .get("type")
                .and_then(|t| t.as_str())
                .is_some_and(follow)
    }) {
        if let (Some(a), Some(b)) = (
            f.value.get("start").and_then(|x| x.as_str()),
            f.value.get("end").and_then(|x| x.as_str()),
        ) {
            for (p, q) in [
                (f.subject.as_str(), a),
                (a, f.subject.as_str()),
                (f.subject.as_str(), b),
                (b, f.subject.as_str()),
            ] {
                adj.entry(p).or_default().push(q);
            }
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<&str> = seeds.iter().map(|s| s.as_str()).collect();
    while let Some(x) = stack.pop() {
        if !seen.insert(x.to_string()) {
            continue;
        }
        if let Some(ns) = adj.get(x) {
            for &y in ns {
                if !seen.contains(y) {
                    stack.push(y);
                }
            }
        }
    }
    seen
}
/// as_of restricted to a region: equal to restricting the full snapshot to it (LOC for views).
pub fn as_of_region(
    base: &[Fact],
    staged: &[Fact],
    v: i64,
    t: Option<&Stamp>,
    view: View,
    region: &BTreeSet<String>,
) -> Snapshot {
    let pick = |fs: &[Fact]| -> Vec<Fact> {
        fs.iter()
            .filter(|f| region.contains(&f.subject))
            .cloned()
            .collect()
    };
    as_of_facts(&pick(base), &pick(staged), v, t, view)
}

/// The valid-time breakpoints (every vf and finite vt) of the given facts, sorted.
pub fn breakpoints<'a>(facts: impl Iterator<Item = &'a Fact>) -> Vec<i64> {
    let mut b: BTreeSet<i64> = BTreeSet::new();
    for f in facts {
        b.insert(f.vf);
        if f.vt != crate::fact::FOREVER {
            b.insert(f.vt);
        }
    }
    b.into_iter().collect()
}
