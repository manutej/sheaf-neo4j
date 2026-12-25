//! Spec laws of 1.6 recall, 1.7 provenance and the root (global) laws (neo4j/v2/spec.json).
mod common;
use common::*;
use rayon::prelude::*;
use serde_json::{json, Value};
use sheaf_chrono::audit::audit;
use sheaf_chrono::engine::Cache;
use sheaf_chrono::fact::{self, Fact, Log, Op, Stamp, FOREVER};
use sheaf_chrono::gate::{commit, gate, Verdict};
use sheaf_chrono::recall::{recall, Recall, Trust};
use sheaf_chrono::view::{as_of, Claim, View};
use sheaf_graph::schema::Schema;
use std::collections::BTreeSet;

fn rc(l: &Log, s: &Schema, st: &str, k: (&str, &str), v: i64, t: Option<&Stamp>) -> Recall {
    recall(l, s, st, k.0, k.1, v, t, &Trust::new(), &Cache::new()).unwrap()
}
fn attributed(c: &Claim) -> bool {
    !c.fact.is_empty() && !c.agent.is_empty() && !c.source.is_empty() && c.tx.wall != i64::MIN
}
/// every (subject, attr) key of a log that is not structural
fn keys(l: &Log) -> BTreeSet<(String, String)> {
    l.facts()
        .iter()
        .filter(|f| !f.attr.starts_with('@'))
        .map(|f| (f.subject.clone(), f.attr.clone()))
        .collect()
}
/// the loan fixture with all five outcomes present: a contest, a held claim and the shipped conflicts
fn five() -> (Log, Schema, String) {
    let (mut l, s, st) = loan();
    l.append(
        vec![fact::assert(
            "org-4",
            "annual_revenue",
            json!(400000),
            0,
            FOREVER,
            "crm",
            "crm-sync",
        )],
        500,
        false,
    )
    .unwrap();
    let held = vec![
        fact::assert(
            "org-2",
            "annual_revenue",
            json!(1900000),
            0,
            FOREVER,
            "scraper",
            "web",
        ),
        fact::assert(
            "org-2",
            "employees",
            json!(12),
            0,
            FOREVER,
            "scraper",
            "web",
        ),
    ];
    let c = gate(&l, &held, &s, &st, &Cache::new(), 600).unwrap();
    assert_eq!(c.verdict, Verdict::Quarantine);
    commit(&mut l, held, &c, 600).unwrap();
    (l, s, st)
}

#[test]
fn law_rc_tag_five_outcomes_on_the_fixture() {
    let (l, s, st) = five();
    let clean = rc(&l, &s, &st, ("org-1", "annual_revenue"), 0, None);
    assert_eq!((clean.tag, clean.value.clone()), ("clean", json!(480000)));
    assert!(clean.checked);
    let fl = rc(&l, &s, &st, ("mem-5", "annual_revenue"), 0, None);
    assert_eq!(fl.tag, "flagged");
    assert_eq!(fl.value, json!(1200000));
    assert!(
        fl.reason.contains("witness pair") && fl.witness.is_some(),
        "{}",
        fl.reason
    );
    let ct = rc(&l, &s, &st, ("org-4", "annual_revenue"), 0, None);
    assert_eq!(ct.tag, "contested");
    assert_eq!(ct.value, Value::Null);
    assert_eq!(ct.claims.len(), 2);
    assert!(
        ct.recommendation.is_some(),
        "the structure's recommendation when grounded"
    );
    let fr = rc(&l, &s, &st, ("org-6", "employees"), 0, None);
    assert_eq!(fr.tag, "unknown");
    assert!(!fr.checked);
    let dec = rc(&l, &s, &st, ("org-2", "annual_revenue"), 0, None);
    assert_eq!(
        dec.tag, "flagged",
        "one claim, quarantined, in a block in conflict in the Claims view"
    );
    let held = rc(&l, &s, &st, ("org-2", "employees"), 0, None);
    assert_eq!(held.tag, "flagged");
    assert!(held.reason.starts_with("held"), "{}", held.reason);
    assert!(!held.checked);
    // filled-recommendation: org-2's revenue before the scraper wrote it
    let t = l
        .facts()
        .iter()
        .rev()
        .find(|f| f.agent != "scraper")
        .unwrap()
        .stamp()
        .clone();
    let fill = rc(&l, &s, &st, ("org-2", "annual_revenue"), 0, Some(&t));
    assert_eq!(fill.tag, "filled-recommendation");
    assert_eq!(fill.value, Value::Null);
    assert_eq!(fill.recommendation.and_then(|v| v.as_f64()), Some(620000.0));
}
#[test]
fn law_rc2_filled_is_never_served_as_recorded() {
    let (l, s, st) = five();
    let mut n = 0;
    for k in keys(&l)
        .iter()
        .chain([("org-2".to_string(), "annual_revenue".to_string())].iter())
    {
        for t in [None, l.facts()[60].tx.clone()] {
            let r = rc(&l, &s, &st, (&k.0, &k.1), 0, t.as_ref());
            if ["clean", "flagged"].contains(&r.tag) {
                assert!(
                    r.claims.iter().any(|c| c.value == r.value),
                    "{k:?}: verbatim value of a returned claim"
                );
            } else {
                assert_eq!(r.value, Value::Null, "{k:?} {}", r.tag);
            }
            if r.tag != "filled-recommendation" && r.tag != "contested" {
                assert!(r.recommendation.is_none());
            }
            n += 1;
        }
    }
    assert!(n > 60);
}
#[test]
fn law_rc1_recall_respects_valid_and_tx_time() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let logs: Vec<Vec<Spec>> = d_log().into_iter().filter(|l| l.len() <= 2).collect();
    assert_eq!(logs.len(), 1 + 16 + 16 * 34);
    let n: usize = logs
        .par_iter()
        .map(|specs| {
            let (l, _) = build(specs, true);
            let mut k = 0;
            for t in probe_ts(&l) {
                for &v in &PROBES_V {
                    let r = recall(
                        &l,
                        &s,
                        &st,
                        "n1",
                        "x",
                        v,
                        t.as_ref(),
                        &Trust::new(),
                        &Cache::new(),
                    )
                    .unwrap();
                    let snap = as_of(&l, v, t.as_ref(), View::Claims);
                    let live: BTreeSet<String> = snap
                        .provenance
                        .get(&("n1".to_string(), "x".to_string()))
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .chain(
                            snap.contested
                                .iter()
                                .flat_map(|c| c.claims.iter().map(|k| k.fact.clone())),
                        )
                        .collect();
                    for c in &r.claims {
                        let f = l.get(&c.fact).unwrap();
                        assert!(t.as_ref().is_none_or(|t| f.stamp() <= t), "visible at T");
                        assert!(f.valid_at(v), "valid at V");
                        assert!(live.contains(&c.fact), "survives supersession");
                        assert!(
                            !l.facts().iter().any(|g| g.op == Op::Retract
                                && g.agent == f.agent
                                && g.target.as_deref() == Some(f.id.as_str())
                                && t.as_ref().is_none_or(|t| g.stamp() <= t)),
                            "not retracted"
                        );
                    }
                    k += 1;
                }
            }
            k
        })
        .sum();
    eprintln!("RC1: {n} recalls");
}
#[test]
fn law_pr1_every_claim_is_attributed() {
    let (l, s, st) = five();
    assert!(l
        .facts()
        .iter()
        .all(|f| !f.agent.is_empty() && !f.source.is_empty()));
    let mut seen = 0;
    for view in [View::Accepted, View::Claims] {
        let snap = as_of(&l, 0, None, view);
        let a = audit(&snap, &s, &st, &Cache::new()).unwrap();
        for c in snap.contested.iter().flat_map(|c| &c.claims) {
            assert!(attributed(c));
            seen += 1;
        }
        for ids in snap.provenance.values() {
            for id in ids {
                assert!(l.get(id).is_some(), "provenance names facts of the log");
            }
        }
        for c in a.conflicts.iter() {
            assert!(!c.claims.is_empty(), "which memories disagree");
            for k in &c.claims {
                assert!(attributed(k));
                seen += 1;
            }
        }
        for r in &a.recommendations {
            for k in r.claims.iter().chain(r.nearest_claim.iter()) {
                assert!(attributed(k));
                seen += 1;
            }
        }
    }
    for k in keys(&l) {
        let r = rc(&l, &s, &st, (&k.0, &k.1), 0, None);
        for c in r.claims.iter().chain(&r.provenance) {
            assert!(attributed(c));
            assert_eq!(l.get(&c.fact).unwrap().agent, c.agent);
            seen += 1;
        }
    }
    let c = gate(
        &l,
        &[fact::assert(
            "org-1",
            "annual_revenue",
            json!(1),
            0,
            FOREVER,
            "zz",
            "zz-src",
        )],
        &s,
        &st,
        &Cache::new(),
        1,
    )
    .unwrap();
    assert!(c
        .reasons
        .iter()
        .any(|r| r.contains("zz (fact ") && r.contains("zz-src") && r.contains("system (fact ")));
    assert!(seen > 50);
}
#[test]
fn law_if_audit_recall_tag_is_a_projection_of_the_audit() {
    let (l, s, st) = five();
    let tau = s.policy.tau;
    let mut n = 0;
    let ts: Vec<Option<Stamp>> = vec![
        None,
        l.facts()[40].tx.clone(),
        l.facts()[l.facts().len() - 3].tx.clone(),
    ];
    for k in keys(&l) {
        for t in &ts {
            for v in [0, 5] {
                let r = rc(&l, &s, &st, (&k.0, &k.1), v, t.as_ref());
                let (cl, ac) = (
                    as_of(&l, v, t.as_ref(), View::Claims),
                    as_of(&l, v, t.as_ref(), View::Accepted),
                );
                let (ca, aa) = (
                    audit(&cl, &s, &st, &Cache::new()).unwrap(),
                    audit(&ac, &s, &st, &Cache::new()).unwrap(),
                );
                let contested = cl
                    .contested
                    .iter()
                    .any(|c| c.subject == k.0 && c.attr == k.1);
                let held = cl.provenance.get(&k).cloned().unwrap_or_default();
                let lab = cl
                    .graph
                    .node(&k.0)
                    .map(|nn| nn.labels.clone())
                    .unwrap_or_default();
                let blk = sheaf_graph::compile::stalk(&s, &lab)
                    .ok()
                    .and_then(|stk| {
                        stk.iter()
                            .find(|(_, c2)| c2.prop == k.1)
                            .map(|(ck, _)| format!("{}.{ck}", k.0))
                    })
                    .and_then(|cid| ca.coord_block.get(&cid).map(|(b, _)| b.clone()));
                let in_conflict = ca.conflicts.iter().find(|c| Some(&c.block) == blk.as_ref());
                let expect = if contested {
                    "contested"
                } else if !held.is_empty() {
                    if in_conflict.is_some()
                        || ca.illtyped.iter().any(|x| x.node == k.0 && x.prop == k.1)
                        || held.iter().all(|id| l.get(id).unwrap().quarantined)
                    {
                        "flagged"
                    } else {
                        "clean"
                    }
                } else if aa.fills.iter().any(|f| {
                    f.node == k.0
                        && f.prop == k.1
                        && f.grounded
                        && aa.blocks[&f.block].0.powi(2) <= tau
                        && aa.blocks[&f.block].2 == "ok"
                }) {
                    "filled-recommendation"
                } else {
                    "unknown"
                };
                assert_eq!(r.tag, expect, "{k:?} v={v} t={t:?}");
                if expect == "flagged" {
                    if let Some(c) = in_conflict {
                        assert_eq!(r.witness, c.witness);
                    }
                }
                if expect == "filled-recommendation" {
                    let f = aa
                        .fills
                        .iter()
                        .find(|f| f.node == k.0 && f.prop == k.1)
                        .unwrap();
                    assert_eq!(r.recommendation, Some(f.decoded.clone()));
                }
                n += 1;
            }
        }
    }
    eprintln!("IF-AUDIT: {n} projections");
    assert_eq!(n, 426);
}
#[test]
fn law_g_nofww_reading_is_symmetric_in_arrival() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let base = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s")]);
    let run = |d1: Vec<Fact>, d2: Vec<Fact>| {
        let mut l = base.clone();
        for (i, d) in [d1, d2].into_iter().enumerate() {
            let c = gate(&l, &d, &s, &st, &Cache::new(), 10 + i as i64).unwrap();
            commit(&mut l, d, &c, 10 + i as i64).unwrap();
        }
        l
    };
    let view = |l: &Log, k: &str| {
        let r = rc(l, &s, &st, (k, "x"), 0, None);
        (
            r.tag,
            erase(&serde_json::to_value(&r.claims).unwrap()),
            r.witness,
            r.value,
        )
    };
    let (l1, l2) = (
        run(
            vec![x("a", 0.0, 0, FOREVER, "p")],
            vec![x("a", 1.0, 0, FOREVER, "q")],
        ),
        run(
            vec![x("a", 1.0, 0, FOREVER, "q")],
            vec![x("a", 0.0, 0, FOREVER, "p")],
        ),
    );
    let acc = |l: &Log| {
        as_of(l, 0, None, View::Accepted)
            .graph
            .node("a")
            .unwrap()
            .props
            .get("x")
            .cloned()
    };
    assert_eq!(
        (acc(&l1), acc(&l2)),
        (Some(json!(0.0)), Some(json!(1.0))),
        "the Accepted view does depend on arrival"
    );
    for (p, q) in [
        (
            vec![x("a", 0.0, 0, FOREVER, "p")],
            vec![x("a", 1.0, 0, FOREVER, "q")],
        ),
        (
            vec![x("a", 0.0, 0, FOREVER, "p")],
            vec![x("b", 1.0, 0, FOREVER, "q")],
        ),
    ] {
        let (l1, l2) = (run(p.clone(), q.clone()), run(q, p));
        for k in ["a", "b"] {
            let (v1, v2) = (view(&l1, k), view(&l2, k));
            assert_eq!(v1, v2, "{k}");
            assert_ne!(v1.0, "clean", "neither value is served as clean");
        }
    }
}
#[test]
fn law_g_nofab_no_unasserted_value_is_served() {
    let (mut l, s, st) = loan_coherent();
    l.append(
        vec![
            fact::node("mem-9", &["Memory"], 0, "a1"),
            fact::rel("r-90", "ABOUT", "mem-9", "org-1", 0, "a1"),
        ],
        500,
        false,
    )
    .unwrap();
    for (ag, v) in [("a1", 200000), ("a2", 400000), ("a3", 900000)] {
        l.append(
            vec![fact::assert(
                "mem-9",
                "annual_revenue",
                json!(v),
                0,
                FOREVER,
                ag,
                "notes",
            )],
            600,
            false,
        )
        .unwrap();
    }
    let r = rc(&l, &s, &st, ("mem-9", "annual_revenue"), 0, None);
    assert_eq!(r.tag, "contested");
    assert_eq!(r.value, Value::Null);
    assert_eq!(
        r.recommendation,
        Some(json!(400000)),
        "the nearest of the three claims to the structure (480000)"
    );
    for view in [View::Accepted, View::Claims] {
        let body = audit(&as_of(&l, 0, None, view), &s, &st, &Cache::new())
            .unwrap()
            .body();
        assert!(!body.contains("500000"));
    }
    assert!(!serde_json::to_string(&r).unwrap().contains("500000"));
    // in general: a served value is verbatim a visible claim's; a fill only as a recommendation within its block's band
    let (l5, s5, st5) = five();
    for k in keys(&l5) {
        let r = rc(&l5, &s5, &st5, (&k.0, &k.1), 0, None);
        if r.value != Value::Null {
            assert!(as_of(&l5, 0, None, View::Claims).provenance[&k]
                .iter()
                .any(|id| l5.get(id).unwrap().value == r.value));
        }
    }
}
#[test]
fn law_g_trust_never_mutes_a_disagreement() {
    let (l, s, st) = five();
    let d = vec![fact::assert(
        "org-3",
        "annual_revenue",
        json!(1),
        0,
        FOREVER,
        "crm",
        "x",
    )];
    let maps: Vec<Trust> = vec![
        Trust::new(),
        [("crm".to_string(), 0)].into(),
        [("crm".to_string(), 1_000), ("system".to_string(), -5)].into(),
        [("scraper".to_string(), 99)].into(),
    ];
    let c0 = gate(&l, &d, &s, &st, &Cache::new(), 1).unwrap().body();
    let a0 = audit(&as_of(&l, 0, None, View::Claims), &s, &st, &Cache::new())
        .unwrap()
        .body();
    for tm in &maps {
        assert_eq!(gate(&l, &d, &s, &st, &Cache::new(), 1).unwrap().body(), c0);
        assert_eq!(
            audit(&as_of(&l, 0, None, View::Claims), &s, &st, &Cache::new())
                .unwrap()
                .body(),
            a0
        );
        for k in keys(&l) {
            let (r0, r) = (
                rc(&l, &s, &st, (&k.0, &k.1), 0, None),
                recall(&l, &s, &st, &k.0, &k.1, 0, None, tm, &Cache::new()).unwrap(),
            );
            assert_eq!(
                (r.tag, &r.value, &r.witness, &r.reason),
                (r0.tag, &r0.value, &r0.witness, &r0.reason),
                "{k:?}"
            );
            let ids = |r: &Recall| {
                r.claims
                    .iter()
                    .map(|c| c.fact.clone())
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(ids(&r), ids(&r0), "same claims, perhaps reordered");
            if r0.recommendation.is_some() {
                assert_eq!(
                    r.recommendation, r0.recommendation,
                    "the structure's recommendation does not move"
                );
            }
        }
    }
    // ranked highest, the crm claim is listed first, and still contested
    let top = recall(
        &l,
        &s,
        &st,
        "org-4",
        "annual_revenue",
        0,
        None,
        &maps[2],
        &Cache::new(),
    )
    .unwrap();
    assert_eq!(top.claims[0].agent, "crm");
    assert_eq!(top.tag, "contested");
}
#[test]
fn law_g_noerase_no_agent_erases_anothers_evidence() {
    let (l, s, st) = loan();
    let before = l.facts().to_vec();
    // (b) a cross-agent retract or supersede: inert and quarantined
    let t = l
        .facts()
        .iter()
        .find(|f| f.subject == "org-1" && f.attr == "annual_revenue")
        .unwrap()
        .clone();
    for d in [
        vec![fact::retract(&t, "intruder", "x")],
        vec![fact::supersede(&t, json!(1), 0, FOREVER, "intruder", "x")],
    ] {
        let c = gate(&l, &d, &s, &st, &Cache::new(), 1).unwrap();
        assert_eq!(c.verdict, Verdict::Quarantine);
        assert!(c.reasons.iter().any(|r| r.starts_with("Q4")));
        let mut m = l.clone();
        commit(&mut m, d, &c, 1).unwrap();
        assert_eq!(
            as_of(&m, 0, None, View::Accepted)
                .graph
                .node("org-1")
                .unwrap()
                .props
                .get("annual_revenue"),
            Some(&json!(480000))
        );
        let cl = as_of(&m, 0, None, View::Claims);
        let kept = cl.graph.node("org-1").unwrap().props.get("annual_revenue")
            == Some(&json!(480000))
            || cl
                .contested
                .iter()
                .any(|k| k.subject == "org-1" && k.claims.iter().any(|c| c.fact == t.id));
        assert!(kept, "the system claim survives in the Claims view");
        assert_eq!(
            &m.facts()[..before.len()],
            &before[..],
            "(a) nothing removed or edited"
        );
    }
    // (c) the v1 probes
    let rows = |l: &Log| {
        sheaf_graph::compile::compile(&as_of(l, 0, None, View::Accepted).graph, &s)
            .unwrap()
            .rows
            .len()
    };
    let mut probe = sheaf_graph::graph::parse_lines(&fixture("delta-bad.jsonl")).unwrap();
    let mut g2 = probe.clone();
    probe.nodes.push(sheaf_graph::graph::Node {
        id: "pol-1".into(),
        labels: vec![],
        props: Default::default(),
    });
    let d = sheaf_chrono::facts_from_graph(&probe, "agent-x", "cdc", 0);
    let c = gate(&l, &d, &s, &st, &Cache::new(), 1).unwrap();
    assert_eq!(c.verdict, Verdict::Quarantine);
    let mut m = l.clone();
    commit(&mut m, d, &c, 2).unwrap();
    assert_eq!(
        as_of(&m, 0, None, View::Accepted)
            .graph
            .node("pol-1")
            .unwrap()
            .labels,
        vec!["Policy".to_string()]
    );
    assert_eq!(rows(&m), rows(&l));
    g2.nodes.clear();
    g2.rels.clear();
    for line in fixture("graph.jsonl")
        .lines()
        .filter(|x| x.contains("\"org-5\"") || x.contains("\"app-5\""))
        .filter(|x| x.contains("\"node\""))
    {
        let mut v: Value = serde_json::from_str(line).unwrap();
        v["properties"]
            .as_object_mut()
            .unwrap()
            .retain(|k, _| !k.contains("revenue"));
        g2 = {
            let mut gg = sheaf_graph::graph::parse_lines(&v.to_string()).unwrap();
            gg.nodes.extend(g2.nodes);
            gg
        };
    }
    let d = sheaf_chrono::facts_from_graph(&g2, "agent-y", "cdc", 0);
    let c = gate(&l, &d, &s, &st, &Cache::new(), 1).unwrap();
    let mut m = l.clone();
    commit(&mut m, d, &c, 3).unwrap();
    for (sub, p) in [("org-5", "annual_revenue"), ("app-5", "stated_revenue")] {
        assert!(
            as_of(&m, 0, None, View::Accepted)
                .graph
                .node(sub)
                .unwrap()
                .props
                .contains_key(p),
            "silence is not a removal: {sub}"
        );
    }
    assert!(serde_json::from_str::<Fact>(r#"{"subject":"org-5","attr":"annual_revenue","value":null,"vf":0,"vt":1,"agent":"agent-y","source":"cdc","op":"d"}"#).is_err(), "an op 'd' line is refused");
    // (d) an agent's withdrawal of its own claim: ADMIT-SUPERSEDING with the displaced id, QUARANTINE when a conflict would vanish
    let own = l
        .facts()
        .iter()
        .find(|f| f.subject == "ra-1" && f.attr == "risk_score")
        .unwrap()
        .clone();
    let c = gate(
        &l,
        &[fact::retract(&own, &own.agent, "withdraw")],
        &s,
        &st,
        &Cache::new(),
        1,
    )
    .unwrap();
    assert_eq!(c.verdict, Verdict::AdmitSuperseding);
    assert!(c.displaced.contains(&own.id));
    let rel = l
        .facts()
        .iter()
        .find(|f| f.subject == "r-26" && f.attr == "@rel")
        .unwrap()
        .clone();
    let c = gate(
        &l,
        &[fact::retract(&rel, &rel.agent, "drop edge")],
        &s,
        &st,
        &Cache::new(),
        1,
    )
    .unwrap();
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(c.reasons.iter().any(|r| r.contains("Q6 ")));
}
#[test]
fn law_root_fence_no_network_and_core_is_oracle_only() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    let mut stack = vec![root.join("src"), root.join("tests"), root.join("examples")];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p)
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files.push(p)
                }
            }
        }
    }
    assert!(files.len() >= 10);
    let net = [
        "std::net",
        "tokio",
        "reqwest",
        "hyper",
        "ureq",
        "TcpStream",
        "UdpSocket",
    ];
    let me = file!().rsplit('/').next().unwrap();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        if f.ends_with(me) {
            continue;
        }
        for w in net {
            assert!(!text.contains(w), "{} names {w}", f.display());
        }
        if f.starts_with(root.join("src")) {
            assert!(
                !text.contains("sheaf_cli"),
                "{} calls the core",
                f.display()
            );
        }
    }
    let cargo = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let (deps, dev) = cargo.split_once("[dev-dependencies]").unwrap();
    assert!(
        !deps.contains("sheaf-cli") && dev.contains("sheaf-cli"),
        "the core is a dev-dependency (oracle) only"
    );
}
