//! 1.10 emit : Audit × Diff → Effects. X2: writes exactly out/{report.json, audit.json, flags.csv, summary.md,
//! studio.html} and nothing else. X1: the exit code is a function of the Diff alone (0 / 2 new flags; 3 and 4 are
//! decided upstream). The effects are VALUES until `apply` runs them — the imperative shell is one function.
use crate::diff::Diff;
use crate::record::Audit;
use std::path::{Path, PathBuf};

/// The Studio template, embedded so the runtime has no file dependency beyond the corpus and the out dir.
pub const STUDIO_TEMPLATE: &str = include_str!("../../../studio/index.html");

#[derive(Debug, Clone, PartialEq)]
pub enum Effect { Write { path: PathBuf, contents: String }, Exit(i32) }

pub fn exit_code(d: Option<&Diff>) -> i32 { if d.map(|d| !d.new.is_empty()).unwrap_or(false) { 2 } else { 0 } }

pub fn plan(out: &Path, report_json: &str, spec_json: &str, audit: &Audit, d: Option<&Diff>) -> Vec<Effect> {
    let audit_json = serde_json::to_string_pretty(&serde_json::to_value(audit).expect("audit serialises")).expect("pretty") + "\n";
    let mut csv = String::from("edge,discord,flag\n");
    for (k, v) in &audit.flags { csv.push_str(&format!("{},{},FLAG\n", csv_field(k), fmt_g(*v))); }
    vec![
        Effect::Write { path: out.join("report.json"), contents: report_json.to_string() },
        Effect::Write { path: out.join("audit.json"), contents: audit_json },
        Effect::Write { path: out.join("flags.csv"), contents: csv },
        Effect::Write { path: out.join("summary.md"), contents: summary(audit, d) },
        Effect::Write { path: out.join("studio.html"), contents: studio(report_json, spec_json) },
        Effect::Exit(exit_code(d)),
    ]
}

pub fn apply(effects: Vec<Effect>) -> Result<i32, String> {
    let mut code = 0;
    for e in effects {
        match e {
            Effect::Write { path, contents } => {
                if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| format!("mkdir {}: {e}", p.display()))?; }
                std::fs::write(&path, contents).map_err(|e| format!("write {}: {e}", path.display()))?;
            }
            Effect::Exit(c) => code = c,
        }
    }
    Ok(code)
}

fn csv_field(s: &str) -> String { if s.contains(',') || s.contains('"') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() } }
fn fmt_g(x: f64) -> String { let s = format!("{x:.6}"); let s = s.trim_end_matches('0').trim_end_matches('.'); if s.is_empty() { "0".into() } else { s.to_string() } }

pub fn summary(a: &Audit, d: Option<&Diff>) -> String {
    let mut l = vec![
        "# Memory integrity audit".to_string(), String::new(),
        format!("- corpus sha256 `{}…` · {} nodes ({} topics) · {} edges · seed {}", &a.corpus_sha256[..12], a.nodes, a.topics, a.edges, a.seed),
        format!("- global sections H0 = {} (status-only {}){}", a.h0, a.h0_status_only, if a.h0_ambiguous { " (near-zero ambiguous)" } else { "" }),
        format!("- verdict: **{}** · certified: {} · flags: **{}**", a.verdict.kind.name(), a.verdict.certified, a.flags.len()),
        format!("- rule: {}", a.rule), format!("- rule hash `{}…` · {}", &a.rule_hash[..12], a.verdict.wording), String::new(),
    ];
    if !a.ingest_errors.is_empty() { l.push(format!("## Ingest errors ({})", a.ingest_errors.len())); l.push(String::new()); l.extend(a.ingest_errors.iter().map(|e| format!("- {e}"))); l.push(String::new()); }
    if !a.flags.is_empty() {
        let mut fs: Vec<_> = a.flags.iter().collect(); fs.sort_by(|x, y| y.1.partial_cmp(x.1).unwrap().then(x.0.cmp(y.0)));
        l.push("| edge | discord |".into()); l.push("| --- | --- |".into()); l.extend(fs.iter().map(|(k, v)| format!("| {k} | {} |", fmt_g(**v)))); l.push(String::new());
    }
    if let Some(f) = &a.fill {
        l.push(format!("## Status fill (harmonic extension) — unique: {:?} (H0 relative {:?}), energy {}, converged {}", f.unique, f.h0_relative, fmt_g(f.energy), f.converged)); l.push(String::new());
        l.extend(f.values.iter().map(|(k, v)| format!("- {k}: s = {} → nearest {}", v.s, v.nearest_status.name()))); l.push(String::new());
    }
    if let Some(d) = d {
        let corpus_changed = match d.corpus_changed {
            Some(true) => "true",
            Some(false) => "false",
            None => "unknown (v1 baseline)",
        };
        l.push("## Diff vs baseline".into()); l.push(String::new());
        l.push(format!("- new flags: {} {:?}", d.new.len(), d.new.iter().take(10).collect::<Vec<_>>()));
        l.push(format!("- resolved: {} {:?}", d.resolved.len(), d.resolved.iter().take(10).collect::<Vec<_>>()));
        l.push(format!("- changed: {}", d.changed.len())); l.push(format!("- H0 delta: {:+} · corpus changed: {}", d.h0_delta, corpus_changed)); l.push(String::new());
    }
    let v = &a.verdict;
    l.push("## Reading".into()); l.push(String::new());
    l.push(match v.kind {
        crate::verdict::Verdict::Consistent => "Consistent: the recorded statuses are explained by a single global assignment (no discord).".to_string(),
        crate::verdict::Verdict::Local => format!("Locally inconsistent: {}‰ of the disagreement is explained node by node; fix the suspect nodes.", v.exact_pm),
        crate::verdict::Verdict::Cyclic => format!("Cyclically inconsistent: {}‰ of the disagreement cannot be removed by changing any single node.", v.harmonic_pm),
        crate::verdict::Verdict::Mixed => format!("Mixed: {}‰ fixable node by node, {}‰ cyclic.", v.exact_pm, v.harmonic_pm),
    });
    if !v.suspect_nodes.is_empty() { l.push(format!("Suspect nodes (by |potential|): {}", v.suspect_nodes.join(", "))); }
    if !v.discord_nodes.is_empty() { l.push(format!("Nodes with most incident discord: {}", v.discord_nodes.join(", "))); }
    l.push(String::new());
    l.join("\n")
}

/// Fill the two JSON script slots of the Studio template; the rest of the page is untouched.
pub fn studio(report_json: &str, spec_json: &str) -> String {
    let mut h = STUDIO_TEMPLATE.to_string();
    for (id, payload) in [("sample-report", report_json), ("sample-spec", spec_json)] {
        let open = format!("<script id=\"{id}\"");
        if let Some(i) = h.find(&open) {
            if let Some(j) = h[i..].find('>') { let start = i + j + 1; if let Some(k) = h[start..].find("</script>") { h.replace_range(start..start + k, &payload.replace("</", "<\\/")); } }
        }
    }
    h
}
