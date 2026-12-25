"""Tests for SHN-010: level/assert_level tables are read from bend/Sheaf.bend and synced with Python and Rust."""
from __future__ import annotations
import os
import re
import shutil
import sys
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
from experiments import contract_exhaustive as ce


class TestSHN010TableSync(unittest.TestCase):
    def test_real_tables_agree_across_bend_python_rust(self) -> None:
        bend_levels, bend_assert, mism = ce.check_tables()
        self.assertEqual(mism, [], f"unexpected mismatches: {mism}")
        self.assertEqual(len(bend_levels), 7)
        self.assertEqual(bend_assert, {1: 6, 0: 2})

    def test_m12_on_temp_bend_copy_turns_red(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            sheaf_dst = os.path.join(d, "Sheaf.bend")
            shutil.copy(os.path.join(ROOT, "bend", "Sheaf.bend"), sheaf_dst)
            shutil.copy(os.path.join(ROOT, "bend", "print_table.bend"), os.path.join(d, "print_table.bend"))
            with open(sheaf_dst) as f:
                src = f.read()
            mut = re.sub(r"(case SearchVerified\{\}:\n\s*)4n", r"\g<1>7n", src, count=1)
            self.assertNotEqual(mut, src, "M12 mutation did not apply")
            with open(sheaf_dst, "w") as f:
                f.write(mut)

            bend_levels, _, mism = ce.check_tables(bend_dir=d)
            self.assertEqual(bend_levels["search-verified"], 7)
            self.assertTrue(mism, "M12 must produce table mismatches")
            self.assertTrue(any("search-verified" in m for m in mism), mism)

    def test_python_level_mutation_turns_red(self) -> None:
        mut_py = dict(ce.LEVEL)
        mut_py["search-verified"] = 7
        _, _, mism = ce.check_tables(py_level=mut_py)
        self.assertTrue(mism, "mutated Python LEVEL must fail")
        self.assertTrue(any("python LEVEL['search-verified']" in m for m in mism), mism)

        mut_assert = dict(ce.ASSERT_LEVEL)
        mut_assert[1] = 5
        _, _, mism2 = ce.check_tables(py_assert_level=mut_assert)
        self.assertTrue(mism2, "mutated Python ASSERT_LEVEL must fail")

    def test_rust_level_mutation_turns_red(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            types_dst = os.path.join(d, "types.rs")
            with open(os.path.join(ROOT, "rust", "sheaf-audit", "src", "types.rs")) as f:
                src = f.read()
            mut = src.replace("Status::SearchVerified => 4", "Status::SearchVerified => 7", 1)
            self.assertNotEqual(mut, src)
            with open(types_dst, "w") as f:
                f.write(mut)
            _, _, mism = ce.check_tables(types_rs=types_dst)
            self.assertTrue(mism, "mutated Rust Status::level must fail")
            self.assertTrue(any("rust Status::level('search-verified')" in m for m in mism), mism)

            detect_dst = os.path.join(d, "detect.rs")
            with open(os.path.join(ROOT, "rust", "sheaf-audit", "src", "detect.rs")) as f:
                dsrc = f.read()
            dmut = dsrc.replace("if assertive { 6 } else { 2 }", "if assertive { 5 } else { 2 }", 1)
            self.assertNotEqual(dmut, dsrc)
            with open(detect_dst, "w") as f:
                f.write(dmut)
            _, _, mism2 = ce.check_tables(detect_rs=detect_dst)
            self.assertTrue(mism2, "mutated Rust assert_level must fail")
            self.assertTrue(any("rust detect::assert_level(1)" in m for m in mism2), mism2)


if __name__ == "__main__":
    unittest.main()
