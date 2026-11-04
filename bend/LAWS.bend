# LAWS.bend — what the sheaf product layer must never break. Human-owned; proofs live in PROOF.bend.
import Base
import ./Sheaf.bend as S

# L1. The memory encoder emits a structurally valid spec exactly when its input endpoints are valid:
#     every encoded edge has endpoints < n, no self-loop, Fu and Fv of shape 1 x 2 on 2-dim stalks.
law memory_encode_sound:
  for +n: Nat
  for es: List<&2, S.MemEdge>
  {S.Edges.ok(n, 2n, S.memory_encode(es)) == S.MemEdges.ok(n, es) : Bool}

# L2. The identity-map encoder (agents consensus, translation loops) is sound the same way, for every stalk dim d.
law identity_encode_sound:
  for +n: Nat
  for +d: Nat
  for ps: List<&2, S.Link>
  {S.Edges.ok(n, d, S.identity_encode(d, ps)) == S.Links.ok(n, ps) : Bool}

# L3. The encoders preserve the edge count (no edge is dropped or duplicated: the report's edge indices line up).
law memory_encode_length:
  for es: List<&2, S.MemEdge>
  {List.length(&2, S.Edge, S.memory_encode(es)) == List.length(&2, S.MemEdge, es) : Nat}

law identity_encode_length:
  for +d: Nat
  for ps: List<&2, S.Link>
  {List.length(&2, S.Edge, S.identity_encode(d, ps)) == List.length(&2, S.Link, ps) : Nat}

# L4. Verdict: a cochain with no energy is always "consistent", whatever the shares say.
law decode_zero_is_consistent:
  for e: Nat
  for h: Nat
  {S.decode(True{}, e, h) == S.Consistent{} : S.Verdict}

# L5. Verdict: with energy present, a material harmonic share and no material exact share is "cyclic".
law decode_cyclic:
  for h: Nat
  for hp: {Nat.is_gt(h, 50n) == True{} : Bool}
  {S.decode(False{}, 0n, h) == S.Cyclic{} : S.Verdict}

# L6. Verdict: with energy present and no material harmonic share, the verdict is "local" for every exact share.
law decode_local:
  for e: Nat
  for h: Nat
  for hp: {Nat.is_gt(h, 50n) == False{} : Bool}
  {S.decode(False{}, e, h) == S.Local{} : S.Verdict}

# L7. Verdict: both shares material is "mixed".
law decode_mixed:
  for e: Nat
  for ep: {Nat.is_gt(e, 50n) == True{} : Bool}
  for h: Nat
  for hp: {Nat.is_gt(h, 50n) == True{} : Bool}
  {S.decode(False{}, e, h) == S.Mixed{} : S.Verdict}

# L8. Detection contract, for EVERY pair of statuses: a related/same_slug/about/logged edge is flagged exactly when
#     the two statuses differ (R-DETECT-19: every differing pair scores >= 1.0 > 0.5, equal pairs score 0).
law flag_iff_status_differs:
  for a: S.Status
  for b: S.Status
  {S.flag(S.related_discord(a, b)) == Bool.not(S.Status.eq(a, b)) : Bool}

# L9. Detection contract for claim_of, for EVERY source status and assertiveness: an assertive claim is flagged
#     unless its source is verified; a hedged claim is flagged unless its source is unverified.
law claim_flag_rule:
  for src: S.Status
  for a: Bool
  {S.flag(S.claim_discord(src, a)) == Bool.not(Nat.is_eq(S.level(src), S.assert_level(a))) : Bool}

# L10. Equal statuses never flag (the no-false-positive half of L8, stated on its own).
law equal_status_never_flags:
  for a: S.Status
  {S.flag(S.related_discord(a, a)) == False{} : Bool}

# L11. level is injective: two statuses have equal levels exactly when they are the same status.
#      (Mutant that survived without it: Verified -> 5, colliding with Partly; L8 still held because Status.eq reads level.)
law level_injective:
  for a: S.Status
  for b: S.Status
  {S.Status.eq(a, b) == S.Status.same(a, b) : Bool}

# L12. Assertiveness is pinned to the status scale: assertive = verified, hedged = unverified.
#      (Mutant that survived without it: assert_level(True) -> 2; L9 is relative to assert_level.)
law assert_level_pinned:
  {S.assert_level(True{}) == S.level(S.Verified{}) : Nat}

law hedged_level_pinned:
  {S.assert_level(False{}) == S.level(S.Unverified{}) : Nat}

# L13. A self-loop is never a valid endpoint pair, for every node and every n.
#      (Mutant that survived without it: ends_ok dropped the u != v check; L1/L2 are relative to ends_ok.)
law no_self_loop:
  for +u: Nat
  for +n: Nat
  {S.ends_ok(u, u, n) == False{} : Bool}

# ---- interface laws (edges of the operad; see the Law ontology section of the spec) ----------------------------
# I-1. validate -> encode: once validation holds, the encoded spec is structurally valid (compose witness of V1 ∘ L1).
law validated_encodes_valid:
  for +n: Nat
  for es: List<&2, S.MemEdge>
  for ok: {S.MemEdges.ok(n, es) == True{} : Bool}
  {S.Edges.ok(n, 2n, S.memory_encode(es)) == True{} : Bool}

# ---- node 1.8 diff: open claims (stated, unproven; proofs are the next atom) ------------------------------------
# Δ3. Nothing is new against an empty current audit.
law diff_empty_cur:
  for prev: List<&2, S.Flag>
  {S.Flags.new(prev, Nil{}) == Nil{} : List<&2, S.Flag>}

# ======== laws added after the three adversarial reviews (2 Nov) ===============================================
# L14. Endpoints are in range: a valid endpoint pair has u < n AND v < n (review: a mutant checking u twice survived).
law ends_in_range_u:
  for +u: Nat
  for +v: Nat
  for +n: Nat
  for ok: {S.ends_ok(u, v, n) == True{} : Bool}
  {Nat.is_lt(u, n) == True{} : Bool}

law ends_in_range_v:
  for +u: Nat
  for +v: Nat
  for +n: Nat
  for ok: {S.ends_ok(u, v, n) == True{} : Bool}
  {Nat.is_lt(v, n) == True{} : Bool}

# L15. Level values are pinned (review: SearchVerified 4→7 and Partly 5→9 survived every law).
law level_verified:
  {S.level(S.Verified{}) == 6n : Nat}
law level_partly:
  {S.level(S.Partly{}) == 5n : Nat}
law level_search:
  {S.level(S.SearchVerified{}) == 4n : Nat}
law level_claimed:
  {S.level(S.Claimed{}) == 3n : Nat}
law level_unverified:
  {S.level(S.Unverified{}) == 2n : Nat}
law level_notfound:
  {S.level(S.NotFound{}) == 1n : Nat}
law level_refuted:
  {S.level(S.Refuted{}) == 0n : Nat}

# L16. Discord magnitude is the SQUARE of the level gap (review: dropping `sq` survived; the flag only sees > 0).
law discord_magnitude_related:
  {S.related_discord(S.Verified{}, S.Refuted{}) == 36n : Nat}
law discord_magnitude_claim:
  {S.claim_discord(S.Refuted{}, True{}) == 36n : Nat}
law discord_magnitude_one:
  {S.related_discord(S.Verified{}, S.Partly{}) == 1n : Nat}

# L17. The exact-share threshold is load-bearing (review: exact threshold 50→0 was a semantic survivor):
law decode_boundary_mixed:
  {S.decode(False{}, 51n, 51n) == S.Mixed{} : S.Verdict}
law decode_boundary_cyclic:
  {S.decode(False{}, 50n, 51n) == S.Cyclic{} : S.Verdict}
law decode_boundary_local:
  {S.decode(False{}, 51n, 50n) == S.Local{} : S.Verdict}

# Δ4. Against an empty baseline everything is new (review: three diff mutants survived Δ3 alone).
law diff_empty_prev:
  for cur: List<&2, S.Flag>
  {S.Flags.new(Nil{}, cur) == cur : List<&2, S.Flag>}

# Δ5. A flag's own label is found at the head.
law has_head:
  for +k: S.Label
  for d: Nat
  for t: List<&2, S.Flag>
  {S.Flags.has(S.Flag{k, d} <> t, k) == True{} : Bool}

# ======== node 1.9 diff on LABEL keys (closes HOLE-3; G4's compose witness) =====================================
# Δ2. Diffing an audit against itself yields no new flags — the baseline gate exits 0 on an unchanged corpus.
law diff_self_empty:
  for +a: List<&2, S.Flag>
  {S.Flags.new(a, a) == Nil{} : List<&2, S.Flag>}

# Δ6. Nothing of cur is new when every label of cur occurs in prev (the general form Δ2 is an instance of).
law diff_subset_empty:
  for +prev: List<&2, S.Flag>
  for cur: List<&2, S.Flag>
  for +sub: {S.Flags.subset(cur, prev) == True{} : Bool}
  {S.Flags.new(prev, cur) == Nil{} : List<&2, S.Flag>}

# Δ7. Label equality is decided by ALL THREE components (a mutant ignoring one would keep Δ2–Δ6 and merge two
#     distinct edges into one flag): with two components fixed, equality is equality of the third.
law label_eq_kind:
  for +ka: Nat
  for +kb: Nat
  for +u: Nat
  for +v: Nat
  {S.Label.eq(S.Label{ka, u, v}, S.Label{kb, u, v}) == Nat.is_eq(ka, kb) : Bool}

law label_eq_u:
  for +k: Nat
  for +ua: Nat
  for +ub: Nat
  for +v: Nat
  {S.Label.eq(S.Label{k, ua, v}, S.Label{k, ub, v}) == Nat.is_eq(ua, ub) : Bool}

law label_eq_v:
  for +k: Nat
  for +u: Nat
  for +va: Nat
  for +vb: Nat
  {S.Label.eq(S.Label{k, u, va}, S.Label{k, u, vb}) == Nat.is_eq(va, vb) : Bool}

# Δ8. Nothing `new` keeps has a label in prev: new(prev, cur) is disjoint from prev.
law diff_new_disjoint:
  for +prev: List<&2, S.Flag>
  for cur: List<&2, S.Flag>
  {S.Flags.disjoint(S.Flags.new(prev, cur), prev) == True{} : Bool}

# Δ9. `new` only keeps flags of cur (no flag is invented): every label of new(prev, cur) occurs in cur.
law diff_new_sub_cur:
  for +prev: List<&2, S.Flag>
  for +cur: List<&2, S.Flag>
  {S.Flags.subset(S.Flags.new(prev, cur), cur) == True{} : Bool}

# ======== node 1.3.2 encode_fill (F1' = L1 for the mixed-stalk encoder) ==========================================
# L1'. A fill-encoded edge is valid against its declared end dims exactly when its endpoints are valid, for every
#      choice of end kinds (topic 1-dim / item 2-dim): the row shapes 1 x dim(ku), 1 x dim(kv) always check.
law fill_encode1_sound:
  for +n: Nat
  for +u: Nat
  for +v: Nat
  for ku: S.NodeKind
  for kv: S.NodeKind
  {S.Edge.ok_at(n, S.dim_of(ku), S.dim_of(kv), S.fill_encode1(S.FillEdge{u, ku, v, kv})) == S.ends_ok(u, v, n) : Bool}

# L3'. The fill encoder preserves the edge count.
law fill_encode_length:
  for es: List<&2, S.FillEdge>
  {List.length(&2, S.Edge, S.fill_encode(es)) == List.length(&2, S.FillEdge, es) : Nat}

# L18. Fill stalk dims are pinned: topics carry s only, items carry (s, a). (L1' is relative to dim_of.)
law dim_topic:
  {S.dim_of(S.Topic{}) == 1n : Nat}
law dim_item:
  {S.dim_of(S.Item{}) == 2n : Nat}
