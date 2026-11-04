# PROOF.bend — proofs of LAWS.bend. `bend PROOF.bend` is the gate (ALL PROOFS CHECK), `bend PROOF.bend --verdict`
# rechecks every proof with the Lean-formalised BendTT kernel.
import Base
import ./Sheaf.bend as S
import ./LAWS.bend as L

# ---------------------------------------------------------------------------------------------- lemmas
law and_true_r:
  for x: Bool
  {Bool.and(x, True{}) == x : Bool}

def and_true_r(x):
  match x:
    case True{}:
      {==}
    case False{}:
      {==}

law and_false_r:
  for x: Bool
  {Bool.and(x, False{}) == False{} : Bool}

def and_false_r(x):
  match x:
    case True{}:
      {==}
    case False{}:
      {==}

# one memory edge: the encoded edge is valid exactly when its endpoints are (the shapes 1x2 on 2-dim stalks check)
law memory_encode1_sound:
  for +n: Nat
  for e: S.MemEdge
  {S.Edge.ok(n, 2n, S.memory_encode1(e)) == S.MemEdge.ok(n, e) : Bool}

def memory_encode1_sound(n, e):
  match e:
    case S.MemEdge{u, v, kind}:
      and_true_r(S.ends_ok(u, v, n))

law nat_eq_refl:
  for +d: Nat
  {Nat.is_eq(d, d) == True{} : Bool}

def nat_eq_refl(d):
  match d:
    case 0n:
      {==}
    case 1n+p:
      nat_eq_refl(p)

# one identity edge: shapes d x d on d-dim stalks with de = d check for every d
law identity_encode1_sound:
  for +n: Nat
  for +d: Nat
  for p: S.Link
  {S.Edge.ok(n, d, S.identity_encode1(d, p)) == S.Link.ok(n, p) : Bool}

def identity_encode1_sound(n, d, p):
  match p:
    case S.Link{u, v}:
      %Equal.sym(Bool, Nat.is_eq(d, d), True{}, nat_eq_refl(d)) : {Bool.and(S.ends_ok(u, v, n), Bool.and(Bool.and(_, _), Bool.and(_, _))) == S.ends_ok(u, v, n) : Bool}
      and_true_r(S.ends_ok(u, v, n))

# --------------------------------------------------------------------------------------- L1 / L2 (soundness)
def L.memory_encode_sound(n, es):
  match es:
    case Nil{}:
      {==}
    case Con{h, t}:
      %Equal.sym(Bool, S.Edge.ok(n, 2n, S.memory_encode1(h)), S.MemEdge.ok(n, h), memory_encode1_sound(n, h)) : {Bool.and(_, S.Edges.ok(n, 2n, S.memory_encode(t))) == Bool.and(S.MemEdge.ok(n, h), S.MemEdges.ok(n, t)) : Bool}
      %Equal.sym(Bool, S.Edges.ok(n, 2n, S.memory_encode(t)), S.MemEdges.ok(n, t), L.memory_encode_sound(n, t)) : {Bool.and(S.MemEdge.ok(n, h), _) == Bool.and(S.MemEdge.ok(n, h), S.MemEdges.ok(n, t)) : Bool}
      {==}

def L.identity_encode_sound(n, d, ps):
  match ps:
    case Nil{}:
      {==}
    case Con{h, t}:
      %Equal.sym(Bool, S.Edge.ok(n, d, S.identity_encode1(d, h)), S.Link.ok(n, h), identity_encode1_sound(n, d, h)) : {Bool.and(_, S.Edges.ok(n, d, S.identity_encode(d, t))) == Bool.and(S.Link.ok(n, h), S.Links.ok(n, t)) : Bool}
      %Equal.sym(Bool, S.Edges.ok(n, d, S.identity_encode(d, t)), S.Links.ok(n, t), L.identity_encode_sound(n, d, t)) : {Bool.and(S.Link.ok(n, h), _) == Bool.and(S.Link.ok(n, h), S.Links.ok(n, t)) : Bool}
      {==}

# ------------------------------------------------------------------------------------------ L3 (lengths)
def L.memory_encode_length(es):
  match es:
    case Nil{}:
      {==}
    case Con{h, t}:
      %Equal.sym(Nat, List.length(&2, S.Edge, S.memory_encode(t)), List.length(&2, S.MemEdge, t), L.memory_encode_length(t)) : {1n+_ == 1n+List.length(&2, S.MemEdge, t) : Nat}
      {==}

def L.identity_encode_length(d, ps):
  match ps:
    case Nil{}:
      {==}
    case Con{h, t}:
      %Equal.sym(Nat, List.length(&2, S.Edge, S.identity_encode(d, t)), List.length(&2, S.Link, t), L.identity_encode_length(d, t)) : {1n+_ == 1n+List.length(&2, S.Link, t) : Nat}
      {==}

# ------------------------------------------------------------------------------------------ L4–L7 (verdict)
def L.decode_zero_is_consistent(e, h):
  {==}

def L.decode_cyclic(h, hp):
  %Equal.sym(Bool, Nat.is_gt(h, 50n), True{}, hp) : {S.decode_go(False{}, _, False{}) == S.Cyclic{} : S.Verdict}
  {==}

def L.decode_local(e, h, hp):
  %Equal.sym(Bool, Nat.is_gt(h, 50n), False{}, hp) : {S.decode_go(False{}, _, Nat.is_gt(e, 50n)) == S.Local{} : S.Verdict}
  {==}

def L.decode_mixed(e, ep, h, hp):
  %Equal.sym(Bool, Nat.is_gt(e, 50n), True{}, ep) : {S.decode_go(False{}, Nat.is_gt(h, 50n), _) == S.Mixed{} : S.Verdict}
  %Equal.sym(Bool, Nat.is_gt(h, 50n), True{}, hp) : {S.decode_go(False{}, _, True{}) == S.Mixed{} : S.Verdict}
  {==}

# ------------------------------------------------------------------------- L8–L10 (detection contract, all cases)
def L.flag_iff_status_differs(a, b):
  match a:
    case S.Verified{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Partly{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.SearchVerified{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Claimed{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Unverified{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.NotFound{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Refuted{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}

def L.claim_flag_rule(src, a):
  match src:
    case S.Verified{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}
    case S.Partly{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}
    case S.SearchVerified{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}
    case S.Claimed{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}
    case S.Unverified{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}
    case S.NotFound{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}
    case S.Refuted{}:
      match a:
        case True{}:
          {==}
        case False{}:
          {==}

def L.equal_status_never_flags(a):
  match a:
    case S.Verified{}:
      {==}
    case S.Partly{}:
      {==}
    case S.SearchVerified{}:
      {==}
    case S.Claimed{}:
      {==}
    case S.Unverified{}:
      {==}
    case S.NotFound{}:
      {==}
    case S.Refuted{}:
      {==}

# ---------------------------------------------------------------- L11–L13 (laws added after layer-0 mutation testing)
def L.level_injective(a, b):
  match a:
    case S.Verified{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Partly{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.SearchVerified{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Claimed{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Unverified{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.NotFound{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}
    case S.Refuted{}:
      match b:
        case S.Verified{}:
          {==}
        case S.Partly{}:
          {==}
        case S.SearchVerified{}:
          {==}
        case S.Claimed{}:
          {==}
        case S.Unverified{}:
          {==}
        case S.NotFound{}:
          {==}
        case S.Refuted{}:
          {==}

def L.assert_level_pinned():
  {==}

def L.hedged_level_pinned():
  {==}

def L.no_self_loop(u, n):
  %Equal.sym(Bool, Nat.is_eq(u, u), True{}, nat_eq_refl(u)) : {Bool.and(Bool.and(Nat.is_lt(u, n), Nat.is_lt(u, n)), Bool.not(_)) == False{} : Bool}
  and_false_r(Bool.and(Nat.is_lt(u, n), Nat.is_lt(u, n)))

# ------------------------------------------------------------------------------------------------ main
# A runnable witness for the differential test: encodes a fixed memory graph and a fixed agent graph, prints the
# encoded edges (compared byte-for-byte with tool/adapters.py by experiments/differential.py) and a verdict table.
def demo_memory() -> List<&2, S.MemEdge>:
  [S.MemEdge{0n, 3n, S.ClaimOf{}}, S.MemEdge{3n, 5n, S.About{}}, S.MemEdge{1n, 2n, S.SameSlug{}}, S.MemEdge{0n, 1n, S.Related{}}]

def demo_links() -> List<&2, S.Link>:
  [S.Link{0n, 1n}, S.Link{1n, 2n}, S.Link{2n, 0n}, S.Link{0n, 3n}]
def demo_fill() -> List<&2, S.FillEdge>:
  [S.FillEdge{0n, S.Item{}, 4n, S.Topic{}}, S.FillEdge{4n, S.Topic{}, 2n, S.Item{}}, S.FillEdge{1n, S.Item{}, 3n, S.Item{}}]

def demo_prev() -> List<&2, S.Flag>:
  [S.Flag{S.Label{0n, 0n, 1n}, 4n}, S.Flag{S.Label{4n, 0n, 3n}, 16n}, S.Flag{S.Label{2n, 3n, 5n}, 1n}]

def demo_cur() -> List<&2, S.Flag>:
  [S.Flag{S.Label{4n, 0n, 3n}, 36n}, S.Flag{S.Label{1n, 1n, 2n}, 9n}, S.Flag{S.Label{0n, 0n, 1n}, 4n}, S.Flag{S.Label{2n, 5n, 3n}, 1n}]


def main() -> IO(Unit):
  do IO<Unit>:
    IO.print("memory:" ++ S.Edges.show(S.memory_encode(demo_memory())))
    IO.print("memory_ok:" ++ Bool.show(S.USpec.ok(S.memory_spec(6n, demo_memory()))))
    IO.print("agents:" ++ S.Edges.show(S.identity_encode(2n, demo_links())))
    IO.print("agents_ok:" ++ Bool.show(S.USpec.ok(S.agents_spec(4n, 2n, demo_links()))))
    IO.print("decode:" ++ S.Verdict.show(S.decode(True{}, 900n, 100n)) ++ "," ++ S.Verdict.show(S.decode(False{}, 1000n, 0n)) ++ "," ++ S.Verdict.show(S.decode(False{}, 0n, 1000n)) ++ "," ++ S.Verdict.show(S.decode(False{}, 835n, 165n)))
    IO.print("fill:" ++ S.Edges.show(S.fill_encode(demo_fill())))
    IO.print("diff_new:" ++ Nat.show(List.length(&2, S.Flag, S.Flags.new(demo_prev(), demo_cur()))) ++ "," ++ Bool.show(S.Flags.subset(demo_prev(), demo_cur())) ++ "," ++ Bool.show(S.Flags.disjoint(S.Flags.new(demo_prev(), demo_cur()), demo_prev())))

# ------------------------------------------------------------------- interface law I-1 (compose witness V1 ∘ L1)
def L.validated_encodes_valid(n, es, ok):
  %Equal.sym(Bool, S.Edges.ok(n, 2n, S.memory_encode(es)), S.MemEdges.ok(n, es), L.memory_encode_sound(n, es)) : {_ == True{} : Bool}
  ok

# Δ3 is immediate; Δ2 stays an open claim (needs a membership lemma) — the gate reports it as such.
def L.diff_empty_cur(prev):
  {==}

# ================================================ laws added after the adversarial reviews ====================
law and_true_l:
  for a: Bool
  for b: Bool
  for ok: {Bool.and(a, b) == True{} : Bool}
  {a == True{} : Bool}

def and_true_l(a, b, ok):
  match a:
    case True{}:
      {==}
    case False{}:
      match b:
        case True{}:
          ok
        case False{}:
          ok

law and_true_rr:
  for a: Bool
  for b: Bool
  for ok: {Bool.and(a, b) == True{} : Bool}
  {b == True{} : Bool}

def and_true_rr(a, b, ok):
  match a:
    case True{}:
      ok
    case False{}:
      match b:
        case True{}:
          {==}
        case False{}:
          ok

def L.ends_in_range_u(u, v, n, ok):
  and_true_l(Nat.is_lt(u, n), Nat.is_lt(v, n), and_true_l(Bool.and(Nat.is_lt(u, n), Nat.is_lt(v, n)), Bool.not(Nat.is_eq(u, v)), ok))

def L.ends_in_range_v(u, v, n, ok):
  and_true_rr(Nat.is_lt(u, n), Nat.is_lt(v, n), and_true_l(Bool.and(Nat.is_lt(u, n), Nat.is_lt(v, n)), Bool.not(Nat.is_eq(u, v)), ok))

def L.level_verified():
  {==}
def L.level_partly():
  {==}
def L.level_search():
  {==}
def L.level_claimed():
  {==}
def L.level_unverified():
  {==}
def L.level_notfound():
  {==}
def L.level_refuted():
  {==}
def L.discord_magnitude_related():
  {==}
def L.discord_magnitude_claim():
  {==}
def L.discord_magnitude_one():
  {==}
def L.decode_boundary_mixed():
  {==}
def L.decode_boundary_cyclic():
  {==}
def L.decode_boundary_local():
  {==}

def L.diff_empty_prev(cur):
  match cur:
    case Nil{}:
      {==}
    case Con{h, t}:
      match h:
        case S.Flag{edge, discord}:
          %Equal.sym(List<&2, S.Flag>, S.Flags.new(Nil{}, t), t, L.diff_empty_prev(t)) : {S.Flag{edge, discord} <> _ == S.Flag{edge, discord} <> t : List<&2, S.Flag>}
          {==}

# ================================================ node 1.9 on label keys (Δ2, Δ5–Δ7) ===========================
law label_eq_refl:
  for +k: S.Label
  {S.Label.eq(k, k) == True{} : Bool}

def label_eq_refl(k):
  match k:
    case S.Label{+kind, +u, +v}:
      %Equal.sym(Bool, Nat.is_eq(kind, kind), True{}, nat_eq_refl(kind)) : {Bool.and(Bool.and(_, Nat.is_eq(u, u)), Nat.is_eq(v, v)) == True{} : Bool}
      %Equal.sym(Bool, Nat.is_eq(u, u), True{}, nat_eq_refl(u)) : {Bool.and(Bool.and(True{}, _), Nat.is_eq(v, v)) == True{} : Bool}
      %Equal.sym(Bool, Nat.is_eq(v, v), True{}, nat_eq_refl(v)) : {Bool.and(Bool.and(True{}, True{}), _) == True{} : Bool}
      {==}

def L.has_head(k, d, t):
  %Equal.sym(Bool, S.Label.eq(k, k), True{}, label_eq_refl(k)) : {Bool.or(_, S.Flags.has(t, k)) == True{} : Bool}
  {==}

law or_true_r:
  for x: Bool
  {Bool.or(x, True{}) == True{} : Bool}

def or_true_r(x):
  match x:
    case True{}:
      {==}
    case False{}:
      {==}

# membership is monotone under cons
law has_weaken:
  for f: S.Flag
  for +b: List<&2, S.Flag>
  for +k: S.Label
  for hk: {S.Flags.has(b, k) == True{} : Bool}
  {S.Flags.has(f <> b, k) == True{} : Bool}

def has_weaken(f, b, k, hk):
  match f:
    case S.Flag{+edge, discord}:
      %Equal.sym(Bool, S.Flags.has(b, k), True{}, hk) : {Bool.or(S.Label.eq(edge, k), _) == True{} : Bool}
      or_true_r(S.Label.eq(edge, k))

# subset is monotone under cons on the right
law subset_weaken:
  for xs: List<&2, S.Flag>
  for +f: S.Flag
  for +b: List<&2, S.Flag>
  for +sub: {S.Flags.subset(xs, b) == True{} : Bool}
  {S.Flags.subset(xs, f <> b) == True{} : Bool}

def subset_weaken(xs, f, b, sub):
  match xs:
    case Nil{}:
      {==}
    case Con{h, +t}:
      match h:
        case S.Flag{+edge, discord}:
          %Equal.sym(Bool, S.Flags.has(f <> b, edge), True{}, has_weaken(f, b, edge, and_true_l(S.Flags.has(b, edge), S.Flags.subset(t, b), sub))) : {Bool.and(_, S.Flags.subset(t, f <> b)) == True{} : Bool}
          %Equal.sym(Bool, S.Flags.subset(t, f <> b), True{}, subset_weaken(t, f, b, and_true_rr(S.Flags.has(b, edge), S.Flags.subset(t, b), sub))) : {Bool.and(True{}, _) == True{} : Bool}
          {==}

law subset_refl:
  for +a: List<&2, S.Flag>
  {S.Flags.subset(a, a) == True{} : Bool}

def subset_refl(a):
  match a:
    case Nil{}:
      {==}
    case Con{h, +t}:
      match h:
        case S.Flag{+edge, +discord}:
          %Equal.sym(Bool, S.Flags.has(S.Flag{edge, discord} <> t, edge), True{}, L.has_head(edge, discord, t)) : {Bool.and(_, S.Flags.subset(t, S.Flag{edge, discord} <> t)) == True{} : Bool}
          %Equal.sym(Bool, S.Flags.subset(t, S.Flag{edge, discord} <> t), True{}, subset_weaken(t, S.Flag{edge, discord}, t, subset_refl(t))) : {Bool.and(True{}, _) == True{} : Bool}
          {==}

def L.diff_subset_empty(prev, cur, sub):
  match cur:
    case Nil{}:
      {==}
    case Con{h, +t}:
      match h:
        case S.Flag{+edge, +discord}:
          %Equal.sym(Bool, S.Flags.has(prev, edge), True{}, and_true_l(S.Flags.has(prev, edge), S.Flags.subset(t, prev), sub)) : {S.Flags.keep(_, S.Flag{edge, discord}, S.Flags.new(prev, t)) == Nil{} : List<&2, S.Flag>}
          L.diff_subset_empty(prev, t, and_true_rr(S.Flags.has(prev, edge), S.Flags.subset(t, prev), sub))

def L.diff_self_empty(a):
  L.diff_subset_empty(a, a, subset_refl(a))

def L.label_eq_kind(ka, kb, u, v):
  %Equal.sym(Bool, Nat.is_eq(u, u), True{}, nat_eq_refl(u)) : {Bool.and(Bool.and(Nat.is_eq(ka, kb), _), Nat.is_eq(v, v)) == Nat.is_eq(ka, kb) : Bool}
  %Equal.sym(Bool, Nat.is_eq(v, v), True{}, nat_eq_refl(v)) : {Bool.and(Bool.and(Nat.is_eq(ka, kb), True{}), _) == Nat.is_eq(ka, kb) : Bool}
  %Equal.sym(Bool, Bool.and(Nat.is_eq(ka, kb), True{}), Nat.is_eq(ka, kb), and_true_r(Nat.is_eq(ka, kb))) : {Bool.and(_, True{}) == Nat.is_eq(ka, kb) : Bool}
  and_true_r(Nat.is_eq(ka, kb))

def L.label_eq_u(k, ua, ub, v):
  %Equal.sym(Bool, Nat.is_eq(k, k), True{}, nat_eq_refl(k)) : {Bool.and(Bool.and(_, Nat.is_eq(ua, ub)), Nat.is_eq(v, v)) == Nat.is_eq(ua, ub) : Bool}
  %Equal.sym(Bool, Nat.is_eq(v, v), True{}, nat_eq_refl(v)) : {Bool.and(Bool.and(True{}, Nat.is_eq(ua, ub)), _) == Nat.is_eq(ua, ub) : Bool}
  and_true_r(Nat.is_eq(ua, ub))

def L.label_eq_v(k, u, va, vb):
  %Equal.sym(Bool, Nat.is_eq(k, k), True{}, nat_eq_refl(k)) : {Bool.and(Bool.and(_, Nat.is_eq(u, u)), Nat.is_eq(va, vb)) == Nat.is_eq(va, vb) : Bool}
  %Equal.sym(Bool, Nat.is_eq(u, u), True{}, nat_eq_refl(u)) : {Bool.and(Bool.and(True{}, _), Nat.is_eq(va, vb)) == Nat.is_eq(va, vb) : Bool}
  {==}

# node 1.9 diff · helper for Δ8: keeping or dropping a flag by its has-in-prev bit preserves disjointness from prev
# (seen = Flags.has(prev, label of f); rest already disjoint from prev)
law keep_disjoint:
  for seen: Bool
  for +edge: S.Label
  for discord: Nat
  for +rest: List<&2, S.Flag>
  for +prev: List<&2, S.Flag>
  for hseen: {S.Flags.has(prev, edge) == seen : Bool}
  for hrest: {S.Flags.disjoint(rest, prev) == True{} : Bool}
  {S.Flags.disjoint(S.Flags.keep(seen, S.Flag{edge, discord}, rest), prev) == True{} : Bool}

def keep_disjoint(seen, edge, discord, rest, prev, hseen, hrest):
  match seen:
    case True{}:
      hrest
    case False{}:
      # rewrite has(prev, edge) to False so Bool.not(_) reduces to True and the goal becomes hrest
      %Equal.sym(Bool, S.Flags.has(prev, edge), False{}, hseen) : {Bool.and(Bool.not(_), S.Flags.disjoint(rest, prev)) == True{} : Bool}
      hrest

def L.diff_new_disjoint(prev, cur):
  match cur:
    case Nil{}:
      {==}
    case Con{h, +t}:
      match h:
        case S.Flag{+edge, +discord}:
          keep_disjoint(S.Flags.has(prev, edge), edge, discord, S.Flags.new(prev, t), prev, {==}, L.diff_new_disjoint(prev, t))

# node 1.9 diff · helper for Δ9: keep(seen, f, rest) stays a subset of f <> t whenever rest is a subset of t
# (if f is kept, its label is found at the head of f <> t — has_head; if dropped, rest ⊆ t ⊆ f <> t — subset_weaken)
law keep_sub:
  for seen: Bool
  for +edge: S.Label
  for +discord: Nat
  for +rest: List<&2, S.Flag>
  for +t: List<&2, S.Flag>
  for hrest: {S.Flags.subset(rest, t) == True{} : Bool}
  {S.Flags.subset(S.Flags.keep(seen, S.Flag{edge, discord}, rest), S.Flag{edge, discord} <> t) == True{} : Bool}

def keep_sub(seen, edge, discord, rest, t, hrest):
  match seen:
    case True{}:
      subset_weaken(rest, S.Flag{edge, discord}, t, hrest)
    case False{}:
      # rewrite has(f <> t, edge) to True (f's label is at the head) so the goal becomes subset(rest, f <> t)
      %Equal.sym(Bool, S.Flags.has(S.Flag{edge, discord} <> t, edge), True{}, L.has_head(edge, discord, t)) : {Bool.and(_, S.Flags.subset(rest, S.Flag{edge, discord} <> t)) == True{} : Bool}
      subset_weaken(rest, S.Flag{edge, discord}, t, hrest)

def L.diff_new_sub_cur(prev, cur):
  match cur:
    case Nil{}:
      {==}
    case Con{h, +t}:
      match h:
        case S.Flag{+edge, +discord}:
          keep_sub(S.Flags.has(prev, edge), edge, discord, S.Flags.new(prev, t), t, L.diff_new_sub_cur(prev, t))

# ================================================ node 1.3.2 fill encoder (L1', L3') ============================
def L.fill_encode1_sound(n, u, v, ku, kv):
  match ku:
    case S.Topic{}:
      match kv:
        case S.Topic{}:
          and_true_r(S.ends_ok(u, v, n))
        case S.Item{}:
          and_true_r(S.ends_ok(u, v, n))
    case S.Item{}:
      match kv:
        case S.Topic{}:
          and_true_r(S.ends_ok(u, v, n))
        case S.Item{}:
          and_true_r(S.ends_ok(u, v, n))

def L.fill_encode_length(es):
  match es:
    case Nil{}:
      {==}
    case Con{h, t}:
      %Equal.sym(Nat, List.length(&2, S.Edge, S.fill_encode(t)), List.length(&2, S.FillEdge, t), L.fill_encode_length(t)) : {1n+_ == 1n+List.length(&2, S.FillEdge, t) : Nat}
      {==}

def L.dim_topic():
  {==}
def L.dim_item():
  {==}
