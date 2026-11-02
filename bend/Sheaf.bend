# Sheaf.bend — the ABSTRACT data layer of the sheaf products, in Bend 2.
#
# What lives here: the structural part of a frontier-sheaf/v1 spec (stalk dims, edges, map SHAPES), the structural
# validity predicate the core enforces at parse time (endpoints in range, no self-loop, Fu is de x dim(u), Fv is
# de x dim(v)), the adapter ENCODERS for the uniform-stalk products (memory audit, agent consensus, translation
# loops) and the VERDICT decoder. Numbers (map entries, cochains, shares) are the Rust core's business: Bend has only
# F32 and nothing about floats is provable, so the decoder works on per-mille shares as Nat.
#
# LAWS.bend states what must hold; PROOF.bend proves it. tool/adapters.py mirrors these encoders for the runtime path
# and experiments/differential.py checks both agree on every experiment input.
import Base

# ---------------------------------------------------------------------------------------------------------- data
type Shape is Data:
  Shape{rows: Nat, cols: Nat}

# one edge of a v1 spec: endpoints, edge stalk dim, and the shapes of Fu / Fv
type Edge is Data:
  Edge{u: Nat, v: Nat, de: Nat, fu: Shape, fv: Shape}

# a uniform-stalk spec: n nodes of dim d
type USpec is Data:
  USpec{n: Nat, d: Nat, edges: List<&2, Edge>}

# ------------------------------------------------------------------------------------------------------- validity
# endpoints name existing nodes and differ (the core rejects self-loops: ComplexError::SelfLoop)
def ends_ok(+u: Nat, +v: Nat, +n: Nat) -> Bool:
  Bool.and(Bool.and(Nat.is_lt(u, n), Nat.is_lt(v, n)), Bool.not(Nat.is_eq(u, v)))

def shape_is(s: Shape, r: Nat, c: Nat) -> Bool:
  match s:
    case Shape{rows, cols}:
      Bool.and(Nat.is_eq(rows, r), Nat.is_eq(cols, c))

# Fu is de x d and Fv is de x d (uniform stalks)
def shapes_ok(+de: Nat, +d: Nat, fu: Shape, fv: Shape) -> Bool:
  Bool.and(shape_is(fu, de, d), shape_is(fv, de, d))

def Edge.ok(+n: Nat, +d: Nat, e: Edge) -> Bool:
  match e:
    case Edge{u, v, +de, fu, fv}:
      Bool.and(ends_ok(u, v, n), shapes_ok(de, d, fu, fv))

def Edges.ok(+n: Nat, +d: Nat, es: List<&2, Edge>) -> Bool:
  match es:
    case Nil{}:
      True{}
    case Con{h, t}:
      Bool.and(Edge.ok(n, d, h), Edges.ok(n, d, t))

def USpec.ok(s: USpec) -> Bool:
  match s:
    case USpec{+n, +d, edges}:
      Edges.ok(n, d, edges)

# ------------------------------------------------------------------------------------ product 1: memory audit
# edge kinds of the memory contract (SPEC v1.18 R-TYPE-03)
type MemKind is Data:
  Related{}
  SameSlug{}
  About{}
  Logged{}
  ClaimOf{}

type MemEdge is Data:
  MemEdge{u: Nat, v: Nat, kind: MemKind}

def MemEdge.ok(+n: Nat, e: MemEdge) -> Bool:
  match e:
    case MemEdge{u, v, kind}:
      ends_ok(u, v, n)

def MemEdges.ok(+n: Nat, es: List<&2, MemEdge>) -> Bool:
  match es:
    case Nil{}:
      True{}
    case Con{h, t}:
      Bool.and(MemEdge.ok(n, h), MemEdges.ok(n, t))

# stalk (s, a) in R^2 per node, edge stalk R^1: every memory edge is a 1x2 row on each side
# (related/same_slug/about/logged read s on both ends; claim_of reads s on the source and a on the claim)
def memory_encode1(e: MemEdge) -> Edge:
  match e:
    case MemEdge{u, v, kind}:
      Edge{u, v, 1n, Shape{1n, 2n}, Shape{1n, 2n}}

def memory_encode(es: List<&2, MemEdge>) -> List<&2, Edge>:
  match es:
    case Nil{}:
      Nil{}
    case Con{h, t}:
      memory_encode1(h) <> memory_encode(t)

def memory_spec(n: Nat, es: List<&2, MemEdge>) -> USpec:
  USpec{n, 2n, memory_encode(es)}

# ------------------------------------------------------------------- product 1 · node 1.3.2: the FILL encoder
# The fill pass gives topics a 1-dim stalk (s only) and everything else the (s, a) stalk, so an edge row is 1x1 on a
# topic end and 1x2 elsewhere. The runtime resolves each endpoint's kind from the node table (N2); here the kind
# travels with the endpoint, so soundness is stated per edge against the DECLARED dims (Edge.ok_at).
type NodeKind is Data:
  Topic{}
  Item{}

def dim_of(k: NodeKind) -> Nat:
  match k:
    case Topic{}:
      1n
    case Item{}:
      2n

type FillEdge is Data:
  FillEdge{u: Nat, ku: NodeKind, v: Nat, kv: NodeKind}

# validity against per-end dims du, dv (the mixed-stalk form of Edge.ok)
def Edge.ok_at(+n: Nat, +du: Nat, +dv: Nat, e: Edge) -> Bool:
  match e:
    case Edge{u, v, +de, fu, fv}:
      Bool.and(ends_ok(u, v, n), Bool.and(shape_is(fu, de, du), shape_is(fv, de, dv)))

def fill_encode1(e: FillEdge) -> Edge:
  match e:
    case FillEdge{u, ku, v, kv}:
      Edge{u, v, 1n, Shape{1n, dim_of(ku)}, Shape{1n, dim_of(kv)}}

def fill_encode(es: List<&2, FillEdge>) -> List<&2, Edge>:
  match es:
    case Nil{}:
      Nil{}
    case Con{h, t}:
      fill_encode1(h) <> fill_encode(t)


# ------------------------------------------------------------------------ product 1: the detection contract
# Status levels (SPEC v1.18 R-DETECT-19) in QUARTER units shifted by +2 so every level is a Nat:
#   verified 4 (=1.0) · partly 3 (=.75) · search 2 (=.5) · claimed 1 (=.25) · unverified 0 · not found -1 · refuted -2
# With gain g = 4, g*s is an integer, so discord g^2 (s_u - s_v)^2 = (level_u - level_v)^2 EXACTLY, a Nat.
type Status is Data:
  Verified{}
  Partly{}
  SearchVerified{}
  Claimed{}
  Unverified{}
  NotFound{}
  Refuted{}

def level(s: Status) -> Nat:
  match s:
    case Verified{}:
      6n
    case Partly{}:
      5n
    case SearchVerified{}:
      4n
    case Claimed{}:
      3n
    case Unverified{}:
      2n
    case NotFound{}:
      1n
    case Refuted{}:
      0n

def Status.eq(a: Status, b: Status) -> Bool:
  Nat.is_eq(level(a), level(b))


# structural equality of statuses (by constructor, NOT via level): pins level to be injective (LAWS L11)
def Status.same(a: Status, b: Status) -> Bool:
  match a:
    case Verified{}:
      match b:
        case Verified{}:
          True{}
        case Partly{}:
          False{}
        case SearchVerified{}:
          False{}
        case Claimed{}:
          False{}
        case Unverified{}:
          False{}
        case NotFound{}:
          False{}
        case Refuted{}:
          False{}
    case Partly{}:
      match b:
        case Verified{}:
          False{}
        case Partly{}:
          True{}
        case SearchVerified{}:
          False{}
        case Claimed{}:
          False{}
        case Unverified{}:
          False{}
        case NotFound{}:
          False{}
        case Refuted{}:
          False{}
    case SearchVerified{}:
      match b:
        case Verified{}:
          False{}
        case Partly{}:
          False{}
        case SearchVerified{}:
          True{}
        case Claimed{}:
          False{}
        case Unverified{}:
          False{}
        case NotFound{}:
          False{}
        case Refuted{}:
          False{}
    case Claimed{}:
      match b:
        case Verified{}:
          False{}
        case Partly{}:
          False{}
        case SearchVerified{}:
          False{}
        case Claimed{}:
          True{}
        case Unverified{}:
          False{}
        case NotFound{}:
          False{}
        case Refuted{}:
          False{}
    case Unverified{}:
      match b:
        case Verified{}:
          False{}
        case Partly{}:
          False{}
        case SearchVerified{}:
          False{}
        case Claimed{}:
          False{}
        case Unverified{}:
          True{}
        case NotFound{}:
          False{}
        case Refuted{}:
          False{}
    case NotFound{}:
      match b:
        case Verified{}:
          False{}
        case Partly{}:
          False{}
        case SearchVerified{}:
          False{}
        case Claimed{}:
          False{}
        case Unverified{}:
          False{}
        case NotFound{}:
          True{}
        case Refuted{}:
          False{}
    case Refuted{}:
      match b:
        case Verified{}:
          False{}
        case Partly{}:
          False{}
        case SearchVerified{}:
          False{}
        case Claimed{}:
          False{}
        case Unverified{}:
          False{}
        case NotFound{}:
          False{}
        case Refuted{}:
          True{}

def absdiff(+a: Nat, +b: Nat) -> Nat:
  Nat.add(Nat.sub(a, b), Nat.sub(b, a))

def sq(+x: Nat) -> Nat:
  Nat.mul(x, x)

# discord of related / same_slug / about / logged in (level)^2 units
def related_discord(a: Status, b: Status) -> Nat:
  sq(absdiff(level(a), level(b)))

# claim_of: assertiveness a in {0,1}; g*a is {0,4} = level units {2, 6} (hedged = unverified level, assertive = verified)
def assert_level(assertive: Bool) -> Nat:
  match assertive:
    case True{}:
      6n
    case False{}:
      2n

def claim_discord(source: Status, assertive: Bool) -> Nat:
  sq(absdiff(level(source), assert_level(assertive)))

# the contract flag: discord > 0.5; in integer-squared units that is discord > 0
def flag(d: Nat) -> Bool:
  Nat.is_gt(d, 0n)

# ---------------------------------------------------------- products 3 and 6: agents consensus, translation loops
# identity maps on a shared d-dim stalk: Fu = Fv = I_d, so de = d
type Link is Data:
  Link{u: Nat, v: Nat}

def Link.ok(+n: Nat, p: Link) -> Bool:
  match p:
    case Link{u, v}:
      ends_ok(u, v, n)

def Links.ok(+n: Nat, ps: List<&2, Link>) -> Bool:
  match ps:
    case Nil{}:
      True{}
    case Con{h, t}:
      Bool.and(Link.ok(n, h), Links.ok(n, t))

def identity_encode1(+d: Nat, p: Link) -> Edge:
  match p:
    case Link{u, v}:
      Edge{u, v, d, Shape{d, d}, Shape{d, d}}

def identity_encode(+d: Nat, ps: List<&2, Link>) -> List<&2, Edge>:
  match ps:
    case Nil{}:
      Nil{}
    case Con{h, t}:
      identity_encode1(d, h) <> identity_encode(d, t)

def agents_spec(n: Nat, +d: Nat, ps: List<&2, Link>) -> USpec:
  USpec{n, d, identity_encode(d, ps)}

# ------------------------------------------------------------------------------------------------- the verdict
# shares are per mille of ||w||^2 (tool/sheaf_tool.py: HARM_MIN = 5% = 50 per mille)
type Verdict is Data:
  Consistent{}
  Local{}
  Cyclic{}
  Mixed{}

def THRESHOLD() -> Nat:
  50n

def decode_go(zero: Bool, cyclic: Bool, local: Bool) -> Verdict:
  match zero:
    case True{}:
      Consistent{}
    case False{}:
      match cyclic:
        case False{}:
          Local{}
        case True{}:
          match local:
            case True{}:
              Mixed{}
            case False{}:
              Cyclic{}

# zero = the cochain carries no energy; exact_pm / harm_pm = exact and harmonic shares per mille
def decode(zero: Bool, exact_pm: Nat, harm_pm: Nat) -> Verdict:
  decode_go(zero, Nat.is_gt(harm_pm, THRESHOLD()), Nat.is_gt(exact_pm, THRESHOLD()))

# --------------------------------------------------------------------------------------------------- showing
def Shape.show(s: Shape) -> String:
  match s:
    case Shape{rows, cols}:
      Nat.show(rows) ++ "x" ++ Nat.show(cols)

def Edge.show(e: Edge) -> String:
  match e:
    case Edge{u, v, de, fu, fv}:
      Nat.show(u) ++ ">" ++ Nat.show(v) ++ ":" ++ Nat.show(de) ++ "," ++ Shape.show(fu) ++ "," ++ Shape.show(fv)

def Edges.show(es: List<&2, Edge>) -> String:
  match es:
    case Nil{}:
      ""
    case Con{h, t}:
      Edge.show(h) ++ ";" ++ Edges.show(t)

def Verdict.show(k: Verdict) -> String:
  match k:
    case Consistent{}:
      "consistent"
    case Local{}:
      "local"
    case Cyclic{}:
      "cyclic"
    case Mixed{}:
      "mixed"

# ------------------------------------------------------------------------------- node 1.9: diff (baseline)
# A flag is keyed by the edge LABEL (kind, u, v) — the runtime's (type,u,v) key after canonical ordering (N2) — never
# by the report's edge index, which is not stable across corpora (ONTOLOGY HOLE-3). kind is the MemKind ordinal.
type Label is Data:
  Label{kind: Nat, u: Nat, v: Nat}

def Label.eq(a: Label, b: Label) -> Bool:
  match a:
    case Label{ka, ua, va}:
      match b:
        case Label{kb, ub, vb}:
          Bool.and(Bool.and(Nat.is_eq(ka, kb), Nat.is_eq(ua, ub)), Nat.is_eq(va, vb))

type Flag is Data:
  Flag{edge: Label, discord: Nat}

def Flags.has(fs: List<&2, Flag>, +k: Label) -> Bool:
  match fs:
    case Nil{}:
      False{}
    case Con{h, t}:
      match h:
        case Flag{edge, discord}:
          Bool.or(Label.eq(edge, k), Flags.has(t, k))

# every flag of `xs` has its label in `ys`
def Flags.subset(xs: List<&2, Flag>, +ys: List<&2, Flag>) -> Bool:
  match xs:
    case Nil{}:
      True{}
    case Con{h, t}:
      match h:
        case Flag{edge, discord}:
          Bool.and(Flags.has(ys, edge), Flags.subset(t, ys))

# new = flags of cur whose edge is not in prev (Touchstone: the gate exits 2 iff new != Nil)
def Flags.keep(seen: Bool, f: Flag, rest: List<&2, Flag>) -> List<&2, Flag>:
  match seen:
    case True{}:
      rest
    case False{}:
      f <> rest

def Flags.new(+prev: List<&2, Flag>, cur: List<&2, Flag>) -> List<&2, Flag>:
  match cur:
    case Nil{}:
      Nil{}
    case Con{h, t}:
      match h:
        case Flag{+edge, +discord}:
          Flags.keep(Flags.has(prev, edge), Flag{edge, discord}, Flags.new(prev, t))

# no label of `xs` occurs in `ys`
def Flags.disjoint(xs: List<&2, Flag>, +ys: List<&2, Flag>) -> Bool:
  match xs:
    case Nil{}:
      True{}
    case Con{h, t}:
      match h:
        case Flag{edge, discord}:
          Bool.and(Bool.not(Flags.has(ys, edge)), Flags.disjoint(t, ys))
