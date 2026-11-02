//! sheaf-audit — the Rust runtime of Product 1 (memory integrity audit), one module per node of bend/ONTOLOGY.md.
//!
//!   audit : Corpus × Seed → Audit × Effects
//!   1.1 ingest · 1.2 validate · 1.3 fill (pin, encode_fill, extend, substitute) · 1.4 encode · 1.5 analyze (sheaf_cli)
//!   1.6 detect · 1.7 verdict (quantize, decode) · 1.8 record · 1.9 diff · 1.10 emit
//!
//! The lattice part of the detection contract (1.6/1.7, the level scale, the label-keyed diff) is the Rust image of
//! bend/Sheaf.bend — proven in bend/PROOF.bend, correlated in haskell/ — and tests/bridge_b.rs checks the two agree on
//! the same demo lines PROOF.bend's main() prints. Floating-point work (1.3.3, 1.5) is the core's; this crate never
//! re-implements it. No clock, no network, no subprocess (G5); faer's global parallelism is pinned by the binary (G1).
pub mod types;
pub mod ingest;
pub mod validate;
pub mod fill;
pub mod encode;
pub mod detect;
pub mod verdict;
pub mod record;
pub mod diff;
pub mod emit;
pub mod audit;

pub use types::*;

/// The law text the runtime is bound to: hashed into every audit.json (R2) so a diff between audits produced under
/// different laws is refused (Δ6). Included at compile time; the lock (interface.lock) pins the same file.
pub const LAWS_BEND: &str = include_str!("../../../bend/LAWS.bend");

pub fn rule_hash() -> String { sha256_hex(LAWS_BEND.as_bytes()) }

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
