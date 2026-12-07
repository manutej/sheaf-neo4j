//! Regressions from the independent v2 review (neo4j/v2/REVIEW-v2.md). Each test is the reviewer's reproduction,
//! asserting the behaviour the spec promises.
mod common;
use common::*;
use serde_json::json;
use sheaf_chrono::audit::audit;
use sheaf_chrono::engine::{self, Cache};
use sheaf_chrono::fact::{self, Fact, Log, Stamp, FOREVER};
use sheaf_chrono::gate::{commit, decision, gate, Certificate, Verdict};
use sheaf_chrono::recall::recall;
use sheaf_chrono::view::{as_of, View};
use sheaf_graph::compile::{CoordNode, CoordSheaf, Row};
use sheaf_graph::schema::Schema;

fn g(l: &Log, d: &[Fact], s: &Schema, st: &str) -> Certificate {
    gate(l, d, s, st, &Cache::new(), 10_000).unwrap()
}
fn find(l: &Log, s: &str, a: &str) -> Fact {
    l.facts()
        .iter()
        .rev()
        .find(|f| f.subject == s && f.attr == a)
        .unwrap()
        .clone()
}
fn conflicts(l: &Log, s: &Schema, st: &str) -> usize {
    audit(&as_of(l, 0, None, View::Accepted), s, st, &Cache::new())
        .unwrap()
        .conflicts
        .len()
}
fn has(c: &Certificate, q: &str) -> bool {
    c.reasons.iter().any(|r| r.contains(&format!("{q} ")))
}
fn step(l: &mut Log, d: Vec<Fact>, s: &Schema, st: &str, wall: i64) -> Certificate {
    let c = g(l, &d, s, st);
    commit(l, d, &c, wall).unwrap();
    c
}

#[test]
fn review_p1_1_resent_accepted_fact_stays_in_the_base() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 0.0, 0, FOREVER, "s"),
    ]);
    let (fa, fb) = (find(&l, "a", "x"), find(&l, "b", "x"));
    let x2 = fact::supersede(&fb, json!(1.0), 0, FOREVER, "s", "move");
    step(
        &mut l,
        vec![
            fact::supersede(&fa, json!(1.0), 0, FOREVER, "s", "move"),
            x2.clone(),
        ],
        &s,
        &st,
        200,
    );
    let y = vec![
        n("c", "s"),
        e("rc", "b", "c", "s"),
        x("c", 0.2, 0, FOREVER, "s"),
    ];
    assert!(has(&g(&l, &y, &s, &st), "Q1"));
    let mut d = vec![x2];
    d.extend(y);
    let c = g(&l, &d, &s, &st);
    assert_eq!(
        c.verdict,
        Verdict::Quarantine,
        "{:?} {:?}",
        c.reasons,
        c.notes
    );
    assert!(has(&c, "Q1"));
    commit(&mut l, d, &c, 300).unwrap();
    assert_eq!(conflicts(&l, &s, &st), 0);
}
#[test]
fn review_p1_2_labels_on_a_relationship_id_is_a_structural_contest() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
    ]);
    let c = g(&l, &[fact::node("r", &["Junk"], 0, "p")], &s, &st);
    assert_eq!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
    assert!(has(&c, "Q3"));
    commit(&mut l, vec![fact::node("r", &["Junk"], 0, "p")], &c, 200).unwrap();
    assert_eq!(
        as_of(&l, 0, None, View::Accepted).graph.rels.len(),
        1,
        "the row stays"
    );
    let c = g(&l, &[x("b", 1.0, 0, FOREVER, "q")], &s, &st);
    assert!(has(&c, "Q1"));
    // even an agent's own relationship keeps its kind: relabelling it is a contest, never a bare ADMIT
    let own = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s")]);
    assert_ne!(
        g(&own, &[fact::node("r", &["Junk"], 0, "s")], &s, &st).verdict,
        Verdict::Admit
    );
    // the CLI shape on the shipped fixture
    let (lf, sf, stf) = loan();
    let mut lf2 = lf.clone();
    let blind = vec![fact::assert(
        "r-05",
        "@labels",
        json!(["Anything"]),
        0,
        FOREVER,
        "mallory",
        "m",
    )];
    let c = g(&lf2, &blind, &sf, &stf);
    assert_eq!(c.verdict, Verdict::Quarantine);
    commit(&mut lf2, blind, &c, 20).unwrap();
    let c = g(
        &lf2,
        &[fact::assert(
            "org-2",
            "annual_revenue",
            json!(1900000),
            0,
            FOREVER,
            "mallory",
            "m",
        )],
        &sf,
        &stf,
    );
    assert!(has(&c, "Q1"), "{:?}", c.reasons);
}
#[test]
fn review_p1_3_cas_sees_a_shadowed_relationship() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        n("c", "s"),
        n("d", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
    ]);
    step(
        &mut l,
        vec![fact::rel("r", "T", "c", "d", 0, "s")],
        &s,
        &st,
        150,
    );
    let f2 = find(&l, "r", "@rel");
    let (d1, d2) = (
        vec![x("b", 1.0, 0, FOREVER, "q")],
        vec![fact::retract(&f2, "s", "undo")],
    );
    let (c1, c2) = (g(&l, &d1, &s, &st), g(&l, &d2, &s, &st));
    let mut l1 = l.clone();
    commit(&mut l1, d2.clone(), &c2, 200).unwrap();
    assert!(commit(&mut l1, d1.clone(), &c1, 201)
        .unwrap_err()
        .starts_with("Stale"));
    let mut l2 = l.clone();
    commit(&mut l2, d1, &c1, 200).unwrap();
    assert!(commit(&mut l2, d2, &c2, 201)
        .unwrap_err()
        .starts_with("Stale"));
}
#[test]
fn review_p1_4_q6_is_judged_on_the_old_structure() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let base = {
        let mut l = Log::new();
        l.append(
            vec![
                n("a", "p"),
                n("b", "s"),
                e("r", "a", "b", "p"),
                x("b", 1.0, 0, FOREVER, "s"),
            ],
            100,
            false,
        )
        .unwrap();
        l.append(vec![x("a", 0.0, 0, FOREVER, "p")], 101, false)
            .unwrap();
        l
    };
    let (rel, av, al) = (
        find(&base, "r", "@rel"),
        find(&base, "a", "x"),
        find(&base, "a", "@labels"),
    );
    assert!(has(
        &g(&base, &[fact::retract(&rel, "p", "cleanup")], &s, &st),
        "Q6"
    ));
    let c = g(
        &base,
        &[
            fact::retract(&rel, "p", "cleanup"),
            fact::supersede(&av, json!(1e-9), 0, FOREVER, "p", "touch"),
        ],
        &s,
        &st,
    );
    assert_eq!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
    assert!(has(&c, "Q6"));
    let c = g(&base, &[fact::retract(&al, "p", "cleanup")], &s, &st);
    assert_eq!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
    assert!(has(&c, "Q6"));
    // resolving by evidence on the old structure is still allowed
    let c = g(
        &base,
        &[
            fact::retract(&rel, "p", "cleanup"),
            fact::supersede(&av, json!(1.0), 0, FOREVER, "p", "agree"),
        ],
        &s,
        &st,
    );
    assert_ne!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
    let c = g(&base, &[fact::retract(&av, "p", "withdraw")], &s, &st);
    assert_eq!(c.verdict, Verdict::AdmitSuperseding, "{:?}", c.reasons);
}
#[test]
fn review_p1_5_no_credit_through_a_merge() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = Log::new();
    l.append(
        vec![
            n("a1", "s"),
            n("a2", "s"),
            e("ra", "a1", "a2", "s"),
            x("a1", 0.0, 0, FOREVER, "s"),
            n("b1", "s"),
            n("b2", "s"),
            e("rb", "b1", "b2", "s"),
            x("b1", 0.0, 0, FOREVER, "s"),
        ],
        100,
        false,
    )
    .unwrap();
    l.append(vec![x("a2", 1.0, 0, FOREVER, "p")], 101, false)
        .unwrap();
    let fa2 = find(&l, "a2", "x");
    let c = g(
        &l,
        &[
            fact::supersede(&fa2, json!(0.6), 0, FOREVER, "p", "soften"),
            e("bridge", "a2", "b2", "p"),
            x("b2", 0.8, 0, FOREVER, "p"),
        ],
        &s,
        &st,
    );
    assert_eq!(
        c.verdict,
        Verdict::Quarantine,
        "{:?} {:?}",
        c.reasons,
        c.notes
    );
    assert!(has(&c, "Q1"));
    // a merge that adds no new disagreement and lowers the old one is admitted
    let c = g(
        &l,
        &[
            fact::supersede(&fa2, json!(0.0), 0, FOREVER, "p", "agree"),
            e("bridge", "a2", "b2", "p"),
        ],
        &s,
        &st,
    );
    assert_ne!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
}
fn sheaf(n: usize, rows: &[(usize, usize, f64, f64)], vals: &[Option<f64>]) -> CoordSheaf {
    CoordSheaf {
        nodes: (0..n)
            .map(|i| CoordNode {
                id: format!("c{i:06}.x"),
                node: format!("c{i:06}"),
                coord: "x".into(),
                prop: "x".into(),
                raw: vals[i].map(|v| json!(v)),
                value: vals[i],
            })
            .collect(),
        rows: rows
            .iter()
            .enumerate()
            .map(|(j, &(u, v, gu, gv))| Row {
                label: format!("r{j:06}#0"),
                rel: format!("r{j:06}"),
                ty: "T".into(),
                k: 0,
                u,
                v,
                gu,
                gv,
            })
            .collect(),
        warnings: vec![],
        illtyped: vec![],
    }
}
#[test]
fn review_p1_6_omega_survives_free_sections_outside_f64() {
    for nrows in [1000usize, 1070, 1080, 1100, 20000] {
        let rows: Vec<(usize, usize, f64, f64)> =
            (0..nrows).map(|i| (i, i + 1, 2.0, 1.0)).collect();
        let mut vals = vec![None; nrows + 1];
        vals[0] = Some(1.0);
        vals[nrows] = Some(1.0);
        let r = engine::solve(&engine::blocks(&sheaf(nrows + 1, &rows, &vals), "salt")[0]);
        assert!(
            r.omega.is_finite() && (r.omega - 1.0).abs() < 1e-9,
            "n = {nrows}: ω = {}",
            r.omega
        );
        assert!(r.witness.is_some());
        assert!(
            r.omega * r.omega <= r.obstruction + 1e-12
                && r.obstruction <= 2.0 * r.omega * r.omega + 1e-12
        );
    }
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":1e200,"gv":1e-200}]}}}).to_string();
    assert!(
        sheaf_graph::schema::load(&t).is_err(),
        "gains outside [1e-100, 1e100] are refused by the schema"
    );
}
#[test]
fn review_p2_1_and_2_labels_say_what_was_not_done() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
    ]);
    let d = vec![x("b", 1.0, 0, FOREVER, "q")];
    step(&mut l, d.clone(), &s, &st, 200);
    let fa = find(&l, "a", "x");
    step(
        &mut l,
        vec![fact::supersede(&fa, json!(1.0), 0, FOREVER, "s", "agree")],
        &s,
        &st,
        300,
    );
    let c = g(&l, &d, &s, &st);
    assert_eq!(c.held.len(), 1);
    assert!(decision(&c).contains("STILL HELD"), "{}", decision(&c));
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
    ]);
    let d = vec![
        x("b", 0.0, 0, FOREVER, "q"),
        fact::assert("a", "xx", json!(123), 0, FOREVER, "q", "typo"),
        fact::node("zz", &["Unknown"], 0, "q"),
    ];
    let c = g(&l, &d, &s, &st);
    assert!(decision(&c).contains("PARTLY-CHECKED"), "{}", decision(&c));
    // an unrelated property write on a node of a conflicted block changes no block and is not Q2
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 1.0, 0, FOREVER, "s"),
    ]);
    let c = g(
        &l,
        &[fact::assert("a", "note", json!("hi"), 0, FOREVER, "q", "t")],
        &s,
        &st,
    );
    assert_ne!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
}
#[test]
fn review_p2_3_recall_reads_every_coordinate_of_a_property() {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"a_raw":{"prop":"x"},"b_chk":{"prop":"x"}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"b_chk","v":"b_chk"}]}}}).to_string();
    let s = sheaf_graph::schema::load(&t).unwrap();
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 1.0, 0, FOREVER, "s"),
    ]);
    let r = recall(
        &l,
        &s,
        &t,
        "a",
        "x",
        0,
        None,
        &Default::default(),
        &Cache::new(),
    )
    .unwrap();
    assert_eq!(r.tag, "flagged");
    assert!(r.checked);
    // 480000 and 480000.0 are one value
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = log_of(vec![
        n("a", "s"),
        fact::assert("a", "x", json!(480000), 0, FOREVER, "s", "t"),
    ]);
    assert!(!has(
        &g(
            &l,
            &[fact::assert(
                "a",
                "x",
                json!(480000.0),
                0,
                FOREVER,
                "q",
                "t"
            )],
            &s,
            &st
        ),
        "Q3"
    ));
}
#[test]
fn review_p2_4_block_keys_are_injective() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let gb = "3ff0000000000000";
    let d = vec![
        n("a", "p"),
        n("b", "p"),
        n("c", "p"),
        e("s1", "b", "c", "p"),
        e("t", "a", "b", "p"),
        x("c", 1.0, 0, FOREVER, "p"),
    ];
    let n1 = "a.x\u{2}-\u{3}b".to_string();
    let rl = format!("s1#0\u{2}1:2:{gb}:{gb}\u{3}t");
    let mut l = Log::new();
    assert!(
        l.append(vec![n(&n1, "p")], 1, false).is_err(),
        "control characters in a subject are refused"
    );
    let key = |fs: Vec<Fact>| {
        let cs =
            sheaf_graph::compile::compile(&as_of(&log_of(fs), 0, None, View::Accepted).graph, &s)
                .unwrap();
        engine::blocks(&cs, &sheaf_chrono::audit::salt(&st, &s))[0]
            .key
            .clone()
    };
    let kd = key(d);
    let cs = CoordSheaf {
        nodes: vec![
            CoordNode {
                id: format!("{n1}.x"),
                node: n1.clone(),
                coord: "x".into(),
                prop: "x".into(),
                raw: None,
                value: None,
            },
            CoordNode {
                id: "c.x".into(),
                node: "c".into(),
                coord: "x".into(),
                prop: "x".into(),
                raw: Some(json!(1.0)),
                value: Some(1.0),
            },
        ],
        rows: vec![Row {
            label: format!("{rl}#0"),
            rel: rl.clone(),
            ty: "T".into(),
            k: 0,
            u: 0,
            v: 1,
            gu: 1.0,
            gv: 1.0,
        }],
        warnings: vec![],
        illtyped: vec![],
    };
    assert_ne!(
        engine::blocks(&cs, &sheaf_chrono::audit::salt(&st, &s))[0].key,
        kd
    );
}
#[test]
fn review_p2_6_over_budget_publishes_no_flags_or_energy() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut f = vec![];
    for i in 0..40 {
        f.push(n(&format!("v{i:02}"), "s"));
        if i > 0 {
            f.push(e(
                &format!("p{i:02}"),
                &format!("v{:02}", i - 1),
                &format!("v{i:02}"),
                "s",
            ));
        }
    }
    f.push(e("c", "v00", "v39", "s"));
    f.push(x("v00", 5.0, 0, FOREVER, "s"));
    f.push(x("v20", 5.0, 0, FOREVER, "s"));
    let a = audit(
        &as_of(&log_of(f), 0, None, View::Accepted),
        &s,
        &st,
        &Cache::with_cap(1),
    )
    .unwrap();
    assert_eq!(a.verdict, "over-budget");
    assert!(a.flags.is_empty());
    assert_eq!(a.totals.energy, 0.0);
    assert!(a.fills.is_empty());
}
#[test]
fn review_p2_7_logs_are_verified_on_load() {
    let l = log_of(vec![n("a", "s"), n("b", "s"), n("c", "s")]);
    let f = l.facts().to_vec();
    let again = Fact {
        tx: Some(Stamp {
            wall: 500,
            counter: 0,
            agent: "s".into(),
        }),
        ..f[0].clone()
    };
    assert!(
        Log::from_facts(vec![f[0].clone(), f[1].clone(), f[2].clone(), again]).is_err(),
        "one id at two stamps"
    );
    let bad = Fact {
        id: "not-the-content-id".into(),
        value: json!(["Other"]),
        ..f[0].clone()
    };
    assert!(Log::from_facts(vec![bad]).is_err());
    let tampered = Fact {
        value: json!(["Other"]),
        ..f[0].clone()
    };
    assert!(
        Log::from_facts(vec![tampered]).is_err(),
        "edited value, kept id"
    );
    assert!(
        Log::from_facts(vec![Fact {
            tx: None,
            ..f[0].clone()
        }])
        .is_err(),
        "no stamp"
    );
}
#[test]
fn review_p3_supersede_truncation_follows_the_supersede() {
    let mut l = log_of(vec![
        n("a", "s"),
        fact::assert("a", "x", json!(1.0), 0, FOREVER, "s", "t"),
    ]);
    let f = find(&l, "a", "x");
    l.append(
        vec![fact::supersede(&f, json!(2.0), 10, 20, "s", "oops")],
        200,
        false,
    )
    .unwrap();
    let gs = find(&l, "a", "x");
    l.append(vec![fact::retract(&gs, "s", "undo")], 300, false)
        .unwrap();
    let val = |v| {
        as_of(&l, v, None, View::Accepted)
            .graph
            .node("a")
            .and_then(|n| n.props.get("x").cloned())
    };
    assert_eq!(
        [val(5), val(15), val(25)],
        [Some(json!(1.0)), Some(json!(1.0)), Some(json!(1.0))],
        "a retracted supersede no longer truncates"
    );
}
#[test]
fn review_p3_empty_basis_commutes() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = Log::new();
    let (d1, d2) = (vec![n("a", "p")], vec![n("zz", "q")]);
    let (c1, c2) = (g(&l, &d1, &s, &st), g(&l, &d2, &s, &st));
    let mut l1 = l.clone();
    commit(&mut l1, d1, &c1, 1).unwrap();
    commit(&mut l1, d2, &c2, 2).unwrap();
}
#[test]
fn review_p3_huge_finite_gains_do_not_panic() {
    let t = json!({"format":"sheaf-schema/v1","labels":{"N":{"x":{"prop":"x","encode":{"ordinal":{"lo":0.0,"hi":1.0}}}}},"relations":{"T":{"from":"N","to":"N","agree":[{"u":"x","v":"x","gu":1e100,"gv":1e100}]}}}).to_string();
    let s = sheaf_graph::schema::load(&t).unwrap();
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        n("c", "s"),
        e("r", "a", "b", "s"),
        e("r2", "b", "c", "s"),
        fact::assert("a", "x", json!("hi"), 0, FOREVER, "s", "t"),
    ]);
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &t, &Cache::new()).unwrap();
    assert!(a.fills.iter().all(|f| f.value.is_finite()));
}
