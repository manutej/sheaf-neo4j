//! 1 audit : Corpus × Seed → (Audit, report.json, spec.json). The COMPOSE witness of the ontology: fill ∘ encode ∘
//! analyze ∘ detect ∘ verdict ∘ record, in that order, each a call to the node module — nothing else happens here.
use crate::detect;
use crate::fill;
use crate::record::{self, Audit};
use crate::types::Corpus;
use crate::verdict;
use sheaf_cli::v1;

pub struct Run { pub audit: Audit, pub report_json: String, pub spec_json: String }

pub fn run(c: &Corpus, seed: u64) -> Result<Run, String> {
    let filled = fill::fill(c, seed)?;                                                       // 1.3
    let fill_rec = filled.as_ref().map(|(r, _, _)| r.clone());
    let subst = fill::substitution(fill_rec.as_ref());                                       // 1.3.4
    let (spec, spec_json) = crate::encode::memory_spec(c, seed, &subst)?;                    // 1.4
    let (rep, _effects) = v1::analyze(&spec, None);                                          // 1.5 (core)
    let flags = detect::detect(&rep);                                                        // 1.6
    let v = verdict::verdict(&rep);                                                          // 1.7
    let audit = record::record(c, seed, &rep, flags, v, fill_rec);                           // 1.8
    Ok(Run { audit, report_json: rep.to_json(), spec_json: spec_json.to_string() })
}

/// G1 direct oracle: the same corpus and seed give byte-identical report and audit (selftest; exit 4 if not).
pub fn selftest(c: &Corpus, seed: u64) -> Result<bool, String> {
    let a = run(c, seed)?; let b = run(c, seed)?;
    let aj = serde_json::to_string(&a.audit).unwrap(); let bj = serde_json::to_string(&b.audit).unwrap();
    Ok(a.report_json == b.report_json && aj == bj)
}

/// Pin the dense-EVD/SVD thread policy so the report does not depend on the host's core count (G1; the core's v1 path
/// runs under faer's GLOBAL parallelism — ADR-017 P-CONC-01 pinned m1 only). Call once at process start.
pub fn pin_threads() { faer::set_global_parallelism(faer::Par::Seq); }
