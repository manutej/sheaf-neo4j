#!/usr/bin/env bash
# lock.sh — emits interface.lock (Touchstone): one entry per law id with its tier status, the hashes of the type
# layer (Sheaf.bend), the proof layer (PROOF.bend and the regenerated kernel transcript PROOF.bendtt), the Haskell
# correlate, and the sheaf-core v1 path the product actually calls (HOLE-6: the contract hash 7128f2b4… pins only the
# m1 crate). `lock.sh --check` recomputes and diffs against the committed lock: any drift exits 1.
# bash + coreutils only (no Python, per the language policy).
set -euo pipefail
cd "$(dirname "$0")"
CORE="${SHEAF_CORE:-/home/claude/sheaf-core}"; OUT=../interface.lock; MODE="${1:-write}"
sha() { sha256sum "$1" | cut -c1-64; }

# regenerate the kernel transcript from the current proofs (fails if the proofs do not check)
timeout 900 bend PROOF.bend -o PROOF.bendtt >/dev/null

tmp=$(mktemp)
{
  echo "format: sheaf-products/interface.lock v1"
  echo "sheaf_core_commit: $(git -C "$CORE" rev-parse HEAD)"
  echo "sheaf_core_contract_m1: $(sha "$CORE/crates/sheaf-contract/src/lib.rs")  # DECISIONS.md says 7128f2b4…6de"
  echo
  echo "[types]"
  echo "Sheaf.bend: $(sha Sheaf.bend)"
  echo "Sheaf.hs: $(sha ../haskell/Sheaf.hs)"
  echo
  echo "[proofs]"
  echo "LAWS.bend: $(sha LAWS.bend)"
  echo "PROOF.bend: $(sha PROOF.bend)"
  echo "PROOF.bendtt: $(sha PROOF.bendtt)"
  echo "OPEN.bend: $(sha OPEN.bend)"
  echo "Laws.hs: $(sha ../haskell/Laws.hs)"
  echo
  echo "[laws]  # id · B = Bend proof (kernel-checked) · O = stated in OPEN.bend · H = Haskell property of the same id"
  hs=$(grep -oE '^  [,\[] \("[A-Za-z0-9_]+"' ../haskell/Laws.hs | grep -oE '"[^"]+"' | tr -d '"' | sort)
  for id in $(grep -oE '^law [A-Za-z0-9_]+' LAWS.bend | awk '{print $2}'); do
    h=$(echo "$hs" | grep -x "$id" >/dev/null && echo H || echo -); echo "$id: B $h"; done
  for id in $(grep -oE '^law [A-Za-z0-9_]+' OPEN.bend | awk '{print $2}'); do
    h=$(echo "$hs" | grep -x "$id" >/dev/null && echo H || echo -); echo "$id: O $h"; done
  for id in $hs; do
    grep -qE "^law $id:" LAWS.bend OPEN.bend || echo "$id: - H"; done
  echo
  echo "[core-v1-path]  # files on the path Product 1 calls: parse → analyze → Report (and the extension)"
  for f in crates/sheaf-cli/src/lib.rs crates/sheaf-cli/src/v1.rs crates/sheaf-cli/src/report.rs \
           crates/sheaf-cohom/src/lib.rs crates/sheaf-cohom/src/relative.rs crates/sheaf-cohom/src/spectral.rs \
           crates/sheaf-cohom/src/hodge_graph.rs crates/sheaf-cohom/src/cohomology.rs crates/sheaf-cohom/src/fp.rs crates/sheaf-cell/src/lib.rs crates/sheaf-cell/src/graph.rs crates/sheaf-cell/src/sheaf.rs crates/sheaf-cell/src/ops.rs crates/sheaf-cell/src/num/tol.rs crates/sheaf-cell/src/num/linalg.rs crates/sheaf-cell/src/num/sparse.rs crates/sheaf-cell/src/num/krylov.rs crates/sheaf-cell/src/num/family.rs \
           crates/sheaf-cell/src/complex.rs crates/sheaf-solve/src/lib.rs; do
    [ -f "$CORE/$f" ] && echo "$f: $(sha "$CORE/$f")" || echo "$f: MISSING"; done
  [ -f "$CORE/target/release/sheaf" ] && echo "target/release/sheaf: $(sha "$CORE/target/release/sheaf")" || echo "target/release/sheaf: NOT BUILT"
  echo
  echo "[effects]  # G5 fence — the runtime may do exactly this and nothing else"
  echo "reads: <corpus dir> (recursive, *.md), <baseline audit.json> if given"
  echo "writes: <out>/report.json <out>/audit.json <out>/flags.csv <out>/summary.md <out>/studio.html"
  echo "links: sheaf_cli (rlib) — no subprocess, no network, no clock in any artefact"
  echo "exit: 0 ok · 2 new flags vs baseline · 3 invalid corpus · 4 selftest failed"
} > "$tmp"

if [ "$MODE" = "--check" ]; then
  if diff -u "$OUT" "$tmp"; then echo "LOCK: unchanged"; else echo "LOCK: DRIFT (regenerate with lock.sh after review)"; exit 1; fi
else
  mv "$tmp" "$OUT"; echo "LOCK: written $OUT ($(grep -c ': [BO-] ' "$OUT") law ids)"
fi
