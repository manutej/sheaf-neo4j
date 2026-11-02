# Layer-0 mutation matrix — generated from bend/mutate.sh (2026-11-02)

Rule: a mutant counts only if the mutated Sheaf.bend typechecks on its own; KILLED iff PROOF.bend then fails. Known limit: kill detection is proof-script breakage, so a kill no law semantically forbids can hide behind a literal in a proof (reviewer S15 was one; L17 now pins it).

| Mutant | Result | Killed by (law) |
| --- | --- | --- |
| M1_flag_ge | KILLED | L8, L10 |
| M2_level_collide | KILLED | L11, L15 |
| M3_assert_flip | KILLED | L12 |
| M4_decode_swap | KILLED | L6 |
| M5_shape_2x2 | KILLED | L1 |
| M6_drop_tail | KILLED | L2, L3 |
| M7_selfloop_ok | KILLED | L13 |
| M8_threshold_0 | KILLED | L6, L17 |
| M9_absdiff_half | KILLED | L8, L16 |
| M10_refuted_level | KILLED | L8, L10 |
| M11_v_unchecked | KILLED | L8, L10 |
| M12_search_7 | KILLED | L8, L10 |
| M13_partly_9 | KILLED | L8, L10 |
| M14_no_sq_related | KILLED | L8, L10 |
| M15_no_sq_claim | KILLED | L8, L10 |
| M16_has_skip_head | KILLED | L8, L10 |
| M17_keep_swapped | KILLED | L8, L10 |
| M18_new_drop_tail | KILLED | L8, L10 |
| M19_exact_thr_0 | KILLED | L8, L10 |
| E1_flag_noteq | SURVIVED | — equivalent: on Nat, d > 0 ⇔ d ≠ 0 (signed: Claude, 2026-11-02; countersign pending) |

Laws that still kill no mutant: L4, L5, L7 (verdict rows reachable only on w-cochain products), L9 (relative to L12), I-1 (corollary of L1), Δ3 (Nil branch). Open: Δ2 (OPEN.bend).
