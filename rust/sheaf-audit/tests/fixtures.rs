//! Fixture oracles of contracts/memory-audit-v1/CONTRACT.md (C7, C8) and the direct oracles of the global laws:
//! G3 (no false positives), G2' (topic edges under the filled rule, D9/HOLE-1), encode→analyze top ≥ |E|, G4 (unchanged
//! corpus ⇒ no new flags), and the isolated-topic receipt (non-uniqueness is certified, not assumed).
mod common;
use common::*;
use sheaf_audit::*;

#[test]
fn g3_consistent_corpus_has_zero_flags_and_verdict_consistent() {
    init();
    // component 1: two verified sources, an assertive claim on one, a topic both are about (fills to s = 1)
    // component 2: an unverified source with a hedged claim — consistent by L9/L12 (hedged ⇔ unverified)
    let c = corpus(vec![node("v1", Kind::Source, Status::Verified, false), node("v2", Kind::Source, Status::Verified, false),
                        node("c1", Kind::Claim, Status::Claimed, true), node("t", Kind::Topic, Status::Unverified, false),
                        node("u1", Kind::Source, Status::Unverified, false), node("c2", Kind::Claim, Status::Claimed, false)],
                   vec![edge(EdgeType::Related, "v1", "v2"), edge(EdgeType::ClaimOf, "v1", "c1"), edge(EdgeType::About, "v1", "t"), edge(EdgeType::About, "v2", "t"), edge(EdgeType::ClaimOf, "u1", "c2")]);
    let r = audit::run(&c, 1).unwrap();
    assert!(r.audit.flags.is_empty(), "false positives: {:?}", r.audit.flags);
    assert_eq!(r.audit.verdict.kind, verdict::Verdict::Consistent);
    let f = r.audit.fill.as_ref().unwrap();
    assert_eq!(f.unique, Some(true)); assert!((f.values["t"].s - 1.0).abs() < 1e-9);
}

#[test]
fn g2_prime_topic_edges_follow_the_filled_rule_not_the_lattice() {
    init();
    // t1 between verified (1.0) and partly (0.75): fills to 0.875, discord 16·0.125² = 0.25 → NOT flagged although the statuses differ
    // t2 between verified (1.0) and unverified (0.0): fills to 0.5, discord 16·0.5² = 4 → both about edges flagged
    let c = corpus(vec![node("a", Kind::Source, Status::Verified, false), node("b", Kind::Source, Status::Partly, false), node("t1", Kind::Topic, Status::Unverified, false),
                        node("x", Kind::Source, Status::Verified, false), node("y", Kind::Source, Status::Unverified, false), node("t2", Kind::Topic, Status::Unverified, false)],
                   vec![edge(EdgeType::About, "a", "t1"), edge(EdgeType::About, "b", "t1"), edge(EdgeType::About, "x", "t2"), edge(EdgeType::About, "y", "t2")]);
    let r = audit::run(&c, 1).unwrap();
    let f = r.audit.fill.as_ref().unwrap();
    assert!((f.values["t1"].s - 0.875).abs() < 1e-6 && (f.values["t2"].s - 0.5).abs() < 1e-6, "{:?}", f.values);
    let keys: Vec<&String> = r.audit.flags.keys().collect();
    assert_eq!(keys, vec!["about:x->t2", "about:y->t2"], "D9: {:?}", r.audit.flags);
    assert!((r.audit.flags["about:x->t2"] - 4.0).abs() < 1e-6);
}

#[test]
fn top_is_at_least_e_so_every_discordant_edge_is_reported() {
    init();
    // a chain of 14 sources with alternating statuses: 13 edges, all discordant, more than the core's default top = 10
    let ids: Vec<String> = (0..14).map(|i| format!("n{i:02}")).collect();
    let nodes = ids.iter().enumerate().map(|(i, id)| node(id, Kind::Source, if i % 2 == 0 { Status::Verified } else { Status::Refuted }, false)).collect();
    let edges = (0..13).map(|i| edge(EdgeType::Related, &ids[i], &ids[i + 1])).collect();
    let c = corpus(nodes, edges);
    let r = audit::run(&c, 1).unwrap();
    assert_eq!(r.audit.flags.len(), 13, "detect was blind to edges beyond top: {}", r.audit.flags.len());
    assert!(r.audit.flags.values().all(|d| (d - 36.0).abs() < 1e-6));
}

#[test]
fn g4_unchanged_corpus_gives_no_new_flags() {
    init();
    let raw = ingest::load(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../experiments/corpus/sample-wiki"))).unwrap();
    let c = validate::validate(&raw).unwrap();
    let a = audit::run(&c, 1).unwrap();
    let head: record::AuditHead = serde_json::from_str(&serde_json::to_string(&a.audit).unwrap()).unwrap();
    let b = audit::run(&c, 1).unwrap();
    let d = diff::diff(&head, &b.audit).unwrap();
    assert!(d.new.is_empty() && d.resolved.is_empty() && d.changed.is_empty() && d.h0_delta == 0 && d.corpus_changed == Some(false), "{d:?}");
    assert_eq!(emit::exit_code(Some(&d)), 0);
    assert_eq!(a.report_json, b.report_json, "G1: report not byte-identical across runs");
}

#[test]
fn isolated_topic_is_certified_non_unique_and_filled_with_zero() {
    init();
    let c = corpus(vec![node("s", Kind::Source, Status::Verified, false), node("t", Kind::Topic, Status::Unverified, false)], vec![]);
    let r = audit::run(&c, 1).unwrap();
    let f = r.audit.fill.as_ref().expect("fill ran: one topic, one pin");
    assert_eq!(f.unique, Some(false), "an edgeless topic has no unique extension; the core must say so");
    assert_eq!(f.h0_relative, Some(1));
    assert_eq!(f.values["t"].s, 0.0);
    assert!(r.audit.flags.is_empty());
}

#[test]
fn delta6_refuses_a_baseline_under_other_laws() {
    init();
    let c = corpus(vec![node("a", Kind::Source, Status::Verified, false)], vec![]);
    let a = audit::run(&c, 1).unwrap();
    let mut head: record::AuditHead = serde_json::from_str(&serde_json::to_string(&a.audit).unwrap()).unwrap();
    head.rule_hash = Some("0000000000000000deadbeef".into());
    assert!(diff::diff(&head, &a.audit).unwrap_err().contains("Δ6"));
    // v2 without rule_hash and unknown formats are also refused
    head.rule_hash = None;
    assert!(diff::diff(&head, &a.audit).unwrap_err().contains("Δ6"));
    head.format = "sheaf-memory-audit/v99".into();
    assert!(diff::diff(&head, &a.audit).unwrap_err().contains("Δ6"));
}

#[test]
fn cli_exit_codes() {
    let bin = env!("CARGO_BIN_EXE_sheaf-audit");
    let wiki = concat!(env!("CARGO_MANIFEST_DIR"), "/../../experiments/corpus/sample-wiki");
    let tmp = std::env::temp_dir().join(format!("sheaf-audit-test-{}", std::process::id()));
    let run = |args: &[&str]| std::process::Command::new(bin).args(args).output().unwrap();
    let o = run(&["run", wiki, "--out", tmp.join("a").to_str().unwrap(), "--selftest"]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    for f in ["report.json", "audit.json", "flags.csv", "summary.md", "studio.html"] { assert!(tmp.join("a").join(f).exists(), "{f} not written"); }
    assert_eq!(std::fs::read_dir(tmp.join("a")).unwrap().count(), 5, "X2: wrote something beyond the five files");
    // unchanged corpus against its own audit: exit 0
    let o = run(&["run", wiki, "--out", tmp.join("b").to_str().unwrap(), "--baseline", tmp.join("a/audit.json").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read(tmp.join("a/report.json")).unwrap(), std::fs::read(tmp.join("b/report.json")).unwrap(), "G1 across processes");
    // a corpus with a planted new flag against that baseline: exit 2
    let planted = tmp.join("planted"); std::fs::create_dir_all(&planted).unwrap();
    for e in std::fs::read_dir(wiki).unwrap() { let p = e.unwrap().path(); std::fs::copy(&p, planted.join(p.file_name().unwrap())).unwrap(); }
    std::fs::write(planted.join("zz-new-refuted.md"), "---\nid: zz-new-refuted\nkind: source\nstatus: refuted\n---\nContradicts [[hansen-ghrist-2019]].\n").unwrap();
    let o = run(&["run", planted.to_str().unwrap(), "--out", tmp.join("c").to_str().unwrap(), "--baseline", tmp.join("a/audit.json").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    // invalid corpus: exit 3
    let bad = tmp.join("bad"); std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("x.md"), "---\nid: x\nkind: blob\nstatus: maybe\n---\n").unwrap();
    let o = run(&["run", bad.to_str().unwrap(), "--out", tmp.join("d").to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(3)); assert!(String::from_utf8_lossy(&o.stderr).contains("unknown kind"));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn shn003_v1_committed_baseline_is_accepted_and_detects_new_flags() {
    let bin = env!("CARGO_BIN_EXE_sheaf-audit");
    let wiki = concat!(env!("CARGO_MANIFEST_DIR"), "/../../experiments/corpus/sample-wiki");
    let baseline = concat!(env!("CARGO_MANIFEST_DIR"), "/../../experiments/corpus/sample-wiki-baseline/audit.json");
    let tmp = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("shn003_v1_baseline");
    let _ = std::fs::remove_dir_all(&tmp);
    let run = |args: &[&str]| std::process::Command::new(bin).args(args).output().unwrap();

    // Unchanged sample wiki against committed v1 baseline: exit 0 and "diff vs baseline: new 0"
    let o = run(&["run", wiki, "--out", tmp.join("same").to_str().unwrap(), "--baseline", baseline]);
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("diff vs baseline: new 0"), "{stderr}");
    let same_summary = std::fs::read_to_string(tmp.join("same/summary.md")).unwrap();
    assert!(!same_summary.contains("corpus changed: true"), "{same_summary}");
    assert!(same_summary.contains("corpus changed: unknown (v1 baseline)"), "{same_summary}");

    // Planted new flag against committed v1 baseline: exit 2
    let planted = tmp.join("planted");
    std::fs::create_dir_all(&planted).unwrap();
    for e in std::fs::read_dir(wiki).unwrap() {
        let p = e.unwrap().path();
        std::fs::copy(&p, planted.join(p.file_name().unwrap())).unwrap();
    }
    std::fs::write(
        planted.join("zz-new-refuted.md"),
        "---\nid: zz-new-refuted\nkind: source\nstatus: refuted\n---\nContradicts [[hansen-ghrist-2019]].\n",
    )
    .unwrap();
    let o2 = run(&["run", planted.to_str().unwrap(), "--out", tmp.join("new_flag").to_str().unwrap(), "--baseline", baseline]);
    let stderr2 = String::from_utf8_lossy(&o2.stderr);
    assert_eq!(o2.status.code(), Some(2), "{stderr2}");
    assert!(stderr2.contains("diff vs baseline: new 1"), "{stderr2}");

    // Unknown format and v2 missing rule_hash are still refused with exit 3
    let base_val: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(baseline).unwrap()).unwrap();
    for (tag, fmt, rh) in [
        ("v2_no_hash", "sheaf-memory-audit/v2", None),
        ("v2_bad_hash", "sheaf-memory-audit/v2", Some("0000000000000000deadbeef")),
        ("unknown_fmt", "sheaf-memory-audit/v99", None),
    ] {
        let mut obj = base_val.clone();
        obj["format"] = serde_json::json!(fmt);
        if let Some(h) = rh {
            obj["rule_hash"] = serde_json::json!(h);
        }
        let p = tmp.join(format!("{tag}.json"));
        std::fs::write(&p, serde_json::to_string(&obj).unwrap()).unwrap();
        let o3 = run(&["run", wiki, "--out", tmp.join(tag).to_str().unwrap(), "--baseline", p.to_str().unwrap()]);
        assert_eq!(o3.status.code(), Some(3), "{tag}: {}", String::from_utf8_lossy(&o3.stderr));
    }
}
