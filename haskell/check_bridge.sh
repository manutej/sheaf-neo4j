#!/usr/bin/env bash
# Compare bridge A outputs (Bend vs Haskell). Passes only if Bend output has
# exactly the seven expected lines (one per prefix) and Haskell output matches.
set -uo pipefail
if [ "$#" -lt 2 ]; then
  echo "usage: check_bridge.sh <bend.out> <hs.out> [bridge.diff]" >&2
  exit 2
fi
bend_out="$1"
hs_out="$2"
diff_out="${3:-$(mktemp)}"
cleanup_diff=0
if [ "$#" -lt 3 ]; then cleanup_diff=1; fi

expected=$(printf '%s\n' agents agents_ok decode diff_new fill memory memory_ok)
nlines=$(awk 'END{print NR}' "$bend_out" 2>/dev/null || echo 0)
got=$(awk -F: 'NF>=2 {print $1}' "$bend_out" 2>/dev/null | sort)

if [ "$nlines" -ne 7 ] || [ "$got" != "$expected" ]; then
  echo "BRIDGE-A: MISSING LINES (expected 7 lines for memory,memory_ok,agents,agents_ok,decode,fill,diff_new; got $nlines)"
  [ "$cleanup_diff" -eq 1 ] && rm -f "$diff_out"
  exit 1
fi

if diff -u "$bend_out" "$hs_out" > "$diff_out"; then
  echo "BRIDGE-A: identical ($(wc -l < "$hs_out") lines)"
  rc=0
else
  echo "BRIDGE-A: DIFFERS"
  cat "$diff_out"
  rc=1
fi
[ "$cleanup_diff" -eq 1 ] && rm -f "$diff_out"
exit $rc
