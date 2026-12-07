//! Lane C laws (neo4j/v2/lanes/C.spec.json): the sheaf-neo4j plugin is a typed contract.
//! Docs skills cite only atoms that exist; CLI skills use only USAGE verbs and flags;
//! the research mirror is byte-identical; every skill is well-formed and self-contained.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const MAIN_RS: &str = include_str!("../src/main.rs");
const NEO4J_SKILLS: [&str; 4] = [
    "neo4j-cypher",
    "neo4j-gds",
    "neo4j-genai-agents",
    "neo4j-platform-ext",
];
const CLI_SKILLS: [&str; 3] = ["sheaf-audit-gate", "sheaf-ingest", "sheaf-overlay"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn plugin() -> PathBuf {
    repo().join("neo4j/plugin/sheaf-neo4j")
}
fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("cannot read {}: {e}", p.display()))
}
fn skill_dirs() -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = fs::read_dir(plugin().join("skills"))
        .expect("skills/ exists")
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), p))
        .collect();
    v.sort();
    v
}

/// id → verified ("V" or anything else; missing/null reads as "").
fn atoms() -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    let dir = plugin().join("references/research");
    for e in fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if !p.to_string_lossy().ends_with(".atoms.jsonl") {
            continue;
        }
        for (i, l) in read(&p).lines().enumerate() {
            if l.trim().is_empty() {
                continue;
            }
            let v: serde_json::Value = serde_json::from_str(l)
                .unwrap_or_else(|e| panic!("{} line {}: {e}", p.display(), i + 1));
            let id = v["id"].as_str().expect("atom has id").to_string();
            assert!(
                v["url"].as_str().is_some_and(|u| u.starts_with("http")),
                "atom {id} has no url"
            );
            let ver = v["verified"].as_str().unwrap_or("").to_string();
            assert!(
                m.insert(id.clone(), ver).is_none(),
                "duplicate atom id {id}"
            );
        }
    }
    assert!(
        m.len() >= 400,
        "expected the full research mirror, found {} atoms",
        m.len()
    );
    m
}

/// All `atom:<id>` tokens on a line.
fn cited(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = line;
    while let Some(i) = rest.find("atom:") {
        let tail = &rest[i + 5..];
        let id: String = tail
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        let id = id.trim_end_matches('.').to_string();
        if !id.is_empty() && !id.starts_with('<') {
            out.push(id);
        }
        rest = tail;
    }
    out
}

#[test]
fn law_c_citations_resolve() {
    let atoms = atoms();
    for (name, dir) in skill_dirs() {
        let text = read(&dir.join("SKILL.md"));
        let mut distinct = BTreeSet::new();
        for (n, line) in text.lines().enumerate() {
            for id in cited(line) {
                let ver = atoms
                    .get(&id)
                    .unwrap_or_else(|| panic!("{name}:{}: atom:{id} not in research", n + 1));
                if ver != "V" {
                    assert!(
                        line.to_lowercase().contains("unverified"),
                        "{name}:{}: atom:{id} has verified={ver:?} but the line does not say unverified",
                        n + 1
                    );
                }
                distinct.insert(id);
            }
        }
        if NEO4J_SKILLS.contains(&name.as_str()) {
            assert!(
                distinct.len() >= 3,
                "{name} cites {} atoms (< 3)",
                distinct.len()
            );
        }
    }
}

/// USAGE verb (with `ingest` sub-verb) → allowed flags, parsed from main.rs.
fn usage() -> BTreeMap<String, BTreeSet<String>> {
    let start = MAIN_RS.find("const USAGE: &str = \"").expect("USAGE const") + 21;
    let body = &MAIN_RS[start..];
    let body = &body[..body.find("\";").expect("USAGE end")];
    let mut m: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for l in body.lines() {
        // command lines are indented exactly two spaces; continuation lines are indented more
        if !l.starts_with("  ") || l[2..].starts_with(' ') {
            continue;
        }
        let toks: Vec<&str> = l.split_whitespace().collect();
        let verb = if toks[0] == "ingest" {
            format!("ingest {}", toks[1])
        } else {
            toks[0].to_string()
        };
        let flags = toks
            .iter()
            .map(|t| t.trim_matches(|c| matches!(c, '[' | ']' | '|' | '(' | ')')))
            .filter(|t| t.starts_with("--"))
            .map(str::to_string)
            .collect();
        m.insert(verb, flags);
    }
    for v in [
        "import",
        "audit",
        "gate",
        "commit",
        "recall",
        "overlay",
        "ingest table",
        "ingest triples",
    ] {
        assert!(m.contains_key(v), "USAGE lacks verb {v}");
    }
    m
}

#[test]
fn law_c_cli_matches_usage() {
    let usage = usage();
    // references/cli.md carries the USAGE block verbatim
    let start = MAIN_RS.find("const USAGE: &str = \"").unwrap() + 21;
    let body = &MAIN_RS[start..];
    let body = &body[..body.find("\";").unwrap()];
    assert!(
        read(&plugin().join("references/cli.md")).contains(body),
        "cli.md USAGE is not verbatim"
    );
    let mut total = 0;
    for (name, dir) in skill_dirs() {
        let text = read(&dir.join("SKILL.md"));
        let (mut fenced, mut here) = (false, 0);
        for (n, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            let t = line.trim();
            if !fenced || !t.starts_with("sheaf-chrono ") {
                continue;
            }
            let toks: Vec<&str> = t.split_whitespace().collect();
            let verb = if toks.get(1) == Some(&"ingest") {
                format!("ingest {}", toks.get(2).copied().unwrap_or(""))
            } else {
                toks.get(1).copied().unwrap_or("").to_string()
            };
            let allowed = usage
                .get(&verb)
                .unwrap_or_else(|| panic!("{name}:{}: verb {verb:?} not in USAGE", n + 1));
            for f in toks.iter().filter(|x| x.starts_with("--")) {
                assert!(
                    allowed.contains(*f),
                    "{name}:{}: flag {f} not in USAGE for {verb}",
                    n + 1
                );
            }
            here += 1;
        }
        assert!(!fenced, "{name}: unclosed code fence");
        if CLI_SKILLS.contains(&name.as_str()) {
            assert!(here >= 1, "{name} documents no sheaf-chrono command");
        }
        total += here;
    }
    assert!(total >= 10, "only {total} commands checked");
}

fn sha(p: &Path) -> String {
    let b = fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    Sha256::digest(&b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}
fn names(d: &Path) -> BTreeSet<String> {
    fs::read_dir(d)
        .unwrap_or_else(|e| panic!("{}: {e}", d.display()))
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn law_c_atoms_mirror_research() {
    let src = repo().join("neo4j/RESEARCH");
    let dst = plugin().join("references/research");
    let (a, b) = (names(&src), names(&dst));
    assert_eq!(a, b, "mirror file set differs from RESEARCH");
    assert!(
        a.len() >= 12,
        "expected 6 atom files + 6 notes, found {}",
        a.len()
    );
    for f in &a {
        assert_eq!(
            sha(&src.join(f)),
            sha(&dst.join(f)),
            "{f} is not byte-identical"
        );
    }
}

#[test]
fn law_c_skill_wellformed() {
    let manifest: serde_json::Value =
        serde_json::from_str(&read(&plugin().join(".claude-plugin/plugin.json")))
            .expect("manifest is JSON");
    assert_eq!(manifest["name"], "sheaf-neo4j");
    let dirs = skill_dirs();
    let got: BTreeSet<&str> = dirs.iter().map(|(n, _)| n.as_str()).collect();
    let want: BTreeSet<&str> = NEO4J_SKILLS
        .iter()
        .chain(CLI_SKILLS.iter())
        .copied()
        .collect();
    assert_eq!(got, want, "skill set");
    for (name, dir) in &dirs {
        let text = read(&dir.join("SKILL.md"));
        let mut it = text.lines();
        assert_eq!(it.next(), Some("---"), "{name}: no frontmatter");
        let front: Vec<&str> = it.by_ref().take_while(|l| *l != "---").collect();
        let field = |k: &str| {
            front
                .iter()
                .find_map(|l| {
                    l.strip_prefix(&format!("{k}:"))
                        .map(|v| v.trim().to_string())
                })
                .unwrap_or_else(|| panic!("{name}: frontmatter lacks {k}"))
        };
        assert_eq!(field("name"), *name, "name != dir");
        let d = field("description");
        assert!(
            d.contains("Use when"),
            "{name}: description does not say when to use it"
        );
        let body: Vec<&str> = it.collect();
        assert!(
            body.len() <= 85,
            "{name}: body is {} lines (> ~80)",
            body.len()
        );
        assert!(
            body.iter().any(|l| l.trim() == "## Refusal"),
            "{name}: no Refusal section"
        );
    }
    for f in ["META-PROMPT.md", "CRAFT.md", "REVIEW.md"] {
        assert!(
            plugin().join("method").join(f).is_file(),
            "method/{f} missing"
        );
    }
    for f in ["ATOMS-INDEX.md", "cli.md"] {
        assert!(
            plugin().join("references").join(f).is_file(),
            "references/{f} missing"
        );
    }
}

#[test]
fn law_c_plugin_self_contained() {
    // C: the plugin's own text (everything except the byte-identical research mirror) names no outside path
    let own = [
        plugin().join(".claude-plugin/plugin.json"),
        plugin().join("references/ATOMS-INDEX.md"),
        plugin().join("references/cli.md"),
        plugin().join("method/META-PROMPT.md"),
        plugin().join("method/CRAFT.md"),
    ];
    for p in &own {
        let t = read(p);
        for bad in [
            "../",
            "/home/",
            "neo4j/RESEARCH",
            "neo4j/fixtures",
            "rust/sheaf",
        ] {
            assert!(
                !t.contains(bad),
                "{}: references outside the plugin ({bad})",
                p.display()
            );
        }
    }
    // ...and every skill names only paths inside the plugin
    for (name, dir) in skill_dirs() {
        let text = read(&dir.join("SKILL.md"));
        for bad in [
            "../",
            "/home/",
            "neo4j/RESEARCH",
            "neo4j/fixtures",
            "rust/sheaf",
        ] {
            assert!(
                !text.contains(bad),
                "{name}: references outside the plugin ({bad})"
            );
        }
    }
}
