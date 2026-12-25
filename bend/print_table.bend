# Print the proved status level and assert_level tables from Sheaf.bend
# for cross-layer synchronization checks (SHN-010).
import Base
import ./Sheaf.bend as S

def main() -> IO(Unit):
  do IO<Unit>:
    IO.print("level:verified=" ++ Nat.show(S.level(S.Verified{})))
    IO.print("level:partly verified=" ++ Nat.show(S.level(S.Partly{})))
    IO.print("level:search-verified=" ++ Nat.show(S.level(S.SearchVerified{})))
    IO.print("level:claimed=" ++ Nat.show(S.level(S.Claimed{})))
    IO.print("level:unverified=" ++ Nat.show(S.level(S.Unverified{})))
    IO.print("level:not found=" ++ Nat.show(S.level(S.NotFound{})))
    IO.print("level:refuted=" ++ Nat.show(S.level(S.Refuted{})))
    IO.print("assert_level:1=" ++ Nat.show(S.assert_level(True{})))
    IO.print("assert_level:0=" ++ Nat.show(S.assert_level(False{})))
