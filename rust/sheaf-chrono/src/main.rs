//! Imperative shell. Exit: 0 ok/coherent/ADMIT · 2 conflicts/contested/QUARANTINE/spec violations · 3 invalid input · 1 usage.
use sheaf_chrono::{
    audit,
    engine::Cache,
    fact::{Fact, Log},
    gate, recall, spec, view,
};

const USAGE: &str = "sheaf-chrono — bitemporal, parallel memory core
  import  <graph.jsonl> --agent A --wall W --vf V --out log.jsonl     snapshot → attributed facts (new log)
  audit   <log.jsonl> <schema.json> --v V [--view all]              audit the as-of view at valid instant V (latest tx)
  gate    <log.jsonl> <delta.jsonl> <schema.json> --wall W [--agent A --vf V] [--out cert.json]
  commit  <log.jsonl> <delta.jsonl> <schema.json> --wall W [--agent A --vf V]   gate + CAS append under a lock file
          a delta is fact lines, or graph lines (Neo4j export / CDC: type node or relationship) attributed to --agent
  recall  <log.jsonl> <schema.json> <subject> <attr> --v V
  overlay <log.jsonl> <schema.json> [--v V | --sweep] --out overlay.json [--cypher out.cypher] [--html out.html]
  ingest  table   <data.csv|data.json> <mapping.json> <schema.json> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]
  ingest  triples <triples.jsonl> <mapping.json> <schema.json> --doc <text> --agent A --vf V --out delta.jsonl [--rejects r.jsonl]
  spec-check <spec.json> <ledger.jsonl> <tests-dir> <sheaf-core-dir>";

/// Print a lane module's result and exit with its code.
fn finish(r: Result<(i32, String), (i32, String)>) -> ! {
    match r {
        Ok((c, out)) => {
            print!("{out}");
            std::process::exit(c)
        }
        Err((c, err)) => die(c, &err),
    }
}

fn die(c: i32, m: &str) -> ! {
    eprintln!("{m}");
    std::process::exit(c)
}
fn read(p: &str) -> String {
    std::fs::read_to_string(p).unwrap_or_else(|e| die(3, &format!("cannot read {p}: {e}")))
}
fn flag(a: &[String], f: &str) -> Option<String> {
    let i = a.iter().position(|x| x == f)?;
    match a.get(i + 1) {
        Some(v) if !v.starts_with("--") => Some(v.clone()),
        _ => die(1, &format!("{f} needs a value")),
    }
}
fn num(a: &[String], f: &str) -> i64 {
    flag(a, f)
        .unwrap_or_else(|| die(1, &format!("{f} is required\n{USAGE}")))
        .parse()
        .unwrap_or_else(|_| die(1, &format!("{f} must be an integer")))
}
fn pos(a: &[String]) -> Vec<String> {
    let mut o = vec![];
    let mut skip = false;
    for x in a {
        if skip {
            skip = false;
            continue;
        }
        if x.starts_with("--") {
            skip = true;
            continue;
        }
        o.push(x.clone());
    }
    o
}
fn facts(p: &str) -> Vec<Fact> {
    read(p)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .enumerate()
        .map(|(i, l)| {
            serde_json::from_str(l).unwrap_or_else(|e| die(3, &format!("{p} line {}: {e}", i + 1)))
        })
        .collect()
}
/// A delta file: fact lines, or property-graph lines converted to facts attributed to --agent (valid from --vf, default 0).
fn delta(p: &str, rest: &[String]) -> Vec<Fact> {
    let text = read(p);
    let graphish = text
        .lines()
        .find(|l| !l.trim().is_empty())
        .and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .is_some_and(|v| v.get("type").is_some());
    if !graphish {
        return facts(p);
    }
    let g = sheaf_graph::graph::parse_lines(&text).unwrap_or_else(|e| {
        die(
            3,
            &e.iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    });
    let agent = flag(rest, "--agent")
        .unwrap_or_else(|| die(1, "a graph delta needs --agent (every fact is attributed)"));
    let vf = flag(rest, "--vf").map(|_| num(rest, "--vf")).unwrap_or(0);
    sheaf_chrono::facts_from_graph(&g, &agent, &format!("cdc:{p}"), vf)
}
fn load_log(p: &str) -> Log {
    Log::from_facts(facts(p)).unwrap_or_else(|e| die(3, &e))
}
fn save_log(p: &str, log: &Log) {
    let tmp = format!("{p}.tmp");
    let body: String = log
        .facts()
        .iter()
        .map(|f| serde_json::to_string(f).unwrap() + "\n")
        .collect();
    std::fs::write(&tmp, body).unwrap_or_else(|e| die(3, &format!("{e}")));
    std::fs::rename(&tmp, p).unwrap_or_else(|e| die(3, &format!("{e}")));
}
fn schema(p: &str) -> (sheaf_graph::schema::Schema, String) {
    let t = read(p);
    (
        sheaf_graph::schema::load(&t).unwrap_or_else(|e| die(3, &e.join("\n"))),
        t,
    )
}
fn json<T: serde::Serialize>(t: &T) -> String {
    serde_json::to_string_pretty(t).unwrap() + "\n"
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else {
        die(1, USAGE)
    };
    let rest = &args[1..];
    let p = pos(rest);
    let cache = Cache::new();
    match cmd.as_str() {
        "import" => {
            if p.len() != 1 {
                die(1, USAGE)
            }
            let g = sheaf_graph::graph::ingest(&read(&p[0])).unwrap_or_else(|e| {
                die(
                    3,
                    &e.iter()
                        .map(|x| x.to_string())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            });
            let agent = flag(rest, "--agent").unwrap_or_else(|| die(1, "--agent is required"));
            let mut log = Log::new();
            log.append(
                sheaf_chrono::facts_from_graph(
                    &g,
                    &agent,
                    &format!("import:{}", p[0]),
                    num(rest, "--vf"),
                ),
                num(rest, "--wall"),
                false,
            )
            .unwrap_or_else(|e| die(3, &e.join("\n")));
            save_log(
                &flag(rest, "--out").unwrap_or_else(|| die(1, "--out is required")),
                &log,
            );
            println!("{} facts", log.facts().len());
        }
        "audit" => {
            if p.len() != 2 {
                die(1, USAGE)
            }
            let log = load_log(&p[0]);
            let (s, st) = schema(&p[1]);
            let vw = if flag(rest, "--view").as_deref() == Some("all") {
                view::View::Claims
            } else {
                view::View::Accepted
            };
            let snap = view::as_of(&log, num(rest, "--v"), log.head(), vw);
            let a = audit::audit(&snap, &s, &st, &cache).unwrap_or_else(|e| die(3, &e.join("\n")));
            print!("{}", json(&a));
            std::process::exit(if a.verdict == "coherent" { 0 } else { 2 });
        }
        "gate" => {
            if p.len() != 3 {
                die(1, USAGE)
            }
            let log = load_log(&p[0]);
            let d = delta(&p[1], rest);
            let (s, st) = schema(&p[2]);
            let c = gate::gate(&log, &d, &s, &st, &cache, num(rest, "--wall"))
                .unwrap_or_else(|e| die(3, &e.join("\n")));
            if let Some(o) = flag(rest, "--out") {
                std::fs::write(&o, json(&c)).unwrap_or_else(|e| die(3, &format!("{e}")));
            }
            println!("{}", gate::decision(&c));
            for r in &c.reasons {
                println!("  - {r}");
            }
            println!(
                "  work: {} blocks, {} solved, {} cache hits",
                c.work.blocks, c.work.solved, c.work.cache_hits
            );
            std::process::exit(if c.verdict == gate::Verdict::Quarantine {
                2
            } else {
                0
            });
        }
        "commit" => {
            if p.len() != 3 {
                die(1, USAGE)
            }
            // a certificate read from a file is never trusted: gate and commit in one step against the current log, one
            // writer at a time (a lock file beside the log; a crashed writer leaves it, remove it by hand)
            let (d, (s, st), wall) = (delta(&p[1], rest), schema(&p[2]), num(rest, "--wall"));
            let lock = format!("{}.lock", p[0]);
            if std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&lock)
                .is_err()
            {
                die(
                    2,
                    &format!("{lock} exists: another commit is running (or crashed); retry later"),
                );
            }
            let run = || -> Result<i32, (i32, String)> {
                let mut log = Log::from_facts(facts(&p[0])).map_err(|e| (3, e))?;
                let c =
                    gate::gate(&log, &d, &s, &st, &cache, wall).map_err(|e| (3, e.join("\n")))?;
                let ids =
                    gate::commit_bound(&mut log, d.clone(), &c, &st, wall).map_err(|e| (2, e))?;
                save_log(&p[0], &log);
                println!(
                    "{} · {} fact(s) appended{}",
                    gate::decision(&c),
                    ids.len(),
                    if c.verdict == gate::Verdict::Quarantine {
                        " as quarantined (kept, reported, not in the accepted view)"
                    } else {
                        ""
                    }
                );
                for r in &c.reasons {
                    println!("  - {r}");
                }
                Ok(if c.verdict == gate::Verdict::Quarantine {
                    2
                } else {
                    0
                })
            };
            let out = run();
            let _ = std::fs::remove_file(&lock);
            match out {
                Ok(code) => std::process::exit(code),
                Err((code, m)) => die(code, &m),
            }
        }
        "recall" => {
            if p.len() != 4 {
                die(1, USAGE)
            }
            let log = load_log(&p[0]);
            let (s, st) = schema(&p[1]);
            let r = recall::recall(
                &log,
                &s,
                &st,
                &p[2],
                &p[3],
                num(rest, "--v"),
                log.head(),
                &Default::default(),
                &cache,
            )
            .unwrap_or_else(|e| die(3, &e.join("\n")));
            print!("{}", json(&r));
        }
        "overlay" => finish(sheaf_chrono::overlay::cli(rest)),
        "ingest" => finish(sheaf_chrono::ingest::cli(rest)),
        "spec-check" => {
            if p.len() != 4 {
                die(1, USAGE)
            }
            let sp: spec::Spec = serde_json::from_str(&read(&p[0]))
                .unwrap_or_else(|e| die(3, &format!("spec.json: {e}")));
            let cat = |dir: &str| -> String {
                let mut s = String::new();
                let mut st = vec![std::path::PathBuf::from(dir)];
                while let Some(d) = st.pop() {
                    if let Ok(rd) = std::fs::read_dir(&d) {
                        for e in rd.flatten() {
                            let p = e.path();
                            if p.is_dir() {
                                if !p.ends_with("target") {
                                    st.push(p);
                                }
                            } else if p.extension().is_some_and(|x| x == "rs") {
                                s.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
                            }
                        }
                    }
                }
                s
            };
            let r = spec::check(&sp, &cat(&p[2]), &cat(&p[3]), &read(&p[1]));
            println!(
                "{} nodes, {} laws, {} holes, {} tests named and found, {} P1 ledger rows",
                r.nodes, r.laws, r.holes, r.tests_named, r.p1_rows
            );
            for x in &r.violations {
                println!("  ✗ {x}");
            }
            if r.violations.is_empty() {
                println!("self-consistent: K1–K9 hold");
            }
            std::process::exit(if r.violations.is_empty() { 0 } else { 2 });
        }
        _ => die(1, USAGE),
    }
}
