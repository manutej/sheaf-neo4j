//! 1.9 diff : Audit × Audit → Diff, on label keys. The Rust image of Sheaf.bend Flags.new (Δ2–Δ7 proven there):
//! new = labels of cur absent from prev; resolved = labels of prev absent from cur; changed = shared labels whose discord
//! moved. Δ6: a diff across formats or rule hashes is refused, not computed, except that legacy `sheaf-memory-audit/v1`
//! baselines (which predate `rule_hash` and hash the raw Python corpus dict) are accepted for flag/H0 diffing with
//! `corpus_changed = None` because v1 and v2 corpus hashes are not comparable.
use crate::detect::Flags;
use crate::record::{Audit, AuditHead};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Diff { pub new: Vec<String>, pub resolved: Vec<String>, pub changed: Vec<String>, pub h0_delta: i64, pub corpus_changed: Option<bool> }

/// Flags.new on label keys (Bend: Flags.new(prev, cur)); BTreeMap keeps the result canonical.
pub fn new_flags(prev: &Flags, cur: &Flags) -> Vec<String> { cur.keys().filter(|k| !prev.contains_key(*k)).cloned().collect() }

pub fn diff_flags(prev: &Flags, cur: &Flags) -> (Vec<String>, Vec<String>, Vec<String>) {
    let new = new_flags(prev, cur);
    let resolved = new_flags(cur, prev);
    let changed = cur.iter().filter(|(k, v)| prev.get(*k).map(|p| (p - *v).abs() > 1e-9).unwrap_or(false)).map(|(k, _)| k.clone()).collect();
    (new, resolved, changed)
}

pub fn diff(prev: &AuditHead, cur: &Audit) -> Result<Diff, String> {
    let corpus_changed = if prev.format == cur.format {
        let prev_hash = prev.rule_hash.as_deref().ok_or_else(|| "baseline missing rule_hash (Δ6: refuse)".to_string())?;
        if prev_hash != cur.rule_hash {
            let p_short: String = prev_hash.chars().take(12).collect();
            let c_short: String = cur.rule_hash.chars().take(12).collect();
            return Err(format!("baseline rule_hash {p_short}… ≠ {c_short}… (Δ6: laws changed between audits; refuse)"));
        }
        Some(prev.corpus_sha256 != cur.corpus_sha256)
    } else if prev.format == crate::record::FORMAT_V1 {
        None
    } else {
        return Err(format!("baseline format {} ≠ {} (Δ6: refuse)", prev.format, cur.format));
    };
    let (new, resolved, changed) = diff_flags(&prev.flags, &cur.flags);
    Ok(Diff { new, resolved, changed, h0_delta: cur.h0 as i64 - prev.h0 as i64, corpus_changed })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flags(xs: &[(&str, f64)]) -> Flags { xs.iter().map(|(k, v)| (k.to_string(), *v)).collect() }
    #[test]
    fn delta_laws_on_labels() {
        let a = flags(&[("related:0->1", 4.0), ("claim_of:0->3", 16.0), ("about:3->5", 1.0)]);
        assert!(new_flags(&a, &a).is_empty());                                   // Δ2
        assert!(new_flags(&a, &Flags::new()).is_empty());                        // Δ3
        assert_eq!(new_flags(&Flags::new(), &a).len(), a.len());                 // Δ4
        let cur = flags(&[("claim_of:0->3", 36.0), ("same_slug:1->2", 9.0), ("related:0->1", 4.0), ("about:5->3", 1.0)]);
        let (new, resolved, changed) = diff_flags(&a, &cur);                     // the demo of PROOF.bend main(): diff_new:2
        assert_eq!(new, vec!["about:5->3", "same_slug:1->2"]); assert_eq!(resolved, vec!["about:3->5"]); assert_eq!(changed, vec!["claim_of:0->3"]);
    }
}
