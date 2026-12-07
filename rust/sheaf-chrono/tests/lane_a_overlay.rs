//! Lane A laws (neo4j/v2/lanes/LANES.md §2): the overlay bundle is faithful to as_of + audit, every mark carries
//! provenance, the Cypher writeback is namespaced and idempotent, the slider is total over the breakpoints.
mod common;
use common::fixture;
use sheaf_chrono::audit;
use sheaf_chrono::engine::Cache;
use sheaf_chrono::fact::{Fact, Log};
use sheaf_chrono::overlay::{self, Overlay};
use sheaf_chrono::view::{self, as_of, View};
use sheaf_graph::schema::{load, Schema};

/// The loan demo, through the CLI: import graph.jsonl, commit delta-bad as agent-x (quarantined), commit delta-fix.
fn loan() -> (Log, Schema, String) {
    let st = fixture("schema.json");
    let s = load(&st).expect("loan schema loads");
    let dir = std::env::temp_dir().join(format!(
        "lane-a-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let fx = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../neo4j/fixtures/loan");
    let f = |n: &str| fx.join(n).to_string_lossy().into_owned();
    let log_p = dir.join("log.jsonl").to_string_lossy().into_owned();
    let _ = std::fs::remove_file(&log_p);
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_sheaf-chrono"))
            .args(args)
            .output()
            .expect("sheaf-chrono runs")
            .status
            .code()
    };
    assert_eq!(
        run(&[
            "import",
            &f("graph.jsonl"),
            "--agent",
            "system",
            "--wall",
            "100",
            "--vf",
            "0",
            "--out",
            &log_p
        ]),
        Some(0)
    );
    assert_eq!(
        run(&[
            "commit",
            &log_p,
            &f("delta-bad.jsonl"),
            &f("schema.json"),
            "--agent",
            "agent-x",
            "--wall",
            "200"
        ]),
        Some(2)
    );
    assert_eq!(
        run(&[
            "commit",
            &log_p,
            &f("delta-fix.jsonl"),
            &f("schema.json"),
            "--agent",
            "system",
            "--wall",
            "300"
        ]),
        Some(0)
    );
    let facts: Vec<Fact> = std::fs::read_to_string(&log_p)
        .expect("log")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("fact line"))
        .collect();
    (Log::from_facts(facts).expect("log replays"), s, st)
}

fn sweep() -> (Log, Overlay) {
    let (log, s, st) = loan();
    let o = overlay::build(&log, &s, &st, &overlay::sweep_instants(&log)).expect("overlay builds");
    (log, o)
}

#[test]
fn law_a_overlay_faithful() {
    let (log, s, st) = loan();
    let (_, o) = sweep();
    assert!(!o.frames.is_empty());
    assert!(
        log.facts().iter().any(|f| f.quarantined),
        "delta-bad must be quarantined in the demo log"
    );
    let cache = Cache::new();
    for fr in &o.frames {
        let snap = as_of(&log, fr.v, log.head(), View::Accepted);
        let a = audit::audit(&snap, &s, &st, &cache).expect("audit");
        assert_eq!(
            fr.audit.body(),
            a.body(),
            "frame {} audit is embedded verbatim",
            fr.v
        );
        let ids: Vec<&str> = snap.graph.nodes.iter().map(|n| n.id.as_str()).collect();
        let rids: Vec<&str> = snap.graph.rels.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(fr.graph.nodes.len(), ids.len());
        assert_eq!(fr.graph.rels.len(), rids.len());
        for n in &fr.graph.nodes {
            assert!(
                ids.contains(&n["id"].as_str().unwrap_or("")),
                "node {n} not in as_of"
            );
        }
        for r in &fr.graph.rels {
            assert!(
                rids.contains(&r["id"].as_str().unwrap_or("")),
                "rel {r} not in as_of"
            );
        }
    }
    // quarantined claims are never dropped
    let q = log.facts().iter().filter(|f| f.quarantined).count();
    assert_eq!(o.claims.iter().filter(|c| c.claim.quarantined).count(), q);
    // the bundle is a deterministic function of (log, schema, instants)
    assert_eq!(o.body(), sweep().1.body());
}

#[test]
fn law_a_marks_have_provenance() {
    let (log, o) = sweep();
    let ok = |id: &str| {
        log.get(id)
            .is_some_and(|f| !f.agent.is_empty() && !f.source.is_empty())
    };
    let mut marks = 0;
    for fr in &o.frames {
        for c in &fr.audit.conflicts {
            assert!(
                c.witness.is_some(),
                "conflict {} names its witness pair",
                c.block
            );
            assert!(
                c.claims.iter().any(|x| ok(&x.fact)),
                "conflict {} resolves to a fact",
                c.block
            );
            marks += 1;
        }
        for c in &fr.audit.contested {
            assert!(
                c.claims.iter().all(|x| ok(&x.fact)),
                "contest {}.{}",
                c.subject,
                c.attr
            );
            marks += 1;
        }
        for f in &fr.audit.fills {
            let key = (f.node.clone(), f.prop.clone());
            let snap = as_of(&log, fr.v, log.head(), View::Accepted);
            // a fill is grounded on the block's recorded facts: some fact of its node in the log
            assert!(
                snap.provenance
                    .get(&key)
                    .is_some_and(|p| p.iter().all(|i| ok(i)))
                    || log.facts().iter().any(|x| x.subject == f.node && ok(&x.id)),
                "fill {} resolves to a fact",
                f.coord
            );
            marks += 1;
        }
    }
    for c in &o.claims {
        assert!(
            ok(&c.claim.fact),
            "claim {} resolves with agent and source",
            c.claim.fact
        );
        assert!(c.claim.quarantined || c.contested);
        marks += 1;
    }
    assert!(marks > 0, "the loan demo has marks");
}

#[test]
fn law_a_cypher_namespaced_idempotent() {
    let (_, mut o) = sweep();
    let v = *o.instants.last().expect("an instant");
    let c = overlay::cypher(&o, v, "run-1").expect("cypher");
    assert_eq!(
        c,
        overlay::cypher(&o, v, "run-1").expect("cypher"),
        "deterministic"
    );
    for line in c.lines().filter(|l| !l.starts_with("//")) {
        assert!(!line.contains("CREATE"), "no CREATE: {line}");
        for (i, _) in line.match_indices(":`") {
            let rest = &line[i + 2..];
            assert!(
                rest.starts_with("Sheaf") || rest.starts_with("SHEAF_"),
                "label/type outside Sheaf*: {line}"
            );
        }
        for (i, _) in line.match_indices("n.").chain(line.match_indices("SET n")) {
            let rest = &line[i..];
            if let Some(p) = rest.strip_prefix("n.") {
                if !p.starts_with("sg_id") {
                    assert!(
                        p.starts_with("sheaf_"),
                        "domain prop outside sheaf_*: {line}"
                    );
                }
            }
        }
    }
    assert!(c
        .lines()
        .find(|l| !l.starts_with("//") && !l.is_empty())
        .is_some_and(|l| l.contains("DETACH DELETE")));
    // a hostile id round-trips through lit_str: it never appears raw
    let hostile = "x`y\"z\nMATCH (n) DETACH DELETE n //";
    if let Some(cl) = o.claims.first_mut() {
        cl.subject = hostile.into();
        cl.vf = v;
    }
    let c2 = overlay::cypher(&o, v, hostile).expect("cypher");
    assert!(!c2.contains(hostile), "raw hostile text spliced");
    assert!(c2.contains(&sheaf_graph::cypher::lit_str(hostile)));
    let back: String =
        serde_json::from_str(&sheaf_graph::cypher::lit_str(hostile)).expect("literal parses");
    assert_eq!(back, hostile);
    assert!(
        overlay::cypher(&o, i64::MIN, "r").is_err(),
        "unknown instant is refused"
    );
}

#[test]
fn law_a_slider_total() {
    let (log, o) = sweep();
    let mut b = view::breakpoints(log.facts().iter());
    b.truncate(overlay::SWEEP_CAP);
    assert_eq!(o.instants, b);
    assert!(
        o.instants.windows(2).all(|w| w[0] < w[1]),
        "sorted, deduplicated"
    );
    assert_eq!(o.frames.len(), o.instants.len());
    assert!(o.frames.iter().zip(&o.instants).all(|(f, v)| f.v == *v));
    let h = overlay::html(&o).expect("html");
    assert!(!h.contains(overlay::MARKER) && !h.contains("cdn") && !h.contains("<script src"));
}
