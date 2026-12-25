"""SHN-005 regression tests: verdict() must return 'undetermined' when figures are missing/null/non-finite."""
from __future__ import annotations
import math
import os
import sys
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if ROOT not in sys.path:
    sys.path.insert(0, ROOT)

from tool import sheaf_tool as st


def _base_report(hodge: dict, h0: dict | None = None) -> dict:
    return {
        "hodge": hodge,
        "h0": {"dim": 1, "cut_consistent_with_zero_tol": True, "near_zero_ambiguous": False}
        if h0 is None
        else h0,
        "edges_by_harmonic_energy": [],
        "nodes_by_abs_potential": [],
        "nodes_by_incident_discord": [],
    }


class TestShn005Undetermined(unittest.TestCase):
    def test_empty_hodge_is_undetermined_not_consistent(self) -> None:
        rep = _base_report({})
        v = st.verdict(rep)
        self.assertEqual(v["kind"], "undetermined")
        self.assertNotEqual(v["kind"], "consistent")
        self.assertFalse(v["certified"])

    def test_null_figures_yield_undetermined(self) -> None:
        rep = _base_report(
            {
                "norm2": None,
                "exact_share": None,
                "harmonic_share": None,
                "converged": True,
                "null_shuffled_values": {"degenerate": True, "p95": None},
                "null_random_gaussian": {"p95": None},
            }
        )
        v = st.verdict(rep)
        self.assertEqual(v["kind"], "undetermined")
        self.assertIsNone(v["exact_share"])
        self.assertIsNone(v["harmonic_share"])
        self.assertFalse(v["certified"])

    def test_missing_or_null_norm2_only_yields_undetermined(self) -> None:
        for hodge in (
            {"exact_share": 0.0, "harmonic_share": 0.0, "converged": True},
            {"norm2": None, "exact_share": 0.0, "harmonic_share": 0.0, "converged": True},
            {"norm2": None, "exact_share": 1.0, "harmonic_share": 0.0, "converged": True},
        ):
            with self.subTest(hodge=hodge):
                v = st.verdict(_base_report(hodge))
                self.assertEqual(v["kind"], "undetermined")
                self.assertFalse(v["certified"])

    def test_missing_or_null_shares_with_nonzero_norm2_yield_undetermined(self) -> None:
        for hodge in (
            {"norm2": 1.0, "converged": True},
            {"norm2": 1.0, "exact_share": None, "harmonic_share": 0.0, "converged": True},
            {"norm2": 1.0, "exact_share": 1.0, "harmonic_share": None, "converged": True},
            {"norm2": 1.0, "exact_share": None, "harmonic_share": None, "converged": True},
        ):
            with self.subTest(hodge=hodge):
                v = st.verdict(_base_report(hodge))
                self.assertEqual(v["kind"], "undetermined")
                self.assertFalse(v["certified"])

    def test_missing_or_null_shares_with_zero_norm2_yield_undetermined(self) -> None:
        for hodge in (
            {"norm2": 0.0, "converged": True},
            {"norm2": 0.0, "exact_share": None, "harmonic_share": None, "converged": True},
            {"norm2": 0.0, "exact_share": 0.0, "harmonic_share": None, "converged": True},
        ):
            with self.subTest(hodge=hodge):
                v = st.verdict(_base_report(hodge))
                self.assertEqual(v["kind"], "undetermined")
                self.assertFalse(v["certified"])

    def test_non_finite_and_non_numeric_figures_yield_undetermined(self) -> None:
        bad_values = [math.nan, math.inf, -math.inf, "", "0.0", True, False]
        for bad in bad_values:
            with self.subTest(field="norm2", bad=bad):
                v = st.verdict(_base_report({"norm2": bad, "exact_share": 0.0, "harmonic_share": 0.0}))
                self.assertEqual(v["kind"], "undetermined")
            with self.subTest(field="exact_share", bad=bad):
                v = st.verdict(_base_report({"norm2": 1.0, "exact_share": bad, "harmonic_share": 0.0}))
                self.assertEqual(v["kind"], "undetermined")
            with self.subTest(field="harmonic_share", bad=bad):
                v = st.verdict(_base_report({"norm2": 1.0, "exact_share": 1.0, "harmonic_share": bad}))
                self.assertEqual(v["kind"], "undetermined")

    def test_null_harmonic_share_with_present_p95_does_not_crash(self) -> None:
        rep = _base_report(
            {
                "norm2": 1.0,
                "exact_share": 0.5,
                "harmonic_share": None,
                "null_shuffled_values": {"degenerate": False, "p95": 0.2},
                "null_random_gaussian": {"p95": 0.2},
            }
        )
        v = st.verdict(rep)
        self.assertEqual(v["kind"], "undetermined")
        self.assertEqual(v["null_p95"], 0.2)
        self.assertFalse(v["harmonic_above_null_p95"])

    def test_empty_report_dict_does_not_crash(self) -> None:
        for rep in ({}, {"hodge": None, "h0": None}, {"hodge": {}, "h0": {}}):
            with self.subTest(rep=rep):
                v = st.verdict(rep)
                self.assertEqual(v["kind"], "undetermined")
                self.assertFalse(v["certified"])
                text = st.sheaf_explain(rep)
                self.assertIn("undetermined", text.lower())
                self.assertNotIn("Consistent:", text)
                self.assertNotIn("Mixed:", text)

    def test_sheaf_explain_handles_undetermined_without_crash(self) -> None:
        rep = _base_report({})
        text = st.sheaf_explain(rep)
        self.assertIn("undetermined", text.lower())
        self.assertNotIn("Consistent:", text)
        self.assertNotIn("Mixed:", text)

        rep_with_verdict = dict(rep, verdict=st.verdict(rep))
        text2 = st.sheaf_explain(rep_with_verdict)
        self.assertEqual(text, text2)

    def test_normal_reports_unchanged(self) -> None:
        cases = [
            ({"norm2": 0.0, "exact_share": 0.0, "harmonic_share": 0.0, "converged": True}, "consistent", "Consistent:"),
            ({"norm2": 1e-13, "exact_share": 0.0, "harmonic_share": 0.0, "converged": True}, "consistent", "Consistent:"),
            ({"norm2": 1.0, "exact_share": 1.0, "harmonic_share": 0.0, "converged": True}, "local", "Locally inconsistent:"),
            ({"norm2": 1.0, "exact_share": 0.0, "harmonic_share": 1.0, "converged": True}, "cyclic", "Cyclically inconsistent:"),
            ({"norm2": 1.0, "exact_share": 0.5, "harmonic_share": 0.5, "converged": True}, "mixed", "Mixed:"),
        ]
        for hodge, expected_kind, expected_prefix in cases:
            with self.subTest(expected_kind=expected_kind):
                rep = _base_report(hodge)
                v = st.verdict(rep)
                self.assertEqual(v["kind"], expected_kind)
                self.assertTrue(v["certified"])
                text = st.sheaf_explain(rep)
                self.assertTrue(text.startswith(expected_prefix), f"unexpected explain: {text!r}")

    def test_live_core_consistent_spec_unchanged(self) -> None:
        if not os.path.exists(st.SHEAF_BIN):
            self.skipTest(f"SHEAF_BIN not found at {st.SHEAF_BIN}")
        sp = st.Spec()
        sp.node("a", 1)
        sp.node("b", 1)
        sp.edge("a", "b")
        sp.x = [[1.0], [1.0]]
        rep = st.sheaf_analyze(sp)
        self.assertEqual(rep["verdict"]["kind"], "consistent")
        self.assertTrue(rep["verdict"]["certified"])


if __name__ == "__main__":
    unittest.main()
