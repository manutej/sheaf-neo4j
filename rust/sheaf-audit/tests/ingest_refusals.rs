//! What the command does with a note that is slightly wrong. A link or a value it cannot read must never read as "fine".
use std::{fs, path::{Path, PathBuf}, process::Command};

const WIKI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../experiments/corpus/sample-wiki");
const C8_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/c8");

/// The sample wiki with one edit made to one note; the exit code, what was printed, and the output folder.
fn audit(name: &str, note: &str, from: &str, to: &str) -> (i32, String, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("wiki")).unwrap();
    for e in fs::read_dir(WIKI).unwrap() { let p = e.unwrap().path(); fs::copy(&p, dir.join("wiki").join(p.file_name().unwrap())).unwrap(); }
    let f = dir.join("wiki").join(note);
    let text = fs::read_to_string(&f).unwrap();
    if !from.is_empty() {
        assert!(text.contains(from), "{note} has no {from:?}");
        fs::write(&f, text.replacen(from, to, 1)).unwrap();
    } else {
        fs::write(&f, format!("{to}{text}")).unwrap();
    }
    let o = Command::new(env!("CARGO_BIN_EXE_sheaf-audit")).args(["run", dir.join("wiki").to_str().unwrap(), "--out", dir.join("out").to_str().unwrap()]).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stderr).into_owned(), dir.join("out"))
}

fn audit_path(name: &str, corpus: &Path) -> (i32, String, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    let out = dir.join("out");
    let o = Command::new(env!("CARGO_BIN_EXE_sheaf-audit")).args(["run", corpus.to_str().unwrap(), "--out", out.to_str().unwrap()]).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stderr).into_owned(), out)
}

fn flags(out: &Path) -> String { fs::read_to_string(out.join("flags.csv")).unwrap() }
fn audit_json(out: &Path) -> serde_json::Value { serde_json::from_str(&fs::read_to_string(out.join("audit.json")).unwrap()).unwrap() }

#[test]
fn a_claim_whose_parent_is_misspelt_is_refused() {
    let (code, said, _) = audit("parent", "c3-blog-overclaim.md", "parent: blog-post-sheaf-memory", "parent: blog-post-sheaf-memry");
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("claim_of:blog-post-sheaf-memry->") && said.contains("unknown endpoint"), "{said}");
}

#[test]
fn assertive_true_means_the_same_as_1_and_other_words_are_refused() {
    let (_, _, one) = audit("one", "c3-blog-overclaim.md", "assertive: 1", "assertive: 1");
    assert!(flags(&one).contains("claim_of:blog-post-sheaf-memory->"), "the sample overclaim is flagged");
    for word in ["true", "True"] {
        let (code, said, out) = audit(word, "c3-blog-overclaim.md", "assertive: 1", &format!("assertive: {word}"));
        assert_eq!(code, 0, "{said}");
        assert_eq!(flags(&out), flags(&one));
    }
    let (code, said, _) = audit("yes", "c3-blog-overclaim.md", "assertive: 1", "assertive: yes");
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("assertive must be"), "{said}");
}

#[test]
fn a_wikilink_to_nowhere_is_counted_aloud() {
    let (code, said, out) = audit("link", "c3-blog-overclaim.md", "assertive: 1", "assertive: 1\nsame_slug: [no-such-note]");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("1 link(s) point nowhere"), "{said}");
    assert!(fs::read_to_string(out.join("summary.md")).unwrap().contains("same_slug:"));
}

// ---- SHN-001: five C8 JSON refusal fixtures and JSON assertive forms ----
#[test]
fn c8_five_json_fixtures_are_refused_with_item_named() {
    let cases: [(&str, &[&str]); 5] = [
        ("01_unknown_status.json", &["s1", "unknown status", "maybe"]),
        ("02_unknown_kind.json", &["n1", "unknown kind", "note"]),
        ("03_unknown_endpoint.json", &["related:s1->ghost", "unknown endpoint"]),
        ("04_self_loop.json", &["related:s1->s1", "self-loop"]),
        ("05_duplicate_edge.json", &["related:s1->s2", "duplicate"]),
    ];
    for (fname, needles) in cases {
        let (code, said, _) = audit_path(&format!("c8_{fname}"), &Path::new(C8_DIR).join(fname));
        assert_eq!(code, 3, "{fname}: expected exit 3, got {code}: {said}");
        for needle in needles {
            assert!(said.contains(needle), "{fname}: missing {needle:?} in {said:?}");
        }
    }
}

#[test]
fn json_assertive_accepts_booleans_and_0_1_and_refuses_others() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("json_assertive");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let run_val = |tag: &str, raw_val: &str| {
        let p = dir.join(format!("{tag}.json"));
        let body = format!(
            r#"{{"nodes":[{{"id":"s1","kind":"source","status":"claimed"}},{{"id":"c1","kind":"claim","status":"claimed","assertive":{raw_val}}}],"edges":[{{"u":"s1","v":"c1","type":"claim_of"}}]}}"#
        );
        fs::write(&p, body).unwrap();
        audit_path(&format!("json_assertive_{tag}"), &p)
    };
    let (c1, s1, o1) = run_val("one", "1");
    let (ct, st, ot) = run_val("true", "true");
    let (c0, s0, o0) = run_val("zero", "0");
    let (cf, sf, of) = run_val("false", "false");
    assert_eq!((c1, ct, c0, cf), (0, 0, 0, 0), "{s1} | {st} | {s0} | {sf}");
    assert_eq!(flags(&ot), flags(&o1));
    assert_eq!(flags(&of), flags(&o0));
    assert_ne!(flags(&o0), flags(&o1), "assertive=0 and assertive=1 must produce distinct flags");
    for (tag, bad) in [("two", "2"), ("seven", "7"), ("neg", "-1"), ("half", "0.5"), ("str1", "\"1\""), ("strtrue", "\"true\""), ("null", "null"), ("arr", "[1]")] {
        let (code, said, _) = run_val(tag, bad);
        assert_eq!(code, 3, "assertive={bad}: expected exit 3, got {code}: {said}");
    }
}

// ---- SHN-002: six Markdown note cases ----
#[test]
fn shn002_six_markdown_cases() {
    // 1. BOM preserved
    let (_, _, base) = audit("shn002_base", "c3-blog-overclaim.md", "assertive: 1", "assertive: 1");
    let (c_bom, s_bom, o_bom) = audit("shn002_bom", "c3-blog-overclaim.md", "", "\u{feff}");
    assert_eq!(c_bom, 0, "{s_bom}");
    assert_eq!(flags(&o_bom), flags(&base));
    assert_eq!(audit_json(&o_bom)["ingest_errors"], serde_json::json!([]));

    // 2. Claim self-parent refused
    let (c_sp, s_sp, _) = audit("shn002_self_parent", "c3-blog-overclaim.md", "parent: blog-post-sheaf-memory", "parent: c3-blog-overclaim");
    assert_eq!(c_sp, 3, "{s_sp}");
    assert!(s_sp.contains("claim_of:c3-blog-overclaim->c3-blog-overclaim") && s_sp.contains("self-loop"), "{s_sp}");

    // 3. Claim without parent named
    let (c_np, s_np, o_np) = audit("shn002_no_parent", "c3-blog-overclaim.md", "parent: blog-post-sheaf-memory\n", "");
    assert_eq!(c_np, 0, "{s_np}");
    assert_eq!(audit_json(&o_np)["ingest_errors"], serde_json::json!(["claim without parent: c3-blog-overclaim"]));
    assert!(fs::read_to_string(o_np.join("summary.md")).unwrap().contains("claim without parent: c3-blog-overclaim"));

    // 4. Parent on non-claim (or note lacking kind: claim) named
    let (c_nc, s_nc, o_nc) = audit("shn002_non_claim_parent", "c3-blog-overclaim.md", "kind: claim\nstatus: claimed\nparent: blog-post-sheaf-memory", "status: claimed\nparent: ghost-source");
    assert_eq!(c_nc, 0, "{s_nc}");
    assert_eq!(audit_json(&o_nc)["ingest_errors"], serde_json::json!(["parent on non-claim source:c3-blog-overclaim->ghost-source"]));

    // 5. Blank wikilink [[ ]] named
    let (c_bl, s_bl, o_bl) = audit("shn002_blank_link", "cellular-sheaves.md", "Topic.", "Topic with [[ ]] link.");
    assert_eq!(c_bl, 0, "{s_bl}");
    assert_eq!(audit_json(&o_bl)["ingest_errors"], serde_json::json!(["blank wikilink in cellular-sheaves"]));

    // 6. Unclosed wikilink [[... named and not turned into edge
    let (c_uc, s_uc, o_uc) = audit("shn002_unclosed_link", "blog-post-sheaf-memory-mirror.md", "status never checked.", "status never checked. See [[hansen-ghrist-2019");
    assert_eq!(c_uc, 0, "{s_uc}");
    assert_eq!(audit_json(&o_uc)["ingest_errors"], serde_json::json!(["unclosed wikilink in blog-post-sheaf-memory-mirror: [[hansen-ghrist-2019"]));
    assert!(!flags(&o_uc).contains("related:blog-post-sheaf-memory-mirror->hansen-ghrist-2019"));

    // Self-wikilink is not miscounted as "point nowhere"
    let (c_sl, s_sl, o_sl) = audit("shn002_self_link", "blog-post-sheaf-memory.md", "Related to [[hansen-ghrist-2019]].", "Related to [[hansen-ghrist-2019]] and [[blog-post-sheaf-memory]].");
    assert_eq!(c_sl, 0, "{s_sl}");
    assert_eq!(audit_json(&o_sl)["ingest_errors"], serde_json::json!(["self-link related:blog-post-sheaf-memory"]));
    assert!(!s_sl.contains("point nowhere"), "{s_sl}");
    assert!(s_sl.contains("1 note/link issue(s)"), "{s_sl}");
}

// ---- Review parity follow-up: 7 edge cases ----
#[test]
fn parity_gap1_blank_quoted_list_items_in_front_matter() {
    for (tag, val) in [("single", "['']"), ("double", r#"[""]"#), ("space", "[' ']")] {
        let (code, said, out) = audit(&format!("gap1_parent_{tag}"), "c3-blog-overclaim.md", "parent: blog-post-sheaf-memory", &format!("parent: {val}"));
        assert_eq!(code, 0, "{tag}: {said}");
        assert_eq!(audit_json(&out)["ingest_errors"], serde_json::json!(["claim without parent: c3-blog-overclaim"]));
    }
    let (c_ab, s_ab, o_ab) = audit("gap1_about", "c3-blog-overclaim.md", "about: [cellular-sheaves]", "about: ['']");
    assert_eq!(c_ab, 0, "{s_ab}");
    assert_eq!(audit_json(&o_ab)["ingest_errors"], serde_json::json!([]));

    let (c_ss, s_ss, o_ss) = audit("gap1_same_slug", "c3-blog-overclaim.md", "assertive: 1", "assertive: 1\nsame_slug: ['']");
    assert_eq!(c_ss, 0, "{s_ss}");
    assert_eq!(audit_json(&o_ss)["ingest_errors"], serde_json::json!([]));
}

#[test]
fn parity_gaps2_to_4_list_valued_scalar_front_matter_refused() {
    let cases = [
        ("gap2_kind", "kind: claim", "kind: [claim]", "kind"),
        ("gap3_status", "status: claimed", "status: [claimed]", "status"),
        ("gap4_id", "id: c3-blog-overclaim", "id: [c3-blog-overclaim]", "id"),
    ];
    for (tag, from, to, field) in cases {
        let (code, said, _) = audit(tag, "c3-blog-overclaim.md", from, to);
        assert_eq!(code, 3, "{tag}: expected exit 3, got {code}: {said}");
        assert!(said.contains("c3-blog-overclaim") && said.contains(field), "{tag}: {said}");
    }
}

#[test]
fn parity_gaps5_to_7_json_ingest_errors_array_objects_and_duplicate_keys() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("parity_gaps_5_7");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let run_raw = |tag: &str, raw: &str| {
        let p = dir.join(format!("{tag}.json"));
        fs::write(&p, raw).unwrap();
        audit_path(&format!("parity_gaps_5_7_{tag}"), &p)
    };

    // Gap 5: ingest_errors null / non-list
    for (tag, raw) in [
        ("ie_null", r#"{"nodes":[{"id":"s1","kind":"source","status":"verified"}],"edges":[],"ingest_errors":null}"#),
        ("ie_str", r#"{"nodes":[{"id":"s1","kind":"source","status":"verified"}],"edges":[],"ingest_errors":"bad"}"#),
        ("ie_int_elem", r#"{"nodes":[{"id":"s1","kind":"source","status":"verified"}],"edges":[],"ingest_errors":[123]}"#),
    ] {
        let (code, said, _) = run_raw(tag, raw);
        assert_eq!(code, 3, "{tag}: {said}");
    }

    // Gap 6: JSON node / edge / corpus written as array
    for (tag, raw) in [
        ("node_arr", r#"{"nodes":[["s1","source","verified",0]],"edges":[]}"#),
        ("edge_arr", r#"{"nodes":[{"id":"s1","kind":"source","status":"verified"},{"id":"s2","kind":"source","status":"verified"}],"edges":[["s1","s2","related"]]}"#),
        ("corpus_arr", r#"[[], []]"#),
    ] {
        let (code, said, _) = run_raw(tag, raw);
        assert_eq!(code, 3, "{tag}: expected exit 3, got {code}: {said}");
    }

    // Gap 7: repeated JSON keys (known and unknown)
    for (tag, raw) in [
        ("dup_id", r#"{"nodes":[{"id":"s1","id":"s2","kind":"source","status":"verified"}],"edges":[]}"#),
        ("dup_extra", r#"{"nodes":[{"id":"s1","kind":"source","status":"verified","x":1,"x":2}],"edges":[]}"#),
    ] {
        let (code, said, _) = run_raw(tag, raw);
        assert_eq!(code, 3, "{tag}: expected exit 3, got {code}: {said}");
        assert!(said.contains("duplicate key"), "{tag}: {said}");
    }
}

// ---- SHN-003: explicit tests for F01 and F06 ----
#[test]
fn shn003_f01_assertive_false_means_the_same_as_0_and_differs_from_1() {
    let (c1, s1, one) = audit("shn003_f01_one", "c3-blog-overclaim.md", "assertive: 1", "assertive: 1");
    let (c0, s0, zero) = audit("shn003_f01_zero", "c3-blog-overclaim.md", "assertive: 1", "assertive: 0");
    assert_eq!((c1, c0), (0, 0), "{s1} | {s0}");
    assert_ne!(flags(&zero), flags(&one), "assertive: 0 and assertive: 1 must produce different flags");
    for word in ["false", "False"] {
        let (code, said, out) = audit(&format!("shn003_f01_{word}"), "c3-blog-overclaim.md", "assertive: 1", &format!("assertive: {word}"));
        assert_eq!(code, 0, "{word}: {said}");
        assert_eq!(flags(&out), flags(&zero), "{word} must match assertive: 0");
        assert_ne!(flags(&out), flags(&one), "{word} must differ from assertive: 1");
    }
}

#[test]
fn shn003_f06_summary_md_lists_ingest_errors() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shn003_f06_summary");
    let _ = fs::remove_dir_all(&dir);
    let wiki = dir.join("wiki");
    let out = dir.join("out");
    fs::create_dir_all(&wiki).unwrap();
    for e in fs::read_dir(WIKI).unwrap() {
        let p = e.unwrap().path();
        fs::copy(&p, wiki.join(p.file_name().unwrap())).unwrap();
    }
    let claim_p = wiki.join("c3-blog-overclaim.md");
    let claim_t = fs::read_to_string(&claim_p).unwrap()
        .replacen("parent: blog-post-sheaf-memory\n", "", 1)
        .replacen("assertive: 1", "assertive: 1\nsame_slug: [no-such-note]", 1);
    fs::write(&claim_p, claim_t).unwrap();
    let src_p = wiki.join("blog-post-sheaf-memory.md");
    let src_t = fs::read_to_string(&src_p).unwrap()
        .replacen("Related to [[hansen-ghrist-2019]].", "Related to [[hansen-ghrist-2019]] and [[blog-post-sheaf-memory]].", 1);
    fs::write(&src_p, src_t).unwrap();

    let o = Command::new(env!("CARGO_BIN_EXE_sheaf-audit"))
        .args(["run", wiki.to_str().unwrap(), "--out", out.to_str().unwrap()])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{said}");
    let summary = fs::read_to_string(out.join("summary.md")).unwrap();
    assert!(summary.contains("## Ingest errors (3)"), "{summary}");
    assert!(summary.contains("- claim without parent: c3-blog-overclaim"), "{summary}");
    assert!(summary.contains("- dangling link same_slug:c3-blog-overclaim->no-such-note"), "{summary}");
    assert!(summary.contains("- self-link related:blog-post-sheaf-memory"), "{summary}");
}
