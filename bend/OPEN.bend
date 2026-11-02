# OPEN.bend — claims stated but not yet proven (the next atoms). `bend OPEN.bend` must report exactly these TODOs.
# Each entry names the node of the law ontology it belongs to and what proof it needs.
# History: Δ2 diff_self_empty lived here until 2 Nov 2026; it is now proven in PROOF.bend on label-keyed flags.
import Base
import ./Sheaf.bend as S

# node 1.9 diff · Δ8. Nothing `new` keeps has a label in prev (the other half of diff soundness; Δ2 is the special
# case cur ⊆ prev). Needs: an induction on cur with a case split on Flags.has(prev, edge) (Bool.eq_dec).
law diff_new_disjoint:
  for +prev: List<&2, S.Flag>
  for cur: List<&2, S.Flag>
  {S.Flags.disjoint(S.Flags.new(prev, cur), prev) == True{} : Bool}

# node 1.9 diff · Δ9. `new` only keeps flags of cur (no flag is invented). Needs: subset transitivity through keep.
law diff_new_sub_cur:
  for +prev: List<&2, S.Flag>
  for +cur: List<&2, S.Flag>
  {S.Flags.subset(S.Flags.new(prev, cur), cur) == True{} : Bool}
