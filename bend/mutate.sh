#!/usr/bin/env bash
# Layer-0 mutation gate. A mutant counts only if the mutated Sheaf.bend still TYPECHECKS on its own (else MALFORMED:
# the gate cannot tell "a law killed it" from "garbage"); it is KILLED only when PROOF.bend prints an explicit proof
# failure (`SOME PROOFS FAIL`). Equivalent mutants are listed separately and must survive (`ALL PROOFS CHECK`).
# Timeouts, crashes, a missing prover, or any run that prints neither success nor proof failure are ERRORS (exit 1),
# never kills. Exit 1 on any survivor among the non-equivalent set, any malformed mutant, or any prover error.
# (Known limit, recorded: a kill is detected by proof-script breakage; a kill that no law semantically forbids can hide
# behind a literal in a proof. Reviewers found one such case — fixed by L17; the matrix is regenerated from this run.)
set -uo pipefail
cd "$(dirname "$0")"
W="${1:-$(mktemp -d)}"
fail=0
BEND_BIN="${BEND:-bend}"
TIMEOUT="${MUTATE_TIMEOUT:-300}"

if ! command -v "$BEND_BIN" >/dev/null 2>&1 && [ ! -x "$BEND_BIN" ]; then
  echo "ERROR: prover missing ($BEND_BIN not found)"
  exit 1
fi

# Run the prover; sets BEND_RC and BEND_OUT. Does not treat a non-zero status as a kill.
run_bend() {
  local dir=$1 file=$2 tmp
  tmp=$(mktemp)
  (cd "$dir" && timeout "$TIMEOUT" "$BEND_BIN" "$file" --check-only) >"$tmp" 2>&1
  BEND_RC=$?
  BEND_OUT=$(cat "$tmp")
  rm -f "$tmp"
}

# Timeouts, crashes, missing prover, or output with neither explicit success nor explicit proof failure.
prover_error() {
  local rc=$1 out=$2
  if [ "$rc" -eq 124 ] || [ "$rc" -eq 137 ]; then echo "timed out"; return 0; fi
  if [ "$rc" -eq 127 ]; then echo "prover missing"; return 0; fi
  if [ "$rc" -ge 128 ]; then echo "prover crashed rc=$rc"; return 0; fi
  if ! grep -qE 'ALL PROOFS CHECK|SOME PROOFS FAIL' <<<"$out"; then
    echo "no explicit proof result rc=$rc"
    return 0
  fi
  return 1
}

run_mut() {
  local name=$1 sedexpr=$2 expect=${3:-KILLED} d="$W/$1"
  mkdir -p "$d"
  cp Sheaf.bend LAWS.bend PROOF.bend "$d/"
  sed -i "$sedexpr" "$d/Sheaf.bend"
  if cmp -s Sheaf.bend "$d/Sheaf.bend"; then echo "$name: NOT APPLIED"; fail=1; return; fi

  run_bend "$d" Sheaf.bend
  local why
  if why=$(prover_error "$BEND_RC" "$BEND_OUT"); then
    echo "$name: ERROR (typecheck $why)"
    fail=1
    return
  fi
  case "$BEND_OUT" in
    *"ALL PROOFS CHECK"*) ;;
    *"SOME PROOFS FAIL"*) echo "$name: MALFORMED (mutant does not typecheck)"; fail=1; return ;;
    *) echo "$name: ERROR (typecheck produced no explicit proof result)"; fail=1; return ;;
  esac
  if [ "$BEND_RC" -ne 0 ]; then
    echo "$name: ERROR (typecheck exited $BEND_RC without a prover crash/timeout classification)"
    fail=1
    return
  fi

  run_bend "$d" PROOF.bend
  if why=$(prover_error "$BEND_RC" "$BEND_OUT"); then
    echo "$name: ERROR (proof $why)"
    fail=1
    return
  fi
  local got
  case "$BEND_OUT" in
    *"ALL PROOFS CHECK"*)
      if [ "$BEND_RC" -ne 0 ]; then
        echo "$name: ERROR (proof printed success but exited $BEND_RC)"
        fail=1
        return
      fi
      got=SURVIVED
      ;;
    *"SOME PROOFS FAIL"*) got=KILLED ;;
    *) echo "$name: ERROR (proof produced no explicit proof result)"; fail=1; return ;;
  esac
  echo "$name: $got (expected $expect)"
  [ "$got" = "$expect" ] || fail=1
}
# --- non-equivalent mutants: must be KILLED ---------------------------------------------------------------------
run_mut M1_flag_ge        's/  Nat.is_gt(d, 0n)/  Nat.is_ge(d, 0n)/'
run_mut M2_level_collide  '/case Verified{}:/{n;s/6n/5n/}'
run_mut M3_assert_flip    '/case True{}:/{n;s/      6n/      2n/}'
run_mut M4_decode_swap    '/      match cyclic:/{n;n;s/Local{}/Cyclic{}/}'
run_mut M5_shape_2x2      's/Edge{u, v, 1n, Shape{1n, 2n}, Shape{1n, 2n}}/Edge{u, v, 1n, Shape{2n, 2n}, Shape{1n, 2n}}/'
run_mut M6_drop_tail      's/      identity_encode1(d, h) <> identity_encode(d, t)/      identity_encode1(d, h) <> Nil{}/'
run_mut M7_selfloop_ok    's/Bool.not(Nat.is_eq(u, v))/True{}/'
run_mut M8_threshold_0    's/^  50n$/  0n/'
run_mut M9_absdiff_half   's/  Nat.add(Nat.sub(a, b), Nat.sub(b, a))/  Nat.sub(a, b)/'
run_mut M10_refuted_level '/case Refuted{}:/{n;s/0n/1n/}'
run_mut M11_v_unchecked   's/Nat.is_lt(u, n), Nat.is_lt(v, n)/Nat.is_lt(u, n), Nat.is_lt(u, n)/'                 # reviewer S9
run_mut M12_search_7      '/case SearchVerified{}:/{n;s/4n/7n/}'                                                   # reviewer S1
run_mut M13_partly_9      '/case Partly{}:/{n;s/5n/9n/}'                                                           # reviewer S13
run_mut M14_no_sq_related 's/  sq(absdiff(level(a), level(b)))/  absdiff(level(a), level(b))/'                     # reviewer S2
run_mut M15_no_sq_claim   's/  sq(absdiff(level(source), assert_level(assertive)))/  absdiff(level(source), assert_level(assertive))/'  # reviewer S3
run_mut M16_has_skip_head 's/          Bool.or(Label.eq(edge, k), Flags.has(t, k))/          Flags.has(t, k)/'    # reviewer S6
run_mut M17_keep_swapped  '/^def Flags.keep/,/^def Flags.new/{s/      rest$/      TMP_/;s/      f <> rest$/      rest/;s/      TMP_$/      f <> rest/}'   # reviewer S7
run_mut M18_new_drop_tail 's/Flags.keep(Flags.has(prev, edge), Flag{edge, discord}, Flags.new(prev, t))/Flags.keep(Flags.has(prev, edge), Flag{edge, discord}, Nil{})/'  # reviewer S12
run_mut M19_exact_thr_0   's/decode_go(zero, Nat.is_gt(harm_pm, THRESHOLD()), Nat.is_gt(exact_pm, THRESHOLD()))/decode_go(zero, Nat.is_gt(harm_pm, THRESHOLD()), Nat.is_gt(exact_pm, 0n))/'  # reviewer S15
run_mut M20_label_ignore_kind 's/Bool.and(Bool.and(Nat.is_eq(ka, kb), Nat.is_eq(ua, ub)), Nat.is_eq(va, vb))/Bool.and(Bool.and(True{}, Nat.is_eq(ua, ub)), Nat.is_eq(va, vb))/'   # label key must see kind
run_mut M21_label_ignore_u    's/Bool.and(Bool.and(Nat.is_eq(ka, kb), Nat.is_eq(ua, ub)), Nat.is_eq(va, vb))/Bool.and(Bool.and(Nat.is_eq(ka, kb), True{}), Nat.is_eq(va, vb))/'   # label key must see u
run_mut M22_label_ignore_v    's/Bool.and(Bool.and(Nat.is_eq(ka, kb), Nat.is_eq(ua, ub)), Nat.is_eq(va, vb))/Bool.and(Bool.and(Nat.is_eq(ka, kb), Nat.is_eq(ua, ub)), True{})/'   # label key must see v
run_mut M23_topic_dim_2       '/    case Topic{}:/{n;s/      1n/      2n/}'                                                        # fill stalk of a topic is 1-dim
run_mut M24_fill_rows_swapped  's/Edge{u, v, 1n, Shape{1n, dim_of(ku)}, Shape{1n, dim_of(kv)}}/Edge{u, v, 1n, Shape{1n, dim_of(kv)}, Shape{1n, dim_of(ku)}}/'   # fu reads the u end, fv the v end
run_mut M25_subset_no_has     's/          Bool.and(Flags.has(ys, edge), Flags.subset(t, ys))/          Flags.subset(t, ys)/'   # subset must look labels up
run_mut M26_keep_ignores_seen '/^def Flags.keep/,/^def Flags.new/{s/      rest$/      f <> rest/}'   # Δ8: a flag whose label is in prev must be dropped
run_mut M27_new_invents_label 's/Flags.keep(Flags.has(prev, edge), Flag{edge, discord}, Flags.new(prev, t))/Flags.keep(Flags.has(prev, edge), Flag{Label{0n, 0n, 0n}, discord}, Flags.new(prev, t))/'  # Δ9: new may only keep flags of cur
# --- equivalent mutants: must SURVIVE (signed note in MUTATION.md) ------------------------------------------------
run_mut E1_flag_noteq     's/  Nat.is_gt(d, 0n)/  Bool.not(Nat.is_eq(d, 0n))/' SURVIVED                           # reviewer E1: d > 0 ⇔ d ≠ 0 on Nat
exit $fail
