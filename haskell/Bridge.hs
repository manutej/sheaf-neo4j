-- Bridge.hs — bridge A: prints exactly the lines bend/PROOF.bend's main() prints, from the Haskell correlate.
-- haskell/run.sh diffs the two outputs; any difference is a bridge failure.
module Main (main) where

import Sheaf

demoMemory :: [MemEdge]
demoMemory = [MemEdge 0 3 ClaimOf, MemEdge 3 5 About, MemEdge 1 2 SameSlug, MemEdge 0 1 Related]

demoLinks :: [Link]
demoLinks = [Link 0 1, Link 1 2, Link 2 0, Link 0 3]

demoFill :: [FillEdge]
demoFill = [FillEdge 0 Item 4 Topic, FillEdge 4 Topic 2 Item, FillEdge 1 Item 3 Item]

demoPrev, demoCur :: [Flag]
demoPrev = [Flag (Label 0 0 1) 4, Flag (Label 4 0 3) 16, Flag (Label 2 3 5) 1]
demoCur  = [Flag (Label 4 0 3) 36, Flag (Label 1 1 2) 9, Flag (Label 0 0 1) 4, Flag (Label 2 5 3) 1]

main :: IO ()
main = do
  putStrLn ("memory:" ++ showEdges (memoryEncode demoMemory))
  putStrLn ("memory_ok:" ++ showBool (uspecOk (memorySpec 6 demoMemory)))
  putStrLn ("agents:" ++ showEdges (identityEncode 2 demoLinks))
  putStrLn ("agents_ok:" ++ showBool (uspecOk (agentsSpec 4 2 demoLinks)))
  putStrLn ("decode:" ++ showVerdict (decode True 900 100) ++ "," ++ showVerdict (decode False 1000 0) ++ "," ++ showVerdict (decode False 0 1000) ++ "," ++ showVerdict (decode False 835 165))
  putStrLn ("fill:" ++ showEdges (fillEncode demoFill))
  let new = flagsNew demoPrev demoCur
  putStrLn ("diff_new:" ++ show (length new) ++ "," ++ showBool (flagsSubset demoPrev demoCur) ++ "," ++ showBool (flagsDisjoint new demoPrev))
