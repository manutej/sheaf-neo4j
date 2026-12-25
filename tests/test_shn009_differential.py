"""Tests for SHN-009: differential decoder check uses raw norm2 and 360+ random inputs, and catches EPS=1.0."""
from __future__ import annotations
import contextlib
import io
import os
import sys
import unittest
from unittest import mock

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
from experiments import differential
from tool import sheaf_tool as st


class TestSHN009Differential(unittest.TestCase):
    def test_random_cases_cover_at_least_300_inputs(self) -> None:
        cases = differential.generate_decoder_cases()
        self.assertGreaterEqual(len(cases), 300)
        # Must cover zero/sub-eps, (1e-12, 1.0], and > 1.0 norms
        self.assertTrue(any(n2 <= 1e-12 for n2, _, _ in cases))
        self.assertTrue(any(1e-12 < n2 <= 1.0 for n2, _, _ in cases))
        self.assertTrue(any(n2 > 1.0 for n2, _, _ in cases))

    def test_differential_passes_normally(self) -> None:
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rc = differential.main()
        self.assertEqual(rc, 0, buf.getvalue())
        self.assertIn("ALL AGREE", buf.getvalue())

    def test_zero_threshold_mutation_turns_red(self) -> None:
        buf = io.StringIO()
        with mock.patch.object(st, "EPS", 1.0), contextlib.redirect_stdout(buf):
            rc = differential.main()
        self.assertNotEqual(rc, 0, f"EPS=1.0 mutation must fail differential:\n{buf.getvalue()}")
        self.assertIn("DIFFERENTIAL FAILED", buf.getvalue())


if __name__ == "__main__":
    unittest.main()
