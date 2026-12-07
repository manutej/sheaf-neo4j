//! API-SEAL: certificates come only from `gate`, survive no edit, and never cross schemas (HOLE-API, narrowed).
mod common;
use common::*;
use sheaf_chrono::engine::Cache;
use sheaf_chrono::fact::FOREVER;
use sheaf_chrono::gate::{commit, commit_bound, gate, Verdict};

#[test]
fn law_api_seal_certificate_is_unforgeable() {
    let (s, st) = one(&[("T", 1.0, 1.0)]);
    let l = d_gate_base(vec![]);
    let d = vec![x("a1", 1.0, 0, FOREVER, "q")];
    let mut c = gate(&l, &d, &s, &st, &Cache::new(), 10).unwrap();
    assert_eq!(c.verdict, Verdict::Quarantine);
    c.verdict = Verdict::Admit; // an edited verdict
    let mut l2 = l.clone();
    assert!(commit(&mut l2, d.clone(), &c, 11)
        .unwrap_err()
        .starts_with("Forged"));
    assert_eq!(l2, l, "nothing appended");
    let c = gate(&l, &d, &s, &st, &Cache::new(), 10).unwrap();
    let (_, other) = one(&[("T", 1.0, 2.0)]);
    assert!(commit_bound(&mut l2, d.clone(), &c, &other, 11)
        .unwrap_err()
        .starts_with("SchemaMismatch"));
    commit_bound(&mut l2, d, &c, &st, 11).unwrap();
}
