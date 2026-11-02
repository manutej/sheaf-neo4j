//! 1.7 verdict : Report → Verdict.
//!   1.7.1 quantize — zero := ‖w‖² ≤ EPS; pm := ⌊1000·share⌋ (Q1 in haskell/Laws.hs: pm > 50 ⇔ share ≥ 0.051, HOLE-2)
//!   1.7.2 decode   — the Bend decoder (LAWS.bend L4–L7, L17), verbatim
//! Product 1 note (core A9): with node data the core sets w := δx, which is exact, so the harmonic share is 0 and only
//! Consistent / Local are reachable; the four-way decoder serves products 3 and 6, which supply w.
use serde::Serialize;
use sheaf_cli::report::Report;

pub const EPS: f64 = 1e-12;
pub const THRESHOLD_PM: u64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict { Consistent, Local, Cyclic, Mixed }

impl Verdict { pub fn name(self) -> &'static str { match self { Verdict::Consistent => "consistent", Verdict::Local => "local", Verdict::Cyclic => "cyclic", Verdict::Mixed => "mixed" } } }

pub fn quantize(share: f64) -> u64 { if share.is_finite() && share > 0.0 { (share * 1000.0).floor() as u64 } else { 0 } }

/// Sheaf.bend decode_go / decode, one to one.
pub fn decode_go(zero: bool, cyclic: bool, local: bool) -> Verdict {
    match (zero, cyclic, local) { (true, _, _) => Verdict::Consistent, (false, false, _) => Verdict::Local, (false, true, true) => Verdict::Mixed, (false, true, false) => Verdict::Cyclic }
}
pub fn decode(zero: bool, exact_pm: u64, harm_pm: u64) -> Verdict { decode_go(zero, harm_pm > THRESHOLD_PM, exact_pm > THRESHOLD_PM) }

#[derive(Debug, Clone, Serialize)]
pub struct VerdictRecord {
    pub kind: Verdict,
    pub exact_pm: u64, pub harmonic_pm: u64,
    pub exact_share: f64, pub harmonic_share: f64, pub norm2: f64,
    /// hodge converged AND the H0 cut is consistent with the zero tolerance (interface law analyze→verdict)
    pub certified: bool,
    pub null_p95: Option<f64>,
    pub discord_nodes: Vec<String>,
    pub suspect_nodes: Vec<String>,
    pub top_edges: Vec<String>,
    pub wording: &'static str,
}

pub fn verdict(rep: &Report) -> VerdictRecord {
    let h = &rep.hodge;
    let (e, m) = (quantize(h.exact_share), quantize(h.harmonic_share));
    let zero = h.norm2 <= EPS;
    let p95 = if h.null_shuffled_values.degenerate { Some(h.null_random_gaussian.p95) } else { Some(h.null_shuffled_values.p95) }.filter(|x| x.is_finite());
    VerdictRecord {
        kind: decode(zero, e, m), exact_pm: e, harmonic_pm: m, exact_share: h.exact_share, harmonic_share: h.harmonic_share, norm2: h.norm2,
        certified: h.converged && rep.h0.largest_counted_zero.as_ref().map(|p| p.value <= rep.h0.zero_tol).unwrap_or(true),
        null_p95: p95,
        discord_nodes: rep.nodes_by_incident_discord.iter().take(5).map(|n| n.node.clone()).collect(),
        suspect_nodes: rep.nodes_by_abs_potential.iter().take(5).map(|n| n.node.clone()).collect(),
        top_edges: rep.edges_by_harmonic_energy.iter().take(8).map(|e| e.label.clone()).collect(),
        wording: "certified residual; numerical policy, not a proof",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decoder_table_matches_bend_main() {
        assert_eq!(decode(true, 900, 100), Verdict::Consistent); assert_eq!(decode(false, 1000, 0), Verdict::Local);
        assert_eq!(decode(false, 0, 1000), Verdict::Cyclic); assert_eq!(decode(false, 835, 165), Verdict::Mixed);
        assert_eq!(decode(false, 51, 51), Verdict::Mixed); assert_eq!(decode(false, 50, 51), Verdict::Cyclic); assert_eq!(decode(false, 51, 50), Verdict::Local);
    }
    #[test]
    fn quantize_is_floor_per_mille() { assert_eq!(quantize(0.0509), 50); assert_eq!(quantize(0.051), 51); assert_eq!(quantize(f64::NAN), 0); assert_eq!(quantize(1.0), 1000); }
}
