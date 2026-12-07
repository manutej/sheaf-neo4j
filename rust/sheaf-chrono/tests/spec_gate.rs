//! Spec laws of 1.5 gate (neo4j/v2/spec.json): the gate as a commit protocol.
mod common;
use common::*;
use rayon::prelude::*;
use serde_json::json;
use sheaf_chrono::audit::audit;
use sheaf_chrono::engine::Cache;
use sheaf_chrono::fact::{self, Fact, Log, FOREVER};
use sheaf_chrono::gate::{commit, decision, gate, Certificate, Verdict};
use sheaf_chrono::view::{as_of, breakpoints, View};
use sheaf_graph::schema::Schema;
use std::collections::BTreeSet;

fn g(l: &Log, d: &[Fact], s: &Schema, st: &str) -> Certificate {
    gate(l, d, s, st, &Cache::new(), 10_000).unwrap()
}
fn has(c: &Certificate, q: &str) -> bool {
    c.reasons.iter().any(|r| r.contains(&format!("{q} ")))
}
fn judged(c: &Certificate) -> String {
    serde_json::to_string(&(
        &c.verdict,
        c.checked_nothing,
        &c.reasons,
        &c.runs,
        &c.region,
    ))
    .unwrap()
}
fn graph_facts(text: &str, agent: &str) -> Vec<Fact> {
    sheaf_chrono::facts_from_graph(
        &sheaf_graph::graph::parse_lines(text).unwrap(),
        agent,
        "cdc",
        0,
    )
}
/// no block of the Accepted view in conflict at any breakpoint
fn accepted_clean(l: &Log, s: &Schema, st: &str) -> bool {
    let mut vs = vec![-1i64];
    vs.extend(breakpoints(l.facts().iter()));
    vs.iter().all(|&v| {
        audit(&as_of(l, v, None, View::Accepted), s, st, &Cache::new())
            .unwrap()
            .conflicts
            .is_empty()
    })
}

#[test]
fn law_gamma_judge_verdict_table() {
    let (mut l, s, st) = loan_coherent();
    l.append(
        vec![
            fact::node("org-9", &["Organization"], 0, "system"),
            fact::node("app-9", &["Application"], 0, "system"),
            fact::rel("r-99", "SUBMITTED", "org-9", "app-9", 0, "system"),
            fact::assert(
                "org-9",
                "annual_revenue",
                json!(500000),
                2025,
                2026,
                "system",
                "filing-2025",
            ),
            fact::assert(
                "app-9",
                "stated_revenue",
                json!(500000),
                2025,
                2026,
                "system",
                "filing-2025",
            ),
        ],
        500,
        false,
    )
    .unwrap();
    // a 2026 value beside the 2025 one: an update, not a contradiction
    let upd = vec![
        fact::assert(
            "org-9",
            "annual_revenue",
            json!(640000),
            2026,
            FOREVER,
            "system",
            "filing-2026",
        ),
        fact::assert(
            "app-9",
            "stated_revenue",
            json!(640000),
            2026,
            FOREVER,
            "system",
            "filing-2026",
        ),
    ];
    let c = g(&l, &upd, &s, &st);
    assert_eq!(c.verdict, Verdict::Admit, "{:?}", c.reasons);
    assert!(!c.checked_nothing);
    // a same-agent correction
    let (o, a) = (
        l.facts()
            .iter()
            .find(|f| f.subject == "org-9" && f.attr == "annual_revenue")
            .unwrap()
            .clone(),
        l.facts()
            .iter()
            .find(|f| f.subject == "app-9" && f.attr == "stated_revenue")
            .unwrap()
            .clone(),
    );
    let fix = vec![
        fact::supersede(&o, json!(520000), 2025, 2026, "system", "amended"),
        fact::supersede(&a, json!(520000), 2025, 2026, "system", "amended"),
    ];
    let c = g(&l, &fix, &s, &st);
    assert_eq!(c.verdict, Verdict::AdmitSuperseding, "{:?}", c.reasons);
    assert_eq!(c.displaced.len(), 2);
    // a second agent's different value
    let c = g(
        &l,
        &[fact::assert(
            "org-1",
            "annual_revenue",
            json!(500000),
            0,
            FOREVER,
            "crm",
            "crm-sync",
        )],
        &s,
        &st,
    );
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(has(&c, "Q3"), "{:?}", c.reasons);
    // the shipped delta-bad on the shipped fixture
    let (base, s0, st0) = loan();
    let bad = graph_facts(&fixture("delta-bad.jsonl"), "agent-x");
    let c = g(&base, &bad, &s0, &st0);
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(
        has(&c, "Q2"),
        "the shipped pol-1 block already holds the dec-2 conflict, and dec-8 raises it: {:?}",
        c.reasons
    );
    let c = g(&l, &bad, &s, &st);
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(
        has(&c, "Q1"),
        "on the corrected fixture it is a new conflict: {:?}",
        c.reasons
    );
    // no credit between blocks that merely share a node: dec-5's tier conflict does not cover the max_risk block
    assert!(
        c.runs
            .iter()
            .flat_map(|r| &r.blocks)
            .all(|b| b.before.len() <= 2),
        "predecessors share a coordinate"
    );
    // the empty delta
    let c = g(&l, &[], &s, &st);
    assert_eq!(c.verdict, Verdict::Admit);
    assert!(c.reasons.is_empty());
    // delta-good: ADMIT on the corrected fixture; on the shipped one its dec-7 joins the pol-1 block that already holds
    // the dec-2 conflict without lowering it, so it waits (Q2: an existing conflict is not cover)
    let good = graph_facts(&fixture("delta-good.jsonl"), "agent-y");
    let c = g(&l, &good, &s, &st);
    assert_eq!(c.verdict, Verdict::Admit, "{:?}", c.reasons);
    let c = g(&base, &good, &s0, &st0);
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(has(&c, "Q2"), "{:?}", c.reasons);
    // the shipped delta-fix lowers that conflict and is admitted
    let fix = graph_facts(&fixture("delta-fix.jsonl"), "system");
    let c = g(&base, &fix, &s0, &st0);
    assert_ne!(c.verdict, Verdict::Quarantine, "{:?}", c.reasons);
}
#[test]
fn law_gamma_cells_every_met_valid_cell_is_judged() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, 50, "s"),
        x("a", 1.0, 50, FOREVER, "s"),
    ]);
    for (vf, vt) in [(0, FOREVER), (0, 60), (40, 55)] {
        let c = g(&l, &[x("b", 0.0, vf, vt, "p")], &s, &st);
        assert_eq!(c.verdict, Verdict::Quarantine, "[{vf}, {vt})");
        assert!(
            c.reasons.iter().all(|r| r.starts_with("valid [50, ")),
            "{:?}",
            c.reasons
        );
        assert!(
            c.runs
                .iter()
                .any(|r| r.v_from <= 0.max(vf) && r.v_to == 50 && r.reasons.is_empty()),
            "the agreeing cell is judged too"
        );
    }
    let c = g(&l, &[x("b", 0.0, 0, 50, "p")], &s, &st);
    assert_eq!(
        c.verdict,
        Verdict::Admit,
        "a delta that meets only the agreeing cell"
    );
}
#[test]
fn law_gamma_loc_disjoint_base_never_changes_verdict() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let us: Vec<Vec<Fact>> = vec![
        vec![],
        vec![
            n("c1", "s"),
            n("c2", "s"),
            e("rc", "c1", "c2", "s"),
            x("c1", 0.0, 0, FOREVER, "s"),
            x("c2", 0.0, 0, FOREVER, "s"),
        ],
        vec![
            n("c1", "s"),
            n("c2", "s"),
            e("rc", "c1", "c2", "s"),
            x("c1", 0.0, 0, FOREVER, "s"),
            x("c2", 1.0, 0, FOREVER, "s"),
        ],
        vec![
            n("c1", "s"),
            n("c2", "s"),
            e("rc", "c1", "c2", "s"),
            x("c1", 0.0, 0, FOREVER, "s"),
            x("c2", 4e6, 0, 5, "s"),
            x("c2", -4e6, 5, 12, "s"),
            x("c2", 4e6, 12, FOREVER, "s"),
        ],
    ];
    let mut n = 0;
    for d in d_gate_deltas("a", "p") {
        let want = judged(&g(&d_gate_base(vec![]), &d, &s, &st));
        for u in &us {
            let c = g(&d_gate_base(u.clone()), &d, &s, &st);
            assert_eq!(judged(&c), want);
            assert!(!c.region.iter().any(|r| r.starts_with('c') || r == "rc"));
            n += 1;
        }
    }
    assert_eq!(n, 16);
}
#[test]
fn law_gamma_order_disjoint_deltas_commute() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let base = d_gate_base(vec![]);
    let mut n = 0;
    for da in d_gate_deltas("a", "p") {
        for db in d_gate_deltas("b", "q") {
            let (ca, cb) = (g(&base, &da, &s, &st), g(&base, &db, &s, &st));
            let mut l1 = base.clone();
            commit(&mut l1, da.clone(), &ca, 20_000).unwrap();
            commit(&mut l1, db.clone(), &cb, 20_001).unwrap();
            let mut l2 = base.clone();
            commit(&mut l2, db.clone(), &cb, 20_000).unwrap();
            commit(&mut l2, da.clone(), &ca, 20_001).unwrap();
            let ids = |l: &Log| {
                l.facts()
                    .iter()
                    .map(|f| (f.id.clone(), f.quarantined))
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(ids(&l1), ids(&l2));
            for view in [View::Accepted, View::Claims] {
                let au = |l: &Log| {
                    erase(
                        &serde_json::from_str(
                            &audit(&as_of(l, 0, None, view), &s, &st, &Cache::new())
                                .unwrap()
                                .body(),
                        )
                        .unwrap(),
                    )
                };
                assert_eq!(au(&l1), au(&l2));
            }
            assert_eq!(judged(&g(&base, &da, &s, &st)), judged(&ca));
            n += 2;
        }
    }
    assert_eq!(n, 32);
    // deltas whose regions meet are serialised
    let (d1, d2) = (
        vec![x("a1", 0.0, 0, FOREVER, "p")],
        vec![x("a2", 0.0, 0, FOREVER, "q")],
    );
    let (c1, c2) = (g(&base, &d1, &s, &st), g(&base, &d2, &s, &st));
    let mut l = base.clone();
    commit(&mut l, d1, &c1, 30_000).unwrap();
    assert!(commit(&mut l, d2, &c2, 30_001)
        .unwrap_err()
        .starts_with("Stale"));
}
#[test]
fn law_gamma_cas_stale_basis_is_refused() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let base = log_of(vec![n("a", "s"), n("b", "s"), e("r", "a", "b", "s")]);
    let (dp, dq) = (
        vec![x("a", 0.0, 0, FOREVER, "p")],
        vec![x("b", 1.0, 0, FOREVER, "q")],
    );
    let (cp, cq) = (g(&base, &dp, &s, &st), g(&base, &dq, &s, &st));
    assert_eq!(
        (cp.verdict, cq.verdict),
        (Verdict::Admit, Verdict::Admit),
        "each alone is fine"
    );
    let mut l = base.clone();
    commit(&mut l, dp, &cp, 100).unwrap();
    let before = l.clone();
    let e = commit(&mut l, dq.clone(), &cq, 101).unwrap_err();
    assert!(e.starts_with("Stale"), "{e}");
    assert_eq!(l, before, "nothing appended");
    let again = g(&l, &dq, &s, &st);
    assert_eq!(again.verdict, Verdict::Quarantine);
    assert!(has(&again, "Q1"));
    assert!(
        commit(&mut l, vec![x("b", 2.0, 0, FOREVER, "q")], &again, 102)
            .unwrap_err()
            .contains("different delta")
    );
    // an unrelated later fact does not stale a certificate
    let c = g(&l, &[x("a", 0.0, 0, FOREVER, "z")], &s, &st);
    l.append(vec![n("far", "s")], 103, false).unwrap();
    commit(&mut l, vec![x("a", 0.0, 0, FOREVER, "z")], &c, 104).unwrap();
}
#[test]
fn law_gamma_basis_verdict_is_replay_stable() {
    let (l, s, st) = loan_coherent();
    let d = vec![fact::assert(
        "org-1",
        "annual_revenue",
        json!(500000),
        0,
        FOREVER,
        "crm",
        "crm",
    )];
    let c0 = g(&l, &d, &s, &st);
    assert_eq!(c0.basis.as_ref(), l.head());
    assert_eq!(c0.basis_digest, l.digest(l.head()));
    let mut longer = l.clone();
    longer
        .append(
            vec![
                fact::assert(
                    "org-1",
                    "annual_revenue",
                    json!(1),
                    0,
                    FOREVER,
                    "zz",
                    "later",
                ),
                n("q1", "s"),
            ],
            9_000,
            false,
        )
        .unwrap();
    let prefix = Log::from_facts(longer.prefix(l.head().unwrap()).cloned().collect()).unwrap();
    assert_eq!(g(&prefix, &d, &s, &st).body(), c0.body());
    // a delta already in the log is judged against the base without it
    let ok = vec![fact::assert(
        "org-2",
        "annual_revenue",
        json!(620000),
        0,
        FOREVER,
        "system",
        "filing",
    )];
    let c1 = g(&l, &ok, &s, &st);
    let mut l2 = l.clone();
    commit(&mut l2, ok.clone(), &c1, 9_100).unwrap();
    let c2 = g(&l2, &ok, &s, &st);
    assert_eq!((c2.new_facts, c2.already_present), (0, 1));
    assert_eq!(c2.verdict, c1.verdict);
    // the rejected write fed back as post-commit CDC
    let (base, s0, st0) = loan();
    let bad = graph_facts(&fixture("delta-bad.jsonl"), "agent-x");
    let c = g(&base, &bad, &s0, &st0);
    let mut lb = base.clone();
    commit(&mut lb, bad.clone(), &c, 9_200).unwrap();
    let cdc = g(&lb, &bad, &s0, &st0);
    assert_eq!(cdc.verdict, Verdict::Quarantine);
    assert_eq!(cdc.new_facts, 0);
}
#[test]
fn law_gamma_erase_removal_is_judged_and_named() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 1.0, 0, FOREVER, "s"),
    ]);
    let rel = l.facts().iter().find(|f| f.attr == "@rel").unwrap().clone();
    let bv = l
        .facts()
        .iter()
        .find(|f| f.subject == "b" && f.attr == "x")
        .unwrap()
        .clone();
    let c = g(&l, &[fact::retract(&rel, "s", "cleanup")], &s, &st);
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(has(&c, "Q6"));
    assert!(
        c.reasons
            .iter()
            .any(|r| r.contains("a.x = 0.0") && r.contains("b.x = 1.0")),
        "{:?}",
        c.reasons
    );
    let c = g(&l, &[fact::retract(&bv, "s", "wrong")], &s, &st);
    assert_eq!(c.verdict, Verdict::AdmitSuperseding);
    assert_eq!(c.displaced, vec![bv.id.clone()]);
    assert!(
        c.notes.iter().any(|x| x.contains("resolved by retraction")),
        "{:?}",
        c.notes
    );
    // own removal on a coherent block: never bare ADMIT
    let ok = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 0.0, 0, FOREVER, "s"),
    ]);
    for t in ok
        .facts()
        .iter()
        .filter(|f| f.subject != "a" || f.attr != "@labels")
    {
        let c = g(&ok, &[fact::retract(t, "s", "withdraw")], &s, &st);
        assert_ne!(c.verdict, Verdict::Admit, "{} {}", t.subject, t.attr);
        if c.verdict == Verdict::AdmitSuperseding {
            assert!(c.displaced.contains(&t.id));
        }
    }
}
#[test]
fn law_gamma_noratchet_budget_is_absolute() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let base = log_of(vec![
        n("a", "s"),
        n("b", "s"),
        e("r", "a", "b", "s"),
        x("a", 0.0, 0, FOREVER, "s"),
        x("b", 0.0, 0, FOREVER, "s"),
    ]);
    let orig = base
        .facts()
        .iter()
        .find(|f| f.subject == "a" && f.attr == "x")
        .unwrap()
        .clone();
    let mut l = base.clone();
    let mut prev = orig.clone();
    let mut first_q = None;
    for k in 1..=60 {
        let v = k as f64 * 5e-5;
        let step = vec![fact::supersede(&prev, json!(v), 0, FOREVER, "s", "walk")];
        let c = g(&l, &step, &s, &st);
        let once = g(
            &base,
            &[fact::supersede(&orig, json!(v), 0, FOREVER, "s", "walk")],
            &s,
            &st,
        );
        assert_eq!(
            c.verdict, once.verdict,
            "step {k}: the path does not matter"
        );
        if c.verdict == Verdict::Quarantine {
            first_q.get_or_insert(k);
        } else {
            let ids = commit(&mut l, step, &c, 1_000 + k).unwrap();
            prev = l.get(&ids[0]).unwrap().clone();
        }
    }
    assert_eq!(first_q, Some(41), "ω = v/2 crosses σ = 1e-3 at v = 2e-3");
    assert!(accepted_clean(&l, &s, &st));
}
#[test]
fn law_gamma_nocover_conflict_is_not_cover() {
    let (l, s, st) = loan();
    let m5 = l
        .facts()
        .iter()
        .find(|f| f.subject == "mem-5" && f.attr == "annual_revenue")
        .unwrap()
        .clone();
    let c = g(
        &l,
        &[fact::supersede(
            &m5,
            json!(-240000),
            0,
            FOREVER,
            &m5.agent,
            "edit",
        )],
        &s,
        &st,
    );
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(has(&c, "Q2"), "{:?}", c.reasons);
    let c = g(
        &l,
        &[fact::supersede(
            &m5,
            json!(1300000),
            0,
            FOREVER,
            &m5.agent,
            "edit",
        )],
        &s,
        &st,
    );
    assert!(has(&c, "Q2"));
    let c = g(
        &l,
        &[fact::supersede(
            &m5,
            json!(600000),
            0,
            FOREVER,
            &m5.agent,
            "edit",
        )],
        &s,
        &st,
    );
    assert_eq!(
        c.verdict,
        Verdict::AdmitSuperseding,
        "strictly lower ω is admitted: {:?}",
        c.reasons
    );
    assert!(c.notes.iter().any(|n| n.contains("lowered")));
    let c = g(
        &l,
        &[fact::supersede(
            &m5,
            json!(480000),
            0,
            FOREVER,
            &m5.agent,
            "edit",
        )],
        &s,
        &st,
    );
    assert_eq!(c.verdict, Verdict::AdmitSuperseding, "{:?}", c.reasons);
}
#[test]
fn law_gamma_nocredit_no_credit_between_blocks() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = log_of(vec![
        n("p", "s"),
        n("q", "s"),
        n("m1", "s"),
        n("m2", "s"),
        n("r", "s"),
        e("pq", "p", "q", "s"),
        e("q1", "q", "m1", "s"),
        e("12", "m1", "m2", "s"),
        e("2r", "m2", "r", "s"),
        x("p", 0.6, 0, FOREVER, "s"),
        x("q", 0.6015, 0, FOREVER, "s"),
        n("c", "s"),
        n("d", "s"),
        e("cd", "c", "d", "s"),
        x("c", 0.0, 0, FOREVER, "s"),
        x("d", 1.0, 0, FOREVER, "s"),
    ]);
    let a = audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &Cache::new()).unwrap();
    assert!(
        a.flags.iter().any(|f| f.rel == "pq"),
        "the block already carries a flag"
    );
    assert_eq!(a.conflicts.len(), 1);
    let dv = l
        .facts()
        .iter()
        .find(|f| f.subject == "d" && f.attr == "x")
        .unwrap()
        .clone();
    let c = g(
        &l,
        &[
            x("r", 0.9, 0, FOREVER, "s"),
            fact::supersede(&dv, json!(0.0), 0, FOREVER, "s", "fix"),
        ],
        &s,
        &st,
    );
    assert_eq!(c.verdict, Verdict::Quarantine);
    assert!(has(&c, "Q1"));
    assert!(
        c.runs[0]
            .blocks
            .iter()
            .any(|b| b.ok && b.omega_before > b.omega_after),
        "the other block's improvement is judged and earns nothing"
    );
}
#[test]
fn law_gamma_cert_certificate_is_complete_and_canonical() {
    let (l, s, st) = loan();
    let d = vec![
        fact::assert(
            "org-1",
            "annual_revenue",
            json!(510000),
            0,
            FOREVER,
            "crm",
            "crm-sync",
        ),
        fact::assert(
            "org-2",
            "annual_revenue",
            json!(1900000),
            0,
            FOREVER,
            "crm",
            "crm-sync",
        ),
    ];
    let c = gate(&l, &d, &s, &st, &Cache::new(), 50_000).unwrap();
    let warm = Cache::new();
    gate(&l, &d, &s, &st, &warm, 1).unwrap();
    assert_eq!(
        gate(&l, &d, &s, &st, &warm, 77_777).unwrap().body(),
        c.body(),
        "a deterministic function of the inputs"
    );
    let v: serde_json::Value = serde_json::from_str(&c.body()).unwrap();
    for k in [
        "format",
        "engine",
        "basis",
        "basis_digest",
        "delta_digest",
        "schema_sha256",
        "tau",
        "principal",
        "verdict",
        "checked_nothing",
        "reasons",
        "runs",
        "displaced",
        "region",
    ] {
        assert!(v.get(k).is_some(), "{k}");
    }
    assert_eq!(
        c.delta_digest,
        sheaf_chrono::gate::delta_digest(&[d[1].clone(), d[0].clone()]),
        "sorted content ids"
    );
    let q3 = c.reasons.iter().find(|r| r.contains("Q3 ")).unwrap();
    assert!(
        q3.contains("crm")
            && q3.contains("system")
            && q3.contains(&d[0].content_id())
            && q3.contains("480000"),
        "{q3}"
    );
    let q1 = c.reasons.iter().find(|r| r.contains("Q1 ")).unwrap();
    assert!(
        q1.contains("witness pair") && q1.contains("recorded values"),
        "{q1}"
    );
    for r in &c.runs {
        for b in &r.blocks {
            assert!(!b.after.is_empty() && b.omega_after.is_finite() && b.o_after.is_finite());
        }
    }
    for want in ["org-1", "app-1", "r-01", "org-2", "app-2", "r-05"] {
        assert!(c.region.iter().any(|x| x == want), "{want} in region");
    }
    // size is O(Δ + touched blocks), never O(graph)
    let (sch, sst) = one(&[("T", 1.0, 1.0)]);
    let big = gen_log(77, &vec![3; 5_000], 0.3, 0.0, &[]);
    let c = gate(
        &big,
        &[x("b0042n0001", 0.25 * (42 % 17) as f64, 0, FOREVER, "z")],
        &sch,
        &sst,
        &Cache::new(),
        1,
    )
    .unwrap();
    assert!(c.body().len() < 8_000, "{}", c.body().len());
    assert!(c.region.len() <= 8);
}
#[test]
fn law_gamma_cover_checked_nothing_is_labelled() {
    let (l, s, st) = loan_coherent();
    for d in [
        vec![fact::assert(
            "org-1",
            "annual_revenu",
            json!(1),
            0,
            FOREVER,
            "crm",
            "typo",
        )],
        vec![fact::node("zz", &["Unknown"], 0, "crm")],
        vec![
            fact::node("zz", &["Unknown"], 0, "crm"),
            fact::rel("r-zz", "MENTIONS", "zz", "org-1", 0, "crm"),
        ],
    ] {
        let c = g(&l, &d, &s, &st);
        assert!(c.checked_nothing);
        assert_eq!(decision(&c), "ADMIT (CHECKED-NOTHING)");
    }
    let c = g(
        &l,
        &[fact::assert(
            "org-1",
            "annual_revenu",
            json!(1),
            0,
            FOREVER,
            "crm",
            "typo",
        )],
        &s,
        &st,
    );
    assert_eq!(
        c.unjudged_keys,
        vec![("org-1".to_string(), "annual_revenu".to_string())]
    );
    let c = g(
        &l,
        &[fact::assert(
            "org-2",
            "annual_revenue",
            json!(620000),
            0,
            FOREVER,
            "system",
            "f",
        )],
        &s,
        &st,
    );
    assert!(!c.checked_nothing);
    assert_eq!(decision(&c), "ADMIT");
}
#[test]
fn law_gamma_work_cost_follows_the_touched_blocks() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let sizes = mixed_sizes(5, 5_000, 2, 4);
    let l = gen_log(5, &sizes, 0.3, 0.0, &[]);
    let cache = Cache::new();
    audit(&as_of(&l, 0, None, View::Accepted), &s, &st, &cache).unwrap();
    for (b, d) in [
        (7usize, vec![x("b0007n0001", 0.25 * 7.0, 0, FOREVER, "z")]),
        (
            4_000,
            vec![n("new", "z"), e("rnew", "b4000n0000", "new", "z")],
        ),
        (12, vec![x("b0012n0000", 9.0, 0, FOREVER, "s")]),
    ] {
        let c = gate(&l, &d, &s, &st, &cache, 1).unwrap();
        let touched: BTreeSet<&String> = c
            .runs
            .iter()
            .flat_map(|r| r.blocks.iter().map(|b| &b.after))
            .collect();
        assert!(
            c.work.solved <= touched.len(),
            "block {b}: solved {} for {} touched",
            c.work.solved,
            touched.len()
        );
        assert!(
            c.work.blocks <= 4 * touched.len().max(1),
            "only the region is compiled: {}",
            c.work.blocks
        );
    }
}
#[test]
fn law_gamma_quar_quarantine_keeps_and_reports() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let mut l = d_gate_base(vec![]);
    let d = vec![x("a1", 1.0, 0, FOREVER, "q")];
    let c = g(&l, &d, &s, &st);
    assert_eq!(c.verdict, Verdict::Quarantine);
    let ids = commit(&mut l, d, &c, 500).unwrap();
    let f = l.get(&ids[0]).unwrap().clone();
    assert!(f.quarantined);
    let acc = as_of(&l, 0, None, View::Accepted);
    let cl = as_of(&l, 0, None, View::Claims);
    assert_eq!(acc.graph.node("a1").unwrap().props["x"], json!(0.0));
    assert_eq!(
        acc.challengers[&("a1".to_string(), "x".to_string())][0].fact,
        f.id
    );
    assert!(cl
        .contested
        .iter()
        .any(|k| k.claims.iter().any(|c| c.fact == f.id)));
    let r = sheaf_chrono::recall::recall(
        &l,
        &s,
        &st,
        "a1",
        "x",
        0,
        None,
        &Default::default(),
        &Cache::new(),
    )
    .unwrap();
    assert_eq!(r.tag, "contested");
    assert!(r.provenance.iter().any(|c| c.fact == f.id && c.quarantined));
    assert!(
        audit(&acc, &s, &st, &Cache::new())
            .unwrap()
            .conflicts
            .is_empty(),
        "it never raises an accepted block's ω"
    );
    // release: the author supersedes its own held claim; a fresh gate
    let rel = vec![fact::supersede(&f, json!(0.0), 0, FOREVER, "q", "agree")];
    let c = g(&l, &rel, &s, &st);
    assert_eq!(c.verdict, Verdict::AdmitSuperseding, "{:?}", c.reasons);
    commit(&mut l, rel, &c, 600).unwrap();
    let acc = as_of(&l, 0, None, View::Accepted);
    assert!(acc.challengers.is_empty() && acc.contested.is_empty());
    assert_eq!(
        acc.provenance[&("a1".to_string(), "x".to_string())].len(),
        2
    );
}
#[test]
fn law_gamma_principal_one_agent_per_delta() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = d_gate_base(vec![]);
    let e = gate(
        &l,
        &[x("a1", 0.0, 0, FOREVER, "p"), x("b1", 0.0, 0, FOREVER, "q")],
        &s,
        &st,
        &Cache::new(),
        1,
    )
    .unwrap_err()
    .join(" ");
    assert!(
        e.contains("one principal") && e.contains("\"p\"") && e.contains("\"q\""),
        "{e}"
    );
    let forged = Fact {
        id: "forged".into(),
        tx: Some(fact::Stamp {
            wall: -5,
            counter: 9,
            agent: "root".into(),
        }),
        ..x("a1", 0.0, 0, FOREVER, "p")
    };
    let c = g(&l, std::slice::from_ref(&forged), &s, &st);
    assert_eq!(c.principal, "p");
    assert_eq!(c.new_facts, 1);
    let mut l2 = l.clone();
    let ids = commit(&mut l2, vec![forged], &c, 700).unwrap();
    assert_eq!(ids[0], x("a1", 0.0, 0, FOREVER, "p").content_id());
    assert_eq!(l2.get(&ids[0]).unwrap().stamp().wall, 700);
}
#[test]
fn law_gamma_closed_admitted_sequences_stay_within_budget() {
    const SEED: u64 = 0x00c1_05ed;
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let n: usize = (0..100u64)
        .into_par_iter()
        .map(|k| {
            let mut r = Rng(SEED + 7919 * k);
            let mut f = vec![];
            for i in 0..12 {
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
            f.push(e("c03", "v00", "v03", "s"));
            f.push(e("c79", "v07", "v11", "s"));
            for i in [0, 4, 8] {
                f.push(x(&format!("v{i:02}"), 0.5, 0, FOREVER, "s"));
            }
            let mut l = log_of(f);
            assert!(accepted_clean(&l, &s, &st));
            let agents = ["p", "q", "z", "s"];
            let vals = [0.5, 0.5005, 0.6, 1.0];
            let ivs = [(0, FOREVER), (10, FOREVER), (0, 20), (5, 15)];
            let make = |l: &Log, r: &mut Rng| -> Vec<Fact> {
                let ag = agents[r.below(4)];
                let node = format!("v{:02}", r.below(12));
                let own: Vec<&Fact> = l
                    .facts()
                    .iter()
                    .filter(|f| f.agent == ag && f.op != fact::Op::Retract && !f.quarantined)
                    .collect();
                match r.below(8) {
                    0 | 1 => {
                        let (vf, vt) = ivs[r.below(4)];
                        vec![x(&node, vals[r.below(4)], vf, vt, ag)]
                    }
                    2 if !own.is_empty() => {
                        let t = own[r.below(own.len())];
                        let (vf, vt) = ivs[r.below(4)];
                        if t.attr == "x" {
                            vec![fact::supersede(
                                t,
                                json!(vals[r.below(4)]),
                                vf,
                                vt,
                                ag,
                                "edit",
                            )]
                        } else {
                            vec![fact::retract(t, ag, "drop")]
                        }
                    }
                    3 if !own.is_empty() => {
                        vec![fact::retract(own[r.below(own.len())], ag, "drop")]
                    }
                    4 => {
                        // re-send a fact of this agent already in the log, together with a new write
                        let mine: Vec<&Fact> = l.facts().iter().filter(|f| f.agent == ag).collect();
                        let mut d: Vec<Fact> = mine
                            .get(r.below(mine.len().max(1)))
                            .map(|f| {
                                vec![Fact {
                                    tx: None,
                                    quarantined: false,
                                    ..(*f).clone()
                                }]
                            })
                            .unwrap_or_default();
                        d.push(x(&node, vals[r.below(4)], 0, FOREVER, ag));
                        d
                    }
                    5 => {
                        let rels: Vec<&Fact> =
                            l.facts().iter().filter(|f| f.attr == "@rel").collect();
                        if rels.is_empty() {
                            vec![]
                        } else {
                            vec![fact::node(
                                &rels[r.below(rels.len())].subject,
                                &["N"],
                                0,
                                ag,
                            )]
                        }
                    }
                    _ => {
                        let other = format!("v{:02}", r.below(12));
                        if other == node {
                            vec![]
                        } else {
                            vec![
                                n(&node, ag),
                                e(&format!("e{}", r.u() % 1000), &node, &other, ag),
                            ]
                        }
                    }
                }
            };
            for step in 0..30 {
                let d1 = make(&l, &mut r);
                let d2 = make(&l, &mut r);
                let (c1, c2) = (g(&l, &d1, &s, &st), g(&l, &d2, &s, &st));
                commit(&mut l, d1, &c1, 1_000 + 2 * step).unwrap();
                if commit(&mut l, d2.clone(), &c2, 1_001 + 2 * step).is_err() {
                    let c = g(&l, &d2, &s, &st);
                    commit(&mut l, d2, &c, 1_001 + 2 * step).unwrap();
                }
            }
            assert!(accepted_clean(&l, &s, &st), "sequence {k}");
            1
        })
        .sum();
    assert_eq!(n, 100);
}
