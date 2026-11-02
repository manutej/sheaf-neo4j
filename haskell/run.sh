#!/usr/bin/env bash
# Tier H gate: (1) every law id in bend/LAWS.bend has a Haskell property of the same id (and vice versa, minus the
# H-only laws); (2) all properties hold; (3) bridge A: Bend main() and Haskell Bridge print identical lines.
# Exit 1 on any failure. Needs ghc + QuickCheck (Ubuntu: apt-get install ghc libghc-quickcheck2-dev) and bend.
set -uo pipefail
cd "$(dirname "$0")"; fail=0; B="${BUILD:-$(mktemp -d)}"; mkdir -p "$B"
ghc -O0 -outputdir "$B" -o "$B/laws"   Laws.hs   Sheaf.hs >/dev/null || { echo "H: Laws.hs does not compile"; exit 1; }
ghc -O0 -outputdir "$B" -o "$B/bridge" Bridge.hs Sheaf.hs >/dev/null || { echo "H: Bridge.hs does not compile"; exit 1; }

# (1) law-id correspondence
grep -oE '^law [A-Za-z0-9_]+' ../bend/LAWS.bend | awk '{print $2}' | sort > "$B/bend.ids"
grep -oE '^law [A-Za-z0-9_]+' ../bend/OPEN.bend | awk '{print $2}' | sort > "$B/open.ids"
grep -oE '^  [,\[] \("[A-Za-z0-9_]+"' Laws.hs | grep -oE '"[^"]+"' | tr -d '"' | sort > "$B/hs.ids"
sort -u "$B/bend.ids" "$B/open.ids" > "$B/bend_all.ids"
missing=$(comm -23 "$B/bend_all.ids" "$B/hs.ids"); honly=$(comm -13 "$B/bend_all.ids" "$B/hs.ids")
[ -z "$missing" ] && echo "H-IDS: every Bend law (LAWS+OPEN) has a Haskell property" || { echo "H-IDS: MISSING in Haskell: $missing"; fail=1; }
echo "H-ONLY: $(echo $honly | tr '\n' ' ')"

# (2) properties
"$B/laws" || fail=1

# (3) bridge A
"$B/bridge" > "$B/hs.out"
(cd ../bend && timeout 600 bend PROOF.bend 2>/dev/null) | grep -E '^(memory|memory_ok|agents|agents_ok|decode|fill|diff_new):' > "$B/bend.out"
if diff -u "$B/bend.out" "$B/hs.out" > "$B/bridge.diff"; then echo "BRIDGE-A: identical ($(wc -l < "$B/hs.out") lines)"; else echo "BRIDGE-A: DIFFERS"; cat "$B/bridge.diff"; fail=1; fi
exit $fail
