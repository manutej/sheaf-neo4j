//! Imperative shell (ADR-005 style): parse args, read files, call the pure library, write files, set the exit code.
//! Exit: 0 ok/coherent/admit/faithful · 2 conflicts/reject/drift · 3 invalid input · 1 usage.
use sheaf_graph::{coherence, cypher, gate, graph, operad, schema, skillsheaf};
use std::path::{Path, PathBuf};

const USAGE: &str = "sheaf-graph — coherence + composition layer for Neo4j context graphs
  audit  <graph.jsonl> <schema.json> --out <dir> [--run ID]     report.json, writeback.cypher, summary.md
  gate   <base.jsonl> <delta.jsonl> <schema.json> [--out f]     ADMIT (0) / REJECT (2) a proposed write
  constraints <schema.json>                                      Cypher property-type constraints
  check  <skills.json>                                           type-check every skill (operad O1)
  compose <skills.json> <outer> <hole> <inner> [--out f]         operadic substitution outer ∘_hole inner
  bridge <skills.json> <outer> <hole> <inner>                    K2: H0/H1 of composite vs glued sheaf
  drift  <skills.json> <skill|skill.json> <run.json> [--tau t]   where a run fails to glue to its skill
  skill-cypher <skills.json> <skill|skill.json>                  persist a skill as a Neo4j procedural graph
  load-cypher <graph.jsonl>                                      CREATE script for a demo graph (keeps ids in sg_id)";

fn die(code: i32, msg: &str) -> ! { eprintln!("{msg}"); std::process::exit(code) }
fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_else(|e| die(3, &format!("cannot read {p}: {e}"))) }
fn flag(args: &[String], f: &str) -> Option<String> { args.iter().position(|a| a == f).and_then(|i| args.get(i + 1).cloned()) }
fn pos(args: &[String]) -> Vec<String> { let mut out = vec![]; let mut skip = false;
    for a in args { if skip { skip = false; continue; } if a.starts_with("--") { skip = true; continue; } out.push(a.clone()); } out }
fn write(p: &Path, s: &str) { if let Some(d) = p.parent() { if !d.as_os_str().is_empty() { std::fs::create_dir_all(d).unwrap_or_else(|e| die(3, &format!("{e}"))); } }
    std::fs::write(p, s).unwrap_or_else(|e| die(3, &format!("cannot write {}: {e}", p.display()))) }
fn json<T: serde::Serialize>(t: &T) -> String { serde_json::to_string_pretty(t).unwrap() + "\n" }
fn load_graph(p: &str) -> graph::Graph { graph::ingest(&read(p)).unwrap_or_else(|e| die(3, &format!("{p}:\n  {}", e.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\n  ")))) }
fn load_schema(p: &str) -> (schema::Schema, String) { let t = read(p); (schema::load(&t).unwrap_or_else(|e| die(3, &format!("{p}:\n  {}", e.join("\n  ")))), t) }
fn load_skills(p: &str) -> skillsheaf::SkillFile { skillsheaf::load_skills(&read(p)).unwrap_or_else(|e| die(3, &e)) }
fn pick(sf: &skillsheaf::SkillFile, name: &str) -> operad::Skill {
    if name.ends_with(".json") { return serde_json::from_str(&read(name)).unwrap_or_else(|e| die(3, &format!("{name}: {e}"))); }
    sf.skills.iter().find(|s| s.name == name).cloned().unwrap_or_else(|| die(3, &format!("no skill named {name}")))
}

fn summary_md(a: &coherence::AuditReport) -> String {
    let s = &a.summary;
    let mut o = format!("# Coherence audit — {}\n\n{} nodes, {} relationships → {} coordinates, {} agreement rows, {} components.\n\n",
        s.verdict, s.graph_nodes, s.graph_rels, s.coord_nodes, s.rows, s.components);
    o += &format!("- Conflicts: **{}** ({} between recorded values, {} involving a filled value). Threshold τ = {}.\n", s.flags, s.flags_observed, s.flags_inferred, s.tau);
    o += &format!("- Filled values: {} ({} could not be grounded: no recorded value anywhere on their component).\n", s.fills, s.fills_ungrounded);
    o += &format!("- Total inconsistency energy ‖δx‖² = {:.6}; H⁰ = {}, H¹ = {}.\n\n", s.energy, s.h0, s.h1);
    if !a.flags.is_empty() { o += "## Conflicts (largest first)\n\n| relationship | type | from → to | disagreement | kind |\n|---|---|---|---|---|\n";
        for f in &a.flags { let r = f.rows.iter().filter(|r| r.discord > 0.0).map(|r| format!("{}={} vs {}={}", r.u_coord,
            r.u_raw.as_ref().map(|v| v.to_string()).unwrap_or(format!("{:.3}*", r.u_value)), r.v_coord, r.v_raw.as_ref().map(|v| v.to_string()).unwrap_or(format!("{:.3}*", r.v_value)))).collect::<Vec<_>>().join("; ");
            o += &format!("| {} | {} | {} → {} | {} | {} |\n", f.rel, f.ty, f.start, f.end, r, f.kind); }
        o += "\n`*` = filled value (encoded scale).\n\n"; }
    if !a.fills.is_empty() { o += "## Filled values\n\n| node | property | filled value | grounded |\n|---|---|---|---|\n";
        for f in &a.fills { o += &format!("| {} | {} | {} | {} |\n", f.node, f.prop, if f.grounded { f.decoded.to_string() } else { "— (nothing recorded on its component)".into() }, if f.grounded { "yes" } else { "no" }); } o += "\n"; }
    if !a.warnings.is_empty() { o += "## Warnings\n\n"; for w in &a.warnings { o += &format!("- {w}\n"); } }
    o += &format!("\n_{}_\n", a.wording);
    o
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else { die(1, USAGE) };
    let rest = &args[1..]; let p = pos(rest);
    match cmd.as_str() {
        "audit" => {
            if p.len() != 2 { die(1, USAGE) }
            let out = PathBuf::from(flag(rest, "--out").unwrap_or_else(|| die(1, USAGE)));
            let g = load_graph(&p[0]); let (s, st) = load_schema(&p[1]);
            let a = coherence::audit(&g, &s, &st).unwrap_or_else(|e| die(3, &e.join("\n")));
            let run = flag(rest, "--run").unwrap_or_else(|| format!("audit-{}", &a.graph_sha256[..12]));
            write(&out.join("report.json"), &json(&a));
            write(&out.join("writeback.cypher"), &cypher::writeback(&a, &run));
            write(&out.join("summary.md"), &summary_md(&a));
            println!("{}: {} conflicts ({} observed), {} fills, energy {:.6} → {}", a.summary.verdict, a.summary.flags, a.summary.flags_observed, a.summary.fills, a.summary.energy, out.display());
            std::process::exit(if a.summary.flags_observed > 0 { 2 } else { 0 });
        }
        "gate" => {
            if p.len() != 3 { die(1, USAGE) }
            let base = load_graph(&p[0]);
            let delta = graph::parse_lines(&read(&p[1])).unwrap_or_else(|e| die(3, &e.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\n")));
            let (s, st) = load_schema(&p[2]);
            let v = gate::gate(&base, &delta, &s, &st).unwrap_or_else(|e| die(3, &e.join("\n")));
            if let Some(o) = flag(rest, "--out") { write(Path::new(&o), &json(&v)); }
            println!("{}", v.decision); for r in &v.reasons { println!("  - {r}"); }
            std::process::exit(if v.decision == "ADMIT" { 0 } else { 2 });
        }
        "constraints" => { if p.len() != 1 { die(1, USAGE) } print!("{}", cypher::constraints(&load_schema(&p[0]).0)); }
        "check" => {
            if p.len() != 1 { die(1, USAGE) }
            let sf = load_skills(&p[0]); let mut bad = 0;
            for s in &sf.skills { let v = s.check(); if v.is_empty() { println!("ok   {}", s.name) } else { bad += 1; println!("FAIL {}", s.name); for e in v { println!("  - {e}") } } }
            std::process::exit(if bad > 0 { 2 } else { 0 });
        }
        "compose" => {
            if p.len() != 4 { die(1, USAGE) }
            let sf = load_skills(&p[0]); let (f, g) = (pick(&sf, &p[1]), pick(&sf, &p[3]));
            match operad::compose(&f, &p[2], &g) {
                Ok(c) => { let s = json(&c); match flag(rest, "--out") { Some(o) => { write(Path::new(&o), &s); println!("ok {} ({} steps, {} wires) → {o}", c.name, c.steps.len(), c.wires.len()) } None => print!("{s}") } }
                Err(e) => die(2, &format!("refused:\n  {}", e.join("\n  "))),
            }
        }
        "bridge" => {
            if p.len() != 4 { die(1, USAGE) }
            let sf = load_skills(&p[0]); let (f, g) = (pick(&sf, &p[1]), pick(&sf, &p[3]));
            let c = operad::compose(&f, &p[2], &g).unwrap_or_else(|e| die(2, &e.join("\n")));
            let a = skillsheaf::cohomology(&skillsheaf::skill_sheaf(&c, &sf.types, "")).unwrap_or_else(|e| die(3, &e));
            let b = skillsheaf::cohomology(&skillsheaf::glue(&f, &p[2], &g, &sf.types)).unwrap_or_else(|e| die(3, &e));
            println!("composite H0={} H1={} · glued H0={} H1={} · K2 {}", a.0, a.1, b.0, b.1, if a == b { "holds" } else { "FAILS" });
            std::process::exit(if a == b { 0 } else { 2 });
        }
        "drift" => {
            if p.len() != 3 { die(1, USAGE) }
            let sf = load_skills(&p[0]); let s = pick(&sf, &p[1]);
            let run: skillsheaf::Run = serde_json::from_str(&read(&p[2])).unwrap_or_else(|e| die(3, &format!("{}: {e}", p[2])));
            let tau = flag(rest, "--tau").map(|t| t.parse().unwrap_or_else(|_| die(1, "--tau must be a number"))).unwrap_or(1e-6);
            let d = skillsheaf::drift(&s, &sf.types, &run, tau).unwrap_or_else(|e| die(3, &e));
            print!("{}", json(&d));
            std::process::exit(if d.verdict == "drift" { 2 } else { 0 });
        }
        "skill-cypher" => { if p.len() != 2 { die(1, USAGE) } let sf = load_skills(&p[0]); print!("{}", cypher::skill(&pick(&sf, &p[1]))); }
        "load-cypher" => { if p.len() != 1 { die(1, USAGE) } print!("{}", cypher::load(&load_graph(&p[0]))); }
        _ => die(1, USAGE),
    }
}
