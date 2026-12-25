//! What the command does with a note that is slightly wrong. A link or a value it cannot read must never read as "fine".
use std::{fs, path::{Path, PathBuf}, process::Command};

const WIKI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../experiments/corpus/sample-wiki");

/// The sample wiki with one edit made to one note; the exit code, what was printed, and the output folder.
fn audit(name: &str, note: &str, from: &str, to: &str) -> (i32, String, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("wiki")).unwrap();
    for e in fs::read_dir(WIKI).unwrap() { let p = e.unwrap().path(); fs::copy(&p, dir.join("wiki").join(p.file_name().unwrap())).unwrap(); }
    let f = dir.join("wiki").join(note);
    let text = fs::read_to_string(&f).unwrap();
    assert!(text.contains(from), "{note} has no {from:?}");
    fs::write(&f, text.replace(from, to)).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_sheaf-audit")).args(["run", dir.join("wiki").to_str().unwrap(), "--out", dir.join("out").to_str().unwrap()]).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8_lossy(&o.stderr).into_owned(), dir.join("out"))
}
fn flags(out: &Path) -> String { fs::read_to_string(out.join("flags.csv")).unwrap() }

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
    assert!(fs::read_to_string(out.join("summary.md")).unwrap().contains("same_slug:") );
}
