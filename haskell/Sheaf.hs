-- Sheaf.hs — the Haskell CORRELATE of bend/Sheaf.bend (Touchstone bridge A).
--
-- One definition per Bend definition, same names modulo casing, same semantics: Nat is `Natural` with truncated
-- subtraction (`monus`), lists are lists, Bool is Bool. Nothing here is proven; Laws.hs re-states every law of
-- bend/LAWS.bend under the SAME law id and checks it with QuickCheck (exhaustively where the domain is finite),
-- and Bridge.hs prints the same lines as PROOF.bend's main() so the two implementations can be diffed byte for byte.
-- A disagreement between the Bend proof and a Haskell property is a bridge failure, never "the proof was wrong".
{-# LANGUAGE DeriveGeneric #-}
module Sheaf where

import Numeric.Natural (Natural)

type Nat = Natural

monus :: Nat -> Nat -> Nat          -- Bend Nat.sub: 0 when a < b
monus a b = if a >= b then a - b else 0

-- ---------------------------------------------------------------------------------------------------------- data
data Shape = Shape { rows :: Nat, cols :: Nat } deriving (Eq, Show)
data Edge  = Edge  { eu :: Nat, ev :: Nat, de :: Nat, fu :: Shape, fv :: Shape } deriving (Eq, Show)
data USpec = USpec { un :: Nat, ud :: Nat, uedges :: [Edge] } deriving (Eq, Show)

-- ------------------------------------------------------------------------------------------------------- validity
endsOk :: Nat -> Nat -> Nat -> Bool
endsOk u v n = (u < n && v < n) && not (u == v)

shapeIs :: Shape -> Nat -> Nat -> Bool
shapeIs (Shape r c) r' c' = r == r' && c == c'

shapesOk :: Nat -> Nat -> Shape -> Shape -> Bool
shapesOk d' d f g = shapeIs f d' d && shapeIs g d' d

edgeOk :: Nat -> Nat -> Edge -> Bool
edgeOk n d (Edge u v d' f g) = endsOk u v n && shapesOk d' d f g

edgesOk :: Nat -> Nat -> [Edge] -> Bool
edgesOk _ _ []     = True
edgesOk n d (h:t)  = edgeOk n d h && edgesOk n d t

uspecOk :: USpec -> Bool
uspecOk (USpec n d es) = edgesOk n d es

-- ------------------------------------------------------------------------------------ product 1: memory audit
data MemKind = Related | SameSlug | About | Logged | ClaimOf deriving (Eq, Show, Enum, Bounded)
data MemEdge = MemEdge { mu :: Nat, mv :: Nat, mkind :: MemKind } deriving (Eq, Show)

memEdgeOk :: Nat -> MemEdge -> Bool
memEdgeOk n (MemEdge u v _) = endsOk u v n

memEdgesOk :: Nat -> [MemEdge] -> Bool
memEdgesOk _ []    = True
memEdgesOk n (h:t) = memEdgeOk n h && memEdgesOk n t

memoryEncode1 :: MemEdge -> Edge
memoryEncode1 (MemEdge u v _) = Edge u v 1 (Shape 1 2) (Shape 1 2)

memoryEncode :: [MemEdge] -> [Edge]
memoryEncode []    = []
memoryEncode (h:t) = memoryEncode1 h : memoryEncode t

memorySpec :: Nat -> [MemEdge] -> USpec
memorySpec n es = USpec n 2 (memoryEncode es)

-- ------------------------------------------------------------------- product 1 · node 1.3.2: the FILL encoder
data NodeKind = Topic | Item deriving (Eq, Show, Enum, Bounded)

dimOf :: NodeKind -> Nat
dimOf Topic = 1
dimOf Item  = 2

data FillEdge = FillEdge { fuN :: Nat, fku :: NodeKind, fvN :: Nat, fkv :: NodeKind } deriving (Eq, Show)

edgeOkAt :: Nat -> Nat -> Nat -> Edge -> Bool
edgeOkAt n du dv (Edge u v d' f g) = endsOk u v n && (shapeIs f d' du && shapeIs g d' dv)

fillEncode1 :: FillEdge -> Edge
fillEncode1 (FillEdge u ku v kv) = Edge u v 1 (Shape 1 (dimOf ku)) (Shape 1 (dimOf kv))

fillEncode :: [FillEdge] -> [Edge]
fillEncode []    = []
fillEncode (h:t) = fillEncode1 h : fillEncode t

-- ------------------------------------------------------------------------ product 1: the detection contract
data Status = Verified | Partly | SearchVerified | Claimed | Unverified | NotFound | Refuted
  deriving (Eq, Show, Enum, Bounded)

level :: Status -> Nat
level Verified       = 6
level Partly         = 5
level SearchVerified = 4
level Claimed        = 3
level Unverified     = 2
level NotFound       = 1
level Refuted        = 0

statusEq :: Status -> Status -> Bool
statusEq a b = level a == level b

statusSame :: Status -> Status -> Bool      -- structural (derived Eq is by constructor, as Status.same is)
statusSame = (==)

absdiff :: Nat -> Nat -> Nat
absdiff a b = monus a b + monus b a

sq :: Nat -> Nat
sq x = x * x

relatedDiscord :: Status -> Status -> Nat
relatedDiscord a b = sq (absdiff (level a) (level b))

assertLevel :: Bool -> Nat
assertLevel True  = 6
assertLevel False = 2

claimDiscord :: Status -> Bool -> Nat
claimDiscord src a = sq (absdiff (level src) (assertLevel a))

flag :: Nat -> Bool
flag d = d > 0

-- ---------------------------------------------------------- products 3 and 6: agents consensus, translation loops
data Link = Link { lu :: Nat, lv :: Nat } deriving (Eq, Show)

linkOk :: Nat -> Link -> Bool
linkOk n (Link u v) = endsOk u v n

linksOk :: Nat -> [Link] -> Bool
linksOk _ []    = True
linksOk n (h:t) = linkOk n h && linksOk n t

identityEncode1 :: Nat -> Link -> Edge
identityEncode1 d (Link u v) = Edge u v d (Shape d d) (Shape d d)

identityEncode :: Nat -> [Link] -> [Edge]
identityEncode _ []    = []
identityEncode d (h:t) = identityEncode1 d h : identityEncode d t

agentsSpec :: Nat -> Nat -> [Link] -> USpec
agentsSpec n d ps = USpec n d (identityEncode d ps)

-- ------------------------------------------------------------------------------------------------- the verdict
data Verdict = Consistent | Local | Cyclic | Mixed deriving (Eq, Show, Enum, Bounded)

threshold :: Nat
threshold = 50

decodeGo :: Bool -> Bool -> Bool -> Verdict
decodeGo True  _     _     = Consistent
decodeGo False False _     = Local
decodeGo False True  True  = Mixed
decodeGo False True  False = Cyclic

decode :: Bool -> Nat -> Nat -> Verdict
decode zero exactPm harmPm = decodeGo zero (harmPm > threshold) (exactPm > threshold)

-- --------------------------------------------------------------------------------------------------- showing
showShape :: Shape -> String
showShape (Shape r c) = show r ++ "x" ++ show c

showEdge :: Edge -> String
showEdge (Edge u v d f g) = show u ++ ">" ++ show v ++ ":" ++ show d ++ "," ++ showShape f ++ "," ++ showShape g

showEdges :: [Edge] -> String
showEdges = concatMap (\e -> showEdge e ++ ";")

showVerdict :: Verdict -> String
showVerdict Consistent = "consistent"
showVerdict Local      = "local"
showVerdict Cyclic     = "cyclic"
showVerdict Mixed      = "mixed"

showBool :: Bool -> String
showBool True  = "True"
showBool False = "False"

-- ------------------------------------------------------------------------------- node 1.9: diff (baseline)
-- Flag keyed by the edge LABEL (kind ordinal, u, v) — never the report index (HOLE-3, closed by Δ2 on this model).
data Label = Label { lkind :: Nat, labU :: Nat, labV :: Nat } deriving (Eq, Show)

labelEq :: Label -> Label -> Bool
labelEq (Label ka ua va) (Label kb ub vb) = (ka == kb && ua == ub) && va == vb

data Flag = Flag { fedge :: Label, fdiscord :: Nat } deriving (Eq, Show)

flagsHas :: [Flag] -> Label -> Bool
flagsHas [] _ = False
flagsHas (Flag e _ : t) k = labelEq e k || flagsHas t k

flagsSubset :: [Flag] -> [Flag] -> Bool
flagsSubset [] _ = True
flagsSubset (Flag e _ : t) ys = flagsHas ys e && flagsSubset t ys

flagsDisjoint :: [Flag] -> [Flag] -> Bool
flagsDisjoint [] _ = True
flagsDisjoint (Flag e _ : t) ys = not (flagsHas ys e) && flagsDisjoint t ys

flagsKeep :: Bool -> Flag -> [Flag] -> [Flag]
flagsKeep True  _ rest = rest
flagsKeep False f rest = f : rest

flagsNew :: [Flag] -> [Flag] -> [Flag]
flagsNew _ [] = []
flagsNew prev (Flag e d : t) = flagsKeep (flagsHas prev e) (Flag e d) (flagsNew prev t)

-- the MemKind ordinal used in Label.kind by the runtime (one place, so the Rust side can cite it)
kindOrdinal :: MemKind -> Nat
kindOrdinal = fromIntegral . fromEnum
