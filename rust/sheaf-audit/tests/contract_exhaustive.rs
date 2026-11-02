//! D6 / contract C1: the CORE's f64 discord on every lattice case equals the Nat rule proven in Bend, and the flag
//! decision agrees with LAWS.bend L8/L9/L10 — all 7×7×4 lattice-edge cases + 7×2 claim cases = 210, through the
//! real pipeline (validate → encode → core analyze → detect). Replaces experiments/contract_exhaustive.py.
mod common;
use common::*;
use sheaf_audit::*;

#[test]
fn all_210_lattice_cases_agree_with_the_bend_rule() {
    init();
    let mut cases = 0; let mut max_dev = 0.0f64;
    for a in Status::ALL { for b in Status::ALL { for ty in [EdgeType::Related, EdgeType::SameSlug, EdgeType::About, EdgeType::Logged] {
        // `about` normally targets a topic; here both ends are sources so the lattice rule (not the fill rule) is what is tested
        let c = corpus(vec![node("a", Kind::Source, a, false), node("b", Kind::Source, b, false)], vec![edge(ty, "a", "b")]);
        let r = audit::run(&c, 1).unwrap();
        let want = detect::related_discord(a, b);
        let got = r.audit.flags.get(&c.edges[0].label()).copied();
        assert_eq!(got.is_some(), detect::flag(want), "{ty:?} {a:?}-{b:?}: flag mismatch (core {got:?}, rule {want})");
        if let Some(d) = got { max_dev = max_dev.max((d - want as f64).abs()); }
        cases += 1;
    } } }
    for s in Status::ALL { for asrt in [false, true] {
        let c = corpus(vec![node("s", Kind::Source, s, false), node("c", Kind::Claim, Status::Claimed, asrt)], vec![edge(EdgeType::ClaimOf, "s", "c")]);
        let r = audit::run(&c, 1).unwrap();
        let want = detect::claim_discord(s, asrt);
        let got = r.audit.flags.get(&c.edges[0].label()).copied();
        assert_eq!(got.is_some(), detect::flag(want), "claim_of {s:?} assertive={asrt}: flag mismatch (core {got:?}, rule {want})");
        if let Some(d) = got { max_dev = max_dev.max((d - want as f64).abs()); }
        cases += 1;
    } }
    assert_eq!(cases, 210);
    assert!(max_dev <= 1e-9, "core discord deviates from (Δlevel)² by {max_dev}");
    eprintln!("contract_exhaustive: 210 cases, max |core − rule| = {max_dev:e}");
}
