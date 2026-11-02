//! 1.6 detect : Report → Flags. An edge is flagged iff its discord exceeds FLAG_THRESHOLD (0.5). On lattice edges
//! discord = g²(Δs)² = (Δlevel)², so this is exactly LAWS.bend L8/L9/L10 (flag ⇔ statuses differ / level(source) ≠
//! assert_level(claim)); tests/contract_exhaustive.rs checks the core's f64 discord against the Nat rule on all 210
//! lattice cases (D6). On an edge touching a FILLED topic the rule is the real-valued one (D9, HOLE-1).
//! Flags are keyed by the edge LABEL (Bend Label{kind,u,v}); the map is a BTreeMap so order is canonical.
use crate::types::*;
use sheaf_cli::report::Report;
use std::collections::BTreeMap;

pub type Flags = BTreeMap<String, f64>;

pub fn detect(rep: &Report) -> Flags {
    rep.edges_by_discord.iter().filter(|e| e.discord > FLAG_THRESHOLD).map(|e| (e.label.clone(), e.discord)).collect()
}

/// The Nat rule of Sheaf.bend, for the bridge tests: related_discord / claim_discord / flag.
pub fn related_discord(a: Status, b: Status) -> u64 { let d = a.level().abs_diff(b.level()); d * d }
pub fn assert_level(assertive: bool) -> u64 { if assertive { 6 } else { 2 } }
pub fn claim_discord(src: Status, assertive: bool) -> u64 { let d = src.level().abs_diff(assert_level(assertive)); d * d }
pub fn flag(d: u64) -> bool { d > 0 }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lattice_rule_matches_laws_l8_l9_l10() {
        for a in Status::ALL { for b in Status::ALL { assert_eq!(flag(related_discord(a, b)), a != b); } assert!(!flag(related_discord(a, a))); }
        for s in Status::ALL { for asrt in [false, true] { assert_eq!(flag(claim_discord(s, asrt)), s.level() != assert_level(asrt)); } }
        assert_eq!(related_discord(Status::Verified, Status::Refuted), 36); assert_eq!(related_discord(Status::Verified, Status::Partly), 1);
    }
}
