//! Imperative shell: sheaf-audit run <corpus> --out <dir> [--baseline <audit.json>] [--selftest] [--seed N]
//! Exit: 0 ok · 2 new flags vs baseline · 3 invalid corpus or unusable baseline · 4 selftest failed · 1 I/O error.
use sheaf_audit::{audit, diff, emit, ingest, record, validate};
use std::path::PathBuf;

fn usage() -> ! { eprintln!("usage: sheaf-audit run <corpus-dir|corpus.json> --out <dir> [--baseline <audit.json>] [--selftest] [--seed N]"); std::process::exit(1) }

fn main() {
    audit::pin_threads();
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 || a[1] != "run" { usage(); }
    let corpus = PathBuf::from(&a[2]);
    let (mut out, mut baseline, mut selftest, mut seed) = (None, None, false, 1u64);
    let mut i = 3;
    while i < a.len() {
        match a[i].as_str() {
            "--out" => { out = a.get(i + 1).map(PathBuf::from); i += 2; }
            "--baseline" => { baseline = a.get(i + 1).map(PathBuf::from); i += 2; }
            "--seed" => { seed = a.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or_else(|| usage()); i += 2; }
            "--selftest" => { selftest = true; i += 1; }
            _ => usage(),
        }
    }
    let Some(out) = out else { usage() };
    let raw = ingest::load(&corpus).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(3) });
    let c = match validate::validate(&raw) { Ok(c) => c, Err(errs) => { eprintln!("corpus invalid:\n  {}", errs.iter().take(20).cloned().collect::<Vec<_>>().join("\n  ")); std::process::exit(3) } };
    if selftest {
        match audit::selftest(&c, seed) { Ok(true) => eprintln!("selftest: byte-identical rerun = true"), Ok(false) => { eprintln!("selftest: byte-identical rerun = FALSE"); std::process::exit(4) }, Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
    }
    let run = audit::run(&c, seed).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let d = match &baseline {
        Some(b) => { let prev = record::read_baseline(b).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(3) });
                     Some(diff::diff(&prev, &run.audit).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(3) })) }
        None => None,
    };
    let effects = emit::plan(&out, &run.report_json, &run.spec_json, &run.audit, d.as_ref());
    let code = emit::apply(effects).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let au = &run.audit;
    eprintln!("{} nodes, {} edges | H0 = {} | verdict {} | flags {} | fill unique = {} → {}/", au.nodes, au.edges, au.h0, au.verdict.kind.name(), au.flags.len(),
              au.fill.as_ref().map(|f| format!("{:?}", f.unique)).unwrap_or_else(|| "n/a".into()), out.display());
    let dangling = au.ingest_errors.iter().filter(|e| e.starts_with("dangling link ")).count();
    let other = au.ingest_errors.len() - dangling;
    if dangling > 0 { eprintln!("{dangling} link(s) point nowhere and were not checked; summary.md names them"); }
    if other > 0 { eprintln!("{other} note/link issue(s) were not checked; summary.md names them"); }
    if let Some(d) = &d { eprintln!("diff vs baseline: new {}, resolved {}, changed {}, H0 {:+}", d.new.len(), d.resolved.len(), d.changed.len(), d.h0_delta); }
    std::process::exit(code);
}
