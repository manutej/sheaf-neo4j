# OPEN.bend — claims stated but not yet proven (the next atoms). `bend OPEN.bend` must report exactly these TODOs.
# Each entry names the node of the law ontology it belongs to and what proof it needs.
# History: Δ2 diff_self_empty lived here until 2 Nov 2026; it is now proven in PROOF.bend on label-keyed flags.
import Base
import ./Sheaf.bend as S

# node 1.9 diff · Δ9. `new` only keeps flags of cur (no flag is invented). Needs: subset transitivity through keep.
law diff_new_sub_cur:
  for +prev: List<&2, S.Flag>
  for +cur: List<&2, S.Flag>
  {S.Flags.subset(S.Flags.new(prev, cur), cur) == True{} : Bool}
