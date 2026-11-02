-- Laws.hs — every law of bend/LAWS.bend re-stated under the SAME id and checked on the Haskell correlate (tier H).
--
-- Laws over finite domains (Status × Status, Status × Bool, NodeKind × NodeKind, the pinned literals) are checked
-- EXHAUSTIVELY; laws over lists and Nats run under QuickCheck (1000 cases, sizes to 40) — those are the ones Bend
-- proves for all inputs, so here they are a correlate check, not the proof. Two laws live only in this tier because
-- Bend cannot state them (floats, exact rationals): F5 (maximum principle of the harmonic extension, HOLE-7's exact
-- shadow) and Q1 (verdict quantisation commutes with the threshold, HOLE-2) — both on exact Rational.
-- Output: one line `H <law-id> HOLDS|BROKEN` per law, then `H-SUMMARY n/m`; exit 1 on any BROKEN.
module Main (main) where

import Sheaf
import Test.QuickCheck
import Data.Ratio ((%), numerator, denominator)
import Data.List (nub, sort)
import Control.Monad (forM, unless)
import System.Exit (exitFailure)
import Numeric.Natural (Natural)

-- ---------------------------------------------------------------------------------------------- generators
newtype SmallNat = SmallNat Nat deriving Show
instance Arbitrary SmallNat where
  arbitrary = SmallNat . fromIntegral <$> chooseInt (0, 12)

instance Arbitrary Status   where arbitrary = elements [minBound .. maxBound]
instance Arbitrary MemKind  where arbitrary = elements [minBound .. maxBound]
instance Arbitrary NodeKind where arbitrary = elements [minBound .. maxBound]
instance Arbitrary MemEdge  where arbitrary = MemEdge <$> nat <*> nat <*> arbitrary where nat = fromIntegral <$> chooseInt (0, 9)
instance Arbitrary Link     where arbitrary = Link <$> nat <*> nat where nat = fromIntegral <$> chooseInt (0, 9)
instance Arbitrary FillEdge where arbitrary = FillEdge <$> nat <*> arbitrary <*> nat <*> arbitrary where nat = fromIntegral <$> chooseInt (0, 9)
instance Arbitrary Label    where arbitrary = Label <$> k <*> nat <*> nat where k = fromIntegral <$> chooseInt (0, 4); nat = fromIntegral <$> chooseInt (0, 5)
instance Arbitrary Flag     where arbitrary = Flag <$> arbitrary <*> (fromIntegral <$> chooseInt (0, 36))

statuses :: [Status]
statuses = [minBound .. maxBound]

exhaustive :: Bool -> Property
exhaustive = property

-- ------------------------------------------------------------------------------------------- the laws (same ids)
laws :: [(String, Property)]
laws =
  [ ("memory_encode_sound",   property $ \(SmallNat n) es -> edgesOk n 2 (memoryEncode es) == memEdgesOk n es)
  , ("identity_encode_sound", property $ \(SmallNat n) (SmallNat d) ps -> edgesOk n d (identityEncode d ps) == linksOk n ps)
  , ("memory_encode_length",  property $ \es -> length (memoryEncode es) == length (es :: [MemEdge]))
  , ("identity_encode_length",property $ \(SmallNat d) ps -> length (identityEncode d ps) == length ps)
  , ("decode_zero_is_consistent", property $ \(SmallNat e) (SmallNat h) -> decode True (e * 100) (h * 100) == Consistent)
  , ("decode_cyclic",         property $ \(SmallNat h) -> h > 0 ==> decode False 0 (50 + h) == Cyclic)
  , ("decode_local",          property $ \(SmallNat e) (SmallNat h) -> h <= 50 ==> decode False (e * 100) h == Local)
  , ("decode_mixed",          property $ \(SmallNat e) (SmallNat h) -> decode False (51 + e) (51 + h) == Mixed)
  , ("flag_iff_status_differs", exhaustive $ and [flag (relatedDiscord a b) == not (statusEq a b) | a <- statuses, b <- statuses])
  , ("claim_flag_rule",       exhaustive $ and [flag (claimDiscord s a) == not (level s == assertLevel a) | s <- statuses, a <- [False, True]])
  , ("equal_status_never_flags", exhaustive $ and [not (flag (relatedDiscord a a)) | a <- statuses])
  , ("level_injective",       exhaustive $ and [statusEq a b == statusSame a b | a <- statuses, b <- statuses])
  , ("assert_level_pinned",   exhaustive $ assertLevel True == level Verified)
  , ("hedged_level_pinned",   exhaustive $ assertLevel False == level Unverified)
  , ("no_self_loop",          property $ \(SmallNat u) (SmallNat n) -> not (endsOk u u n))
  , ("validated_encodes_valid", property $ \(SmallNat n) es -> memEdgesOk n es ==> edgesOk n 2 (memoryEncode es))
  , ("diff_empty_cur",        property $ \prev -> null (flagsNew prev []))
  , ("ends_in_range_u",       property $ \(SmallNat u) (SmallNat v) (SmallNat n) -> endsOk u v n ==> u < n)
  , ("ends_in_range_v",       property $ \(SmallNat u) (SmallNat v) (SmallNat n) -> endsOk u v n ==> v < n)
  , ("level_verified",        exhaustive $ level Verified == 6)
  , ("level_partly",          exhaustive $ level Partly == 5)
  , ("level_search",          exhaustive $ level SearchVerified == 4)
  , ("level_claimed",         exhaustive $ level Claimed == 3)
  , ("level_unverified",      exhaustive $ level Unverified == 2)
  , ("level_notfound",        exhaustive $ level NotFound == 1)
  , ("level_refuted",         exhaustive $ level Refuted == 0)
  , ("discord_magnitude_related", exhaustive $ relatedDiscord Verified Refuted == 36)
  , ("discord_magnitude_claim",   exhaustive $ claimDiscord Refuted True == 36)
  , ("discord_magnitude_one",     exhaustive $ relatedDiscord Verified Partly == 1)
  , ("decode_boundary_mixed",  exhaustive $ decode False 51 51 == Mixed)
  , ("decode_boundary_cyclic", exhaustive $ decode False 50 51 == Cyclic)
  , ("decode_boundary_local",  exhaustive $ decode False 51 50 == Local)
  , ("diff_empty_prev",       property $ \cur -> flagsNew [] cur == cur)
  , ("has_head",              property $ \k (SmallNat d) t -> flagsHas (Flag k d : t) k)
  , ("diff_self_empty",       property $ \a -> null (flagsNew a a))
  , ("diff_subset_empty",     forAll genSubsetPair $ \(prev, cur) -> flagsSubset cur prev && null (flagsNew prev cur))
  , ("label_eq_kind",         property $ \(SmallNat ka) (SmallNat kb) (SmallNat u) (SmallNat v) -> labelEq (Label ka u v) (Label kb u v) == (ka == kb))
  , ("label_eq_u",            property $ \(SmallNat k) (SmallNat ua) (SmallNat ub) (SmallNat v) -> labelEq (Label k ua v) (Label k ub v) == (ua == ub))
  , ("label_eq_v",            property $ \(SmallNat k) (SmallNat u) (SmallNat va) (SmallNat vb) -> labelEq (Label k u va) (Label k u vb) == (va == vb))
  , ("fill_encode1_sound",    property $ \(SmallNat n) (SmallNat u) (SmallNat v) ku kv -> edgeOkAt n (dimOf ku) (dimOf kv) (fillEncode1 (FillEdge u ku v kv)) == endsOk u v n)
  , ("fill_encode_length",    property $ \es -> length (fillEncode es) == length es)
  , ("dim_topic",             exhaustive $ dimOf Topic == 1)
  , ("dim_item",              exhaustive $ dimOf Item == 2)
  -- OPEN in Bend (OPEN.bend Δ8, Δ9): checked here so the H tier reports them before the proof lands
  , ("diff_new_disjoint",     property $ \prev cur -> flagsDisjoint (flagsNew prev cur) prev)
  , ("diff_new_sub_cur",      property $ \prev cur -> flagsSubset (flagsNew prev cur) cur)
  -- H-only laws (not statable in Bend)
  , ("F5_maximum_principle",  forAll genExtensionProblem maximumPrinciple)
  , ("Q1_quantize_commutes",  property $ \(SmallNat a) (SmallNat b) -> let s = (fromIntegral a % (fromIntegral b + 13)) :: Rational
                                                                        in (quantize s > threshold) == (s >= 51 % 1000))
  ]

-- ------------------------------------------------------------------------- Q1: the verdict's per-mille quantiser
-- Runtime rule (ONTOLOGY 1.7.1): pm := ⌊1000·share⌋ and the gate is pm > 50. On exact arithmetic that is share ≥ 0.051.
quantize :: Rational -> Nat
quantize s = fromIntegral (floor (s * 1000) :: Integer)

-- ------------------------------------------------------------------------- F5: harmonic extension, exact rationals
-- A connected graph on n nodes with weight-1 edges (the fill sheaf: 1-dim topic stalks, [[g]] rows on both ends, so
-- every edge contributes g²(x_u − x_v)²; the minimiser does not depend on g), a non-empty boundary B with pinned
-- values, interior I = V \ B. The extension solves L_II x_I = −L_IB x_B exactly; F5 says every interior value lies in
-- [min x_B, max x_B] when every interior node is connected to B.
data ExtProblem = ExtProblem Int [(Int, Int)] [(Int, Rational)] deriving Show

genExtensionProblem :: Gen ExtProblem
genExtensionProblem = do
  n <- chooseInt (2, 7)
  -- a random spanning tree keeps the graph connected, then extra edges
  treeEdges <- forM [1 .. n - 1] $ \v -> do p <- chooseInt (0, v - 1); return (p, v)
  extra <- listOf (do a <- chooseInt (0, n - 1); b <- chooseInt (0, n - 1); return (min a b, max a b))
  let es = nub [e | e@(a, b) <- treeEdges ++ extra, a /= b]
  nb <- chooseInt (1, n - 1)
  bnodes <- take nb . nub <$> shuffle [0 .. n - 1]
  pins <- forM bnodes $ \b -> do p <- chooseInt (-20, 20); q <- chooseInt (1, 7); return (b, fromIntegral p % fromIntegral q)
  return (ExtProblem n es pins)

maximumPrinciple :: ExtProblem -> Bool
maximumPrinciple (ExtProblem n es pins) =
  let bset = map fst pins
      interior = [v | v <- [0 .. n - 1], v `notElem` bset]
      pinOf v = maybe 0 id (lookup v pins)
      deg v = fromIntegral (length [() | (a, b) <- es, a == v || b == v]) :: Rational
      adj u v = fromIntegral (length [() | (a, b) <- es, (a, b) == (min u v, max u v)]) :: Rational
      -- rows for interior nodes: deg(v) x_v − Σ_{w∈I} adj x_w = Σ_{b∈B} adj x_b
      rowsM = [[if u == v then deg v else negate (adj v u) | u <- interior] ++ [sum [adj v b * pinOf b | b <- bset]] | v <- interior]
      sol = gauss rowsM
      lo = minimum (map snd pins); hi = maximum (map snd pins)
  in case sol of
       Nothing -> True                           -- singular only if an interior component misses B: excluded by the tree
       Just xs -> all (\x -> lo <= x && x <= hi) xs

-- exact Gaussian elimination with partial pivoting on Rational; Nothing when singular
gauss :: [[Rational]] -> Maybe [Rational]
gauss [] = Just []
gauss rowsM = go rowsM []
  where
    m = length rowsM
    go rs acc | length acc == m = Just (backsub (reverse acc))
    go rs acc =
      let col = length acc
          (piv, rest) = case break (\r -> r !! col /= 0) rs of
                          (pre, p : post) -> (p, pre ++ post)
                          _               -> ([], rs)
      in if null piv then Nothing
         else let pn = map (/ (piv !! col)) piv
                  rest' = [zipWith (\a b -> a - (r !! col) * b) r pn | r <- rest]
              in go rest' (pn : acc)
    backsub rs = foldr (\r xs -> let col = length rs - length xs - 1
                                     rhs = last r - sum (zipWith (*) (drop (col + 1) (init r)) xs)
                                 in rhs : xs) [] rs

-- --------------------------------------------------------------------------------------------------- driver
main :: IO ()
main = do
  results <- forM laws $ \(name, p) -> do
    r <- quickCheckWithResult stdArgs { maxSuccess = 1000, maxSize = 40, chatty = False } p
    let ok = case r of Success {} -> True; _ -> False
    putStrLn ("H " ++ name ++ " " ++ (if ok then "HOLDS" else "BROKEN"))
    unless ok (putStrLn ("  " ++ output r))
    return ok
  let n = length (filter id results)
  putStrLn ("H-SUMMARY " ++ show n ++ "/" ++ show (length results))
  unless (and results) exitFailure

-- cur ⊆ prev by construction (a shuffled sub-list of prev with fresh discords), so the premise of Δ6 is never vacuous
genSubsetPair :: Gen ([Flag], [Flag])
genSubsetPair = do
  prev <- arbitrary
  sub <- sublistOf prev >>= shuffle
  cur <- forM sub $ \(Flag l _) -> Flag l . fromIntegral <$> chooseInt (0, 36)
  return (prev, cur)
