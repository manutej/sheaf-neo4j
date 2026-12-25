//! ALL-001: verify that integer underflow and overflow panic in every build profile, including release.
use std::hint::black_box;
use std::panic::catch_unwind;

#[test]
fn u64_subtraction_underflow_panics() {
    let res = catch_unwind(|| black_box(100u64) - black_box(101u64));
    assert!(
        res.is_err(),
        "100u64 - 101u64 wrapped to {:?} instead of panicking (enable overflow-checks in release)",
        res.ok()
    );
}

#[test]
fn u64_addition_overflow_panics() {
    let res = catch_unwind(|| black_box(u64::MAX) + black_box(1u64));
    assert!(
        res.is_err(),
        "u64::MAX + 1 wrapped to {:?} instead of panicking (enable overflow-checks in release)",
        res.ok()
    );
}
