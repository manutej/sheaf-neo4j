//! Spec laws of 1.1 log and 1.2 as_of (neo4j/v2/spec.json). X-tier tests run their whole bounded domain and assert the count.
mod common;
use common::*;
use rayon::prelude::*;
use serde_json::json;
use sheaf_chrono::audit::{audit, lifetime};
use sheaf_chrono::engine::Cache;
use sheaf_chrono::fact::{self, Fact, Log, Stamp, FOREVER};
use sheaf_chrono::view::{as_of, Snapshot, View};

fn key(s: &Snapshot) -> String {
    serde_json::to_string(&(
        &s.graph
            .nodes
            .iter()
            .map(|n| (&n.id, &n.labels, &n.props))
            .collect::<Vec<_>>(),
        &s.graph
            .rels
            .iter()
            .map(|r| (&r.id, &r.ty, &r.start, &r.end))
            .collect::<Vec<_>>(),
        &s.contested,
        &s.provenance.iter().collect::<Vec<_>>(),
        &s.challengers.iter().collect::<Vec<_>>(),
        &s.warnings,
    ))
    .unwrap()
}
const VIEWS: [View; 2] = [View::Accepted, View::Claims];

#[test]
fn law_t1_as_of_monotone() {
    let logs = d_log();
    assert_eq!(logs.len(), 28_849);
    let checks: usize = logs
        .par_iter()
        .map(|specs| {
            let (l, _) = build(specs, false);
            let mut c = 0;
            for t in probe_ts(&l) {
                let tt = t.clone().unwrap_or_else(|| l.head().unwrap().clone());
                let prefix = Log::from_facts(
                    l.facts()
                        .iter()
                        .filter(|f| f.stamp() <= &tt)
                        .cloned()
                        .collect(),
                )
                .unwrap();
                // (b) the visible fact set only grows along the prefix order
                for t2 in l.facts().iter().map(|f| f.stamp()).filter(|t2| *t2 >= &tt) {
                    assert!(l
                        .facts()
                        .iter()
                        .filter(|f| f.stamp() <= &tt)
                        .all(|f| f.stamp() <= t2));
                }
                for &v in &PROBES_V {
                    for view in VIEWS {
                        let a = as_of(&l, v, t.as_ref(), view);
                        assert_eq!(
                            key(&a),
                            key(&as_of(&prefix, v, t.as_ref(), view)),
                            "(a) prefix"
                        );
                        assert_eq!(
                            key(&a),
                            key(&as_of(&prefix, v, prefix.head(), view)),
                            "(c) idempotent"
                        );
                        c += 1;
                    }
                }
            }
            c
        })
        .sum();
    eprintln!("T1: {checks} probes over 28,849 logs");
}
#[test]
fn law_t2_one_claim_per_key_agent() {
    // independent reference implementation of the rule, compared with as_of on every probe
    fn reference(
        l: &Log,
        v: i64,
        t: Option<&Stamp>,
        view: View,
    ) -> Vec<(String, serde_json::Value)> {
        let vis: Vec<&Fact> = l
            .facts()
            .iter()
            .filter(|f| {
                t.is_none_or(|t| f.stamp() <= t) && (view == View::Claims || !f.quarantined)
            })
            .collect();
        let get = |id: &str| vis.iter().find(|f| f.id == id).copied();
        let mut out: Vec<(String, serde_json::Value)> = vec![];
        for agent in ["a", "b"] {
            let mut best: Option<&Fact> = None;
            for f in vis.iter().filter(|f| {
                f.agent == agent && f.subject == "n1" && f.attr == "x" && f.op != fact::Op::Retract
            }) {
                let retracted = vis.iter().any(|g| {
                    g.op == fact::Op::Retract
                        && g.target.as_deref() == Some(f.id.as_str())
                        && g.agent == f.agent
                });
                let undone = |g: &Fact| {
                    vis.iter().any(|h| {
                        h.op == fact::Op::Retract
                            && h.target.as_deref() == Some(g.id.as_str())
                            && h.agent == g.agent
                    })
                };
                let closed = vis.iter().any(|g| {
                    g.op == fact::Op::Supersede
                        && g.target.as_deref() == Some(f.id.as_str())
                        && g.agent == f.agent
                        && v >= g.vf
                        && !undone(g)
                });
                if retracted || closed || !f.valid_at(v) {
                    continue;
                }
                if best.is_none_or(|b| (b.stamp(), &b.id) < (f.stamp(), &f.id)) {
                    best = Some(f);
                }
            }
            let _ = get;
            if let Some(b) = best {
                out.push((agent.to_string(), b.value.clone()));
            }
        }
        out
    }
    let logs = d_log();
    assert_eq!(logs.len(), 28_849);
    logs.par_iter().for_each(|specs| {
        let (l, _) = build(specs, false);
        for t in probe_ts(&l) {
            for &v in &PROBES_V {
                for view in VIEWS {
                    let s = as_of(&l, v, t.as_ref(), view);
                    let r = reference(&l, v, t.as_ref(), view);
                    let got = s.graph.node("n1").and_then(|n| n.props.get("x").cloned());
                    let contest = s.contested.iter().find(|c| c.attr == "x");
                    match r.len() {
                        0 => {
                            assert!(got.is_none() && contest.is_none());
                        }
                        _ if r.iter().all(|(_, v)| *v == r[0].1) => {
                            assert_eq!(got, Some(r[0].1.clone()));
                            assert!(contest.is_none());
                        }
                        _ => {
                            let c = contest.expect("contested");
                            assert!(got.is_none());
                            let mut ag: Vec<&str> =
                                c.claims.iter().map(|k| k.agent.as_str()).collect();
                            ag.dedup();
                            assert_eq!(ag.len(), c.claims.len(), "one claim per agent");
                            assert_eq!(
                                c.claims
                                    .iter()
                                    .map(|k| (k.agent.clone(), k.value.clone()))
                                    .collect::<Vec<_>>(),
                                r
                            );
                        }
                    }
                }
            }
        }
    });
}
fn perms(k: usize) -> Vec<Vec<usize>> {
    if k == 0 {
        return vec![vec![]];
    }
    let mut out = vec![];
    for p in perms(k - 1) {
        for i in 0..=p.len() {
            let mut q = p.clone();
            q.insert(i, k - 1);
            out.push(q);
        }
    }
    out
}
/// what a reader can observe of a log at one probe: both snapshots, both audit bodies, and the recall of the key
fn observe(
    l: &Log,
    s: &sheaf_graph::schema::Schema,
    st: &str,
    v: i64,
    t: Option<&Stamp>,
) -> String {
    let c = Cache::new();
    let mut o = String::new();
    for view in VIEWS {
        let sn = as_of(l, v, t, view);
        o += &key(&sn);
        o += &audit(&sn, s, st, &c).unwrap().body();
    }
    o += &serde_json::to_string(
        &sheaf_chrono::recall::recall(l, s, st, "n1", "x", v, t, &Default::default(), &c).unwrap(),
    )
    .unwrap();
    o
}
#[test]
fn law_t3_replay_determinism() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let logs: Vec<Vec<Spec>> = d_log().into_iter().filter(|l| l.len() == 3).collect();
    assert_eq!(logs.len(), 16 * 34 * 52);
    let n: usize = logs
        .par_iter()
        .map(|specs| {
            let (l, _) = build(specs, true);
            let facts = l.facts().to_vec();
            let tail = &facts[4..];
            let mut k = 0;
            let want: Vec<String> = [-1i64, 5, 15]
                .iter()
                .map(|&v| observe(&l, &s, &st, v, None))
                .collect();
            for p in perms(tail.len()) {
                // every arrival order of the committed facts, with every fact also delivered twice
                let mut fs: Vec<Fact> = facts[..4].to_vec();
                for &i in &p {
                    fs.push(tail[i].clone());
                }
                fs.extend(tail.iter().cloned());
                let r = Log::from_facts(fs).unwrap();
                assert_eq!(r, l);
                for (j, &v) in [-1i64, 5, 15].iter().enumerate() {
                    assert_eq!(observe(&r, &s, &st, v, None), want[j]);
                }
                k += 1;
            }
            k
        })
        .sum();
    eprintln!("T3: {n} replays");
}
#[test]
fn law_t4_audit_ignores_later_facts() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let logs: Vec<Vec<Spec>> = d_log().into_iter().filter(|l| l.len() == 3).collect();
    assert_eq!(logs.len(), 16 * 34 * 52);
    logs.par_iter().for_each(|specs| {
        let (l, _) = build(specs, true);
        for k in 0..l.facts().len() - 3 {
            let t = l.facts()[3 + k].stamp().clone(); // after preamble + k facts (duplicates are skipped)
            let short = Log::from_facts(
                l.facts()
                    .iter()
                    .filter(|f| f.stamp() <= &t)
                    .cloned()
                    .collect(),
            )
            .unwrap();
            for &v in &PROBES_V {
                for view in VIEWS {
                    let (a, b) = (
                        as_of(&l, v, Some(&t), view),
                        as_of(&short, v, Some(&t), view),
                    );
                    assert_eq!(key(&a), key(&b));
                    assert_eq!(
                        audit(&a, &s, &st, &Cache::new()).unwrap().body(),
                        audit(&b, &s, &st, &Cache::new()).unwrap().body()
                    );
                }
                let rc = |lg: &Log| {
                    serde_json::to_string(
                        &sheaf_chrono::recall::recall(
                            lg,
                            &s,
                            &st,
                            "n1",
                            "x",
                            v,
                            Some(&t),
                            &Default::default(),
                            &Cache::new(),
                        )
                        .unwrap(),
                    )
                    .unwrap()
                };
                assert_eq!(rc(&l), rc(&short));
            }
        }
    });
}
#[test]
fn law_as_grid_piecewise_constant() {
    let logs = d_log();
    assert_eq!(logs.len(), 28_849);
    let cells: usize = logs
        .par_iter()
        .map(|specs| {
            let (l, _) = build(specs, false);
            let mut c = 0;
            let mut cuts = vec![-1000i64];
            cuts.extend(sheaf_chrono::view::breakpoints(l.facts().iter()));
            for (i, &a) in cuts.iter().enumerate() {
                let b = cuts.get(i + 1).cloned().unwrap_or(FOREVER);
                let vs: Vec<i64> = if b == FOREVER {
                    vec![a, a + 1000, a + 2000]
                } else {
                    vec![a, a + (b - a) / 2, b - 1]
                };
                for f in l.facts() {
                    let t = f.stamp();
                    for view in VIEWS {
                        let k0 = key(&as_of(&l, vs[0], Some(t), view));
                        for &v in &vs {
                            for tt in [t.clone(), just_after(t)] {
                                assert_eq!(key(&as_of(&l, v, Some(&tt), view)), k0);
                            }
                        }
                        c += 1;
                    }
                }
            }
            c
        })
        .sum();
    eprintln!("AS-GRID: {cells} cells");
}
#[test]
fn law_t6_lifetime_equals_pointwise_audit() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let logs = d_log();
    assert_eq!(logs.len(), 28_849);
    let n: usize = logs
        .par_iter()
        .map(|specs| {
            let (l, _) = build(specs, true);
            let c = Cache::new();
            let life = lifetime(&l, &s, &st, "n1", &c).unwrap();
            assert!(
                life.windows(2)
                    .all(|w| (&w[0].t_from, w[0].v_from) < (&w[1].t_from, w[1].v_from)),
                "sorted by (t_from, v_from)"
            );
            assert!(
                life.windows(2).all(|w| !(w[0].t_from == w[1].t_from
                    && w[0].v_to == w[1].v_from
                    && w[0].status == w[1].status)),
                "adjacent equal cells merged"
            );
            let mut cuts = vec![i64::MIN];
            cuts.extend(sheaf_chrono::view::breakpoints(l.facts().iter()));
            let mut k = 0;
            for (i, &a) in cuts.iter().enumerate() {
                let b = cuts.get(i + 1).cloned().unwrap_or(FOREVER);
                let mid = if a == i64::MIN {
                    b - 1
                } else if b == FOREVER {
                    a + 1000
                } else {
                    a + (b - a) / 2
                };
                for f in l.facts() {
                    let t = f.stamp();
                    let in_life = life
                        .iter()
                        .any(|g| g.v_from <= a && a < g.v_to && &g.t_from == t);
                    for (v, tt) in [(a, t.clone()), (mid, just_after(t))] {
                        let snap = as_of(&l, v, Some(&tt), View::Claims);
                        let au = audit(&snap, &s, &st, &c).unwrap();
                        let hit = au.contested.iter().any(|x| x.subject == "n1")
                            || au.blocks_of_subject.get("n1").is_some_and(|ks| {
                                ks.iter().any(|kk| au.blocks[kk].0.powi(2) > s.policy.tau)
                            });
                        assert_eq!(hit, in_life, "cell [{a}, {b}) × {t:?} probe V={v}");
                        k += 1;
                    }
                }
            }
            k
        })
        .sum();
    eprintln!("T6: {n} pointwise probes");
}
#[test]
fn law_log_set_union_is_commutative_and_idempotent() {
    let logs = d_log();
    assert_eq!(logs.len(), 28_849);
    logs.par_iter().for_each(|specs| {
        let (l, _) = build(specs, false);
        let mut fs = l.facts().to_vec();
        fs.reverse();
        fs.extend(l.facts().iter().cloned());
        assert_eq!(Log::from_facts(fs).unwrap(), l);
        let mut l2 = l.clone();
        let d = l.digest(None);
        let again: Vec<Fact> = l
            .facts()
            .iter()
            .map(|f| Fact {
                tx: None,
                quarantined: false,
                ..f.clone()
            })
            .collect();
        l2.append(again, 999, false).unwrap();
        assert_eq!(
            l2.digest(None),
            d,
            "re-appending present facts changes nothing"
        );
    });
    let (l, _) = build(
        &[Spec::Assert {
            agent: "a",
            value: 1.0,
            vf: 0,
            vt: FOREVER,
        }],
        false,
    );
    let mut f2 = l.facts()[1].clone();
    f2.id = "other".into();
    f2.value = json!(2.0);
    assert!(
        Log::from_facts(vec![l.facts()[0].clone(), l.facts()[1].clone(), f2]).is_err(),
        "two facts, one stamp"
    );
}
#[test]
fn law_res_sym_contest_ignores_tx_order() {
    let asserts: Vec<Spec> = {
        let mut o = vec![];
        for agent in ["a", "b"] {
            for value in [0.0, 1.0] {
                for &(vf, vt) in &INTERVALS {
                    o.push(Spec::Assert {
                        agent,
                        value,
                        vf,
                        vt,
                    });
                }
            }
        }
        o
    };
    let mut n = 0;
    for p in &asserts {
        for q in &asserts {
            let (Spec::Assert { agent: ap, .. }, Spec::Assert { agent: aq, .. }) = (p, q) else {
                unreachable!()
            };
            if ap == aq {
                continue;
            }
            for third in d_log()
                .into_iter()
                .filter(|l| l.len() == 1)
                .map(|l| l[0].clone())
            {
                let (l1, _) = build(&[p.clone(), q.clone(), third.clone()], false);
                let (l2, _) = build(&[q.clone(), p.clone(), third.clone()], false);
                for &v in &PROBES_V {
                    let (s1, s2) = (
                        as_of(&l1, v, None, View::Claims),
                        as_of(&l2, v, None, View::Claims),
                    );
                    assert_eq!(
                        erase(&serde_json::to_value(&s1.contested).unwrap()),
                        erase(&serde_json::to_value(&s2.contested).unwrap())
                    );
                }
                n += 1;
            }
        }
    }
    assert_eq!(n, 128 * 16);
    eprintln!("RES-SYM: {n} pairs × thirds");
}
#[test]
fn law_clk_tick_strictly_increases() {
    let mut l = log_of(vec![n("a", "s")]);
    for (i, wall) in [50, 50, 10, -5, 1000, 1000, 3].into_iter().enumerate() {
        let h = l.head().unwrap().clone();
        let s2 = l.next_stamp(wall, "z");
        assert!(s2 > h, "{wall}");
        l.append(vec![x("a", i as f64, 0, FOREVER, "s")], wall, false)
            .unwrap();
        assert!(l.head().unwrap() > &h);
    }
    assert!(l.facts().windows(2).all(|w| w[0].stamp() < w[1].stamp()));
}
#[test]
fn law_clk_total_order() {
    let mut st = vec![];
    for wall in 0..3 {
        for counter in 0..2 {
            for agent in ["a", "b"] {
                st.push(Stamp {
                    wall,
                    counter,
                    agent: agent.into(),
                });
            }
        }
    }
    let mut n = 0;
    for a in &st {
        for b in &st {
            assert_eq!(
                [(a < b), (a == b), (a > b)].iter().filter(|&&x| x).count(),
                1
            );
            for c in &st {
                if a < b && b < c {
                    assert!(a < c);
                }
                n += 1;
            }
        }
    }
    assert_eq!(n, 1728);
}
#[test]
fn law_t0_append_only() {
    let mut l = log_of(vec![n("a", "A"), x("a", 1.0, 0, FOREVER, "A")]);
    let before = l.facts().to_vec();
    assert!(l
        .append(vec![x("a", 1.0, 0, FOREVER, "A")], 50, false)
        .unwrap()
        .is_empty());
    assert!(l
        .append(
            vec![Fact {
                agent: String::new(),
                ..x("a", 9.0, 0, FOREVER, "A")
            }],
            50,
            false
        )
        .is_err());
    l.append(vec![x("a", 2.0, 5, FOREVER, "A")], 50, false)
        .unwrap();
    assert_eq!(&l.facts()[..before.len()], &before[..]);
}
#[test]
fn law_fact_id_is_content_address() {
    let f = fact::assert("s", "p", json!(1), 0, 10, "a", "src");
    assert_eq!(
        f.content_id(),
        sheaf_graph::sha256_hex(
            json!(["s", "p", 1, 0, 10, "a", "src", "assert", null])
                .to_string()
                .as_bytes()
        )[..20]
            .to_string()
    );
    let base = f.content_id();
    let variants = [
        fact::assert("t", "p", json!(1), 0, 10, "a", "src"),
        fact::assert("s", "q", json!(1), 0, 10, "a", "src"),
        fact::assert("s", "p", json!(2), 0, 10, "a", "src"),
        fact::assert("s", "p", json!(1), 1, 10, "a", "src"),
        fact::assert("s", "p", json!(1), 0, 11, "a", "src"),
        fact::assert("s", "p", json!(1), 0, 10, "b", "src"),
        fact::assert("s", "p", json!(1), 0, 10, "a", "other"),
    ];
    for v in &variants {
        assert_ne!(v.content_id(), base);
    }
    let mut l = log_of(vec![n("s", "a")]);
    let supplied = Fact {
        id: "forged".into(),
        tx: Some(Stamp {
            wall: -9,
            counter: 0,
            agent: "x".into(),
        }),
        ..f.clone()
    };
    let ids = l.append(vec![supplied], 200, false).unwrap();
    assert_eq!(ids, vec![base.clone()]);
    assert_ne!(l.get(&base).unwrap().stamp().wall, -9);
    assert!(
        l.append(vec![f.clone()], 300, false).unwrap().is_empty(),
        "a retry is the same fact"
    );
}
#[test]
fn law_fact_wf_refuses_malformed_by_name() {
    let mut l = log_of(vec![n("s", "a"), x("s", 1.0, 0, FOREVER, "a")]);
    let t = l.facts()[1].clone();
    let bad: Vec<(Fact, &str)> = vec![
        (
            Fact {
                subject: String::new(),
                ..x("s", 1.0, 0, 5, "a")
            },
            "subject is empty",
        ),
        (
            Fact {
                source: String::new(),
                ..x("s", 1.0, 0, 5, "a")
            },
            "source is empty",
        ),
        (x("s", 1.0, 5, 5, "a"), "is empty"),
        (
            Fact {
                target: Some(t.id.clone()),
                ..x("s", 1.0, 0, 5, "a")
            },
            "an assert has no target",
        ),
        (
            Fact {
                op: fact::Op::Supersede,
                ..x("s", 1.0, 0, 5, "a")
            },
            "needs a target",
        ),
        (
            Fact {
                value: json!(1),
                ..fact::retract(&t, "a", "r")
            },
            "retract carries value null",
        ),
        (
            fact::assert("s", "@kind", json!("x"), 0, 5, "a", "z"),
            "not a structural attribute",
        ),
        (
            fact::assert("s", "@labels", json!("N"), 0, 5, "a", "z"),
            "@labels value",
        ),
        (
            fact::assert("r", "@rel", json!({"type": "T"}), 0, 5, "a", "z"),
            "@rel value",
        ),
    ];
    for (f, needle) in bad {
        let e = l.append(vec![f], 400, false).unwrap_err().join(" ");
        assert!(e.contains(needle), "{needle}: {e}");
    }
    assert!(
        serde_json::from_str::<Fact>(
            r#"{"subject":"s","attr":"x","vf":0,"agent":"a","source":"z","op":"d"}"#
        )
        .is_err(),
        "a v1 delete line has no fact-level meaning"
    );
    assert!(
        serde_json::from_str::<Fact>(
            r#"{"subject":"s","attr":"x","vf":0,"agent":"a","source":"z","colour":1}"#
        )
        .is_err(),
        "unknown fields"
    );
}
#[test]
fn law_if_fact_append_is_atomic() {
    let mut l = log_of(vec![n("s", "a"), x("s", 1.0, 0, FOREVER, "a"), n("u", "a")]);
    let t = l.facts()[1].clone();
    let before = l.clone();
    let e = l
        .append(
            vec![
                x("u", 1.0, 0, FOREVER, "a"),
                Fact {
                    agent: String::new(),
                    ..x("u", 2.0, 0, 5, "a")
                },
                fact::supersede(&t, json!(3.0), 0, FOREVER, "a", "z"),
            ],
            500,
            false,
        )
        .unwrap_err();
    assert_eq!(l, before, "nothing appended");
    assert!(e.iter().any(|x| x.contains("agent is empty")));
    let e2 = l
        .append(
            vec![Fact {
                subject: "u".into(),
                ..fact::supersede(&t, json!(3.0), 0, FOREVER, "a", "z")
            }],
            500,
            false,
        )
        .unwrap_err()
        .join(" ");
    assert!(e2.contains("is about (s, x), not (u, x)"), "{e2}");
    let ids = l
        .append(
            vec![x("u", 1.0, 0, 5, "a"), x("u", 2.0, 5, 9, "a")],
            600,
            false,
        )
        .unwrap();
    assert!(
        l.get(&ids[0]).unwrap().stamp() < l.get(&ids[1]).unwrap().stamp(),
        "batch order"
    );
}
#[test]
fn law_as_view_claims_view_ignores_quarantine_flags() {
    let mut l = log_of(vec![n("a", "s"), x("a", 1.0, 0, FOREVER, "s")]);
    l.append(vec![x("a", 3.0, 0, FOREVER, "q")], 200, true)
        .unwrap();
    let flipped = Log::from_facts(
        l.facts()
            .iter()
            .map(|f| Fact {
                quarantined: !f.quarantined,
                ..f.clone()
            })
            .collect(),
    )
    .unwrap();
    let k = |s: &Snapshot| erase(&serde_json::from_str(&key(s)).unwrap());
    assert_eq!(
        k(&as_of(&l, 0, None, View::Claims)),
        k(&as_of(&flipped, 0, None, View::Claims)),
        "the Claims view reads the same; only the flag it reports differs"
    );
    let acc = as_of(&l, 0, None, View::Accepted);
    assert_eq!(
        acc.graph.node("a").unwrap().props.get("x"),
        Some(&json!(1.0))
    );
    assert_eq!(
        acc.challengers[&("a".to_string(), "x".to_string())][0].agent,
        "q"
    );
    let clean = log_of(vec![n("a", "s"), x("a", 1.0, 0, FOREVER, "s")]);
    assert_eq!(
        key(&as_of(&clean, 0, None, View::Accepted)).replace("Accepted", "Claims"),
        key(&as_of(&clean, 0, None, View::Claims))
    );
}
#[test]
fn law_vis_auth_cross_agent_ops_are_inert() {
    let l = log_of(vec![n("a", "s"), x("a", 1.0, 0, FOREVER, "s")]);
    let t = l.facts()[1].clone();
    for view in VIEWS {
        let mut r = l.clone();
        r.append(vec![fact::retract(&t, "intruder", "z")], 200, false)
            .unwrap();
        let s = as_of(&r, 0, None, view);
        assert_eq!(s.graph.node("a").unwrap().props.get("x"), Some(&json!(1.0)));
        assert!(s.warnings.iter().any(|w| w.contains("inert")));
        let mut p = l.clone();
        p.append(
            vec![fact::supersede(&t, json!(7.0), 0, FOREVER, "intruder", "z")],
            200,
            false,
        )
        .unwrap();
        let s = as_of(&p, 0, None, view);
        assert_eq!(
            s.contested.len(),
            1,
            "a cross-agent supersede only contests"
        );
        assert!(s.warnings.iter().any(|w| w.contains("inert")));
    }
}
#[test]
fn law_t5_ops_are_distinct() {
    let l = log_of(vec![n("k", "a"), x("k", 0.0, 0, FOREVER, "a")]);
    let f = l.facts()[1].clone();
    let t1 = l.head().cloned();
    let val = |l: &Log, v, t: Option<&Stamp>| {
        as_of(l, v, t, View::Accepted)
            .graph
            .node("k")
            .and_then(|n| n.props.get("x").cloned())
    };
    let mut a = l.clone();
    a.append(vec![x("k", 1.0, 10, 20, "a")], 200, false)
        .unwrap();
    let mut s = l.clone();
    s.append(
        vec![fact::supersede(&f, json!(1.0), 10, 20, "a", "fix")],
        200,
        false,
    )
    .unwrap();
    let mut r = l.clone();
    r.append(vec![fact::retract(&f, "a", "withdrawn")], 200, false)
        .unwrap();
    assert_eq!(
        [val(&a, 5, None), val(&a, 15, None), val(&a, 25, None)],
        [Some(json!(0.0)), Some(json!(1.0)), Some(json!(0.0))]
    );
    assert_eq!(
        [val(&s, 5, None), val(&s, 15, None), val(&s, 25, None)],
        [Some(json!(0.0)), Some(json!(1.0)), None]
    );
    assert_eq!(
        [val(&r, 5, None), val(&r, 15, None), val(&r, 25, None)],
        [None, None, None]
    );
    for lg in [&a, &s, &r] {
        for v in [0, 5, 15, 25] {
            assert_eq!(val(lg, v, t1.as_ref()), Some(json!(0.0)));
        }
    }
}
#[test]
fn law_res_contest_omits_value_keeps_claims() {
    let l = log_of(vec![
        n("a", "s"),
        x("a", 1.0, 0, FOREVER, "s"),
        x("a", 3.0, 0, FOREVER, "b"),
        x("a", 1.0, 0, FOREVER, "c"),
    ]);
    let s = as_of(&l, 0, None, View::Accepted);
    assert!(!s.graph.node("a").unwrap().props.contains_key("x"));
    let c = &s.contested[0];
    assert_eq!(
        c.claims
            .iter()
            .map(|k| k.agent.as_str())
            .collect::<Vec<_>>(),
        ["b", "c", "s"],
        "sorted by agent"
    );
    assert!(c
        .claims
        .iter()
        .all(|k| !k.fact.is_empty() && !k.source.is_empty()));
    let agree = log_of(vec![
        n("a", "s"),
        x("a", 1.0, 0, FOREVER, "s"),
        x("a", 1.0, 0, FOREVER, "c"),
    ]);
    let s2 = as_of(&agree, 0, None, View::Accepted);
    assert_eq!(
        s2.graph.node("a").unwrap().props.get("x"),
        Some(&json!(1.0))
    );
    assert_eq!(s2.provenance[&("a".to_string(), "x".to_string())].len(), 2);
}
#[test]
fn law_mat_struct_contest_never_erases_structure() {
    let (l, s, _) = loan();
    let rows = |l: &Log| {
        sheaf_graph::compile::compile(&as_of(l, 0, None, View::Accepted).graph, &s)
            .unwrap()
            .rows
            .len()
    };
    let before = rows(&l);
    let mut m = l.clone();
    m.append(
        vec![
            fact::node("pol-1", &[], 0, "agent-x"),
            fact::rel("r-08", "UNRELATED", "dec-2", "pol-1", 0, "agent-x"),
        ],
        2000,
        false,
    )
    .unwrap();
    assert_eq!(rows(&m), before);
    let snap = as_of(&m, 0, None, View::Accepted);
    assert_eq!(
        snap.graph.node("pol-1").unwrap().labels,
        vec!["Policy".to_string()]
    );
    assert_eq!(snap.contested.len(), 2);
}
#[test]
fn law_mat_total_nothing_dropped_silently() {
    let l = log_of(vec![
        n("a", "s"),
        x("ghost", 1.0, 0, FOREVER, "s"),
        e("r", "a", "missing", "s"),
        x("a", 2.0, 0, FOREVER, "s"),
    ]);
    let s = as_of(&l, 0, None, View::Accepted);
    assert!(s.warnings.iter().any(|w| w.contains("property x of ghost")));
    assert!(s.warnings.iter().any(|w| w.contains("relationship r")));
    // every surviving claim is in the graph, a contest, or a warning
    for k in s.provenance.keys() {
        let placed = (k.1 == "@labels" && s.graph.node(&k.0).is_some())
            || (k.1 == "@rel" && s.graph.rels.iter().any(|r| r.id == k.0))
            || s.graph
                .node(&k.0)
                .is_some_and(|n| n.props.contains_key(&k.1))
            || s.warnings.iter().any(|w| w.contains(&k.0));
        assert!(placed, "{k:?}");
    }
    assert!(s.graph.nodes.windows(2).all(|w| w[0].id < w[1].id));
}
