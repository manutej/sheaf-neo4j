"""A6 red-first gate: experiments/run_all.py must compare verdicts to an explicit table and exit 1 on mismatch.

Forcing every verdict kind to "consistent" must not be reported as a successful recall run.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SHEAF_BIN = os.environ.get("SHEAF_BIN") or shutil.which("sheaf") or os.path.expanduser("~/sheaf-core/target/release/sheaf")
RESULTS = os.path.join(ROOT, "experiments", "results.json")


def _env() -> dict[str, str]:
    env = os.environ.copy()
    env["SHEAF_BIN"] = SHEAF_BIN
    env["PYTHONPATH"] = ROOT + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    return env


@unittest.skipUnless(os.path.exists(SHEAF_BIN), f"sheaf binary not found at {SHEAF_BIN}")
class RunAllGateTests(unittest.TestCase):
    def setUp(self) -> None:
        self._results_backup = None
        if os.path.exists(RESULTS):
            with open(RESULTS, "rb") as f:
                self._results_backup = f.read()

    def tearDown(self) -> None:
        if self._results_backup is None:
            if os.path.exists(RESULTS):
                os.remove(RESULTS)
        else:
            with open(RESULTS, "wb") as f:
                f.write(self._results_backup)

    def test_honest_run_matches_expected_table(self) -> None:
        p = subprocess.run(
            [sys.executable, "-m", "experiments.run_all"],
            cwd=ROOT,
            env=_env(),
            capture_output=True,
            text=True,
        )
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("hit=True", p.stdout)

    def test_forced_consistent_verdicts_exit_nonzero(self) -> None:
        driver = r"""
import runpy
import sys
from tool import sheaf_tool as st

_orig = st.verdict

def _forced(rep):
    v = _orig(rep)
    v["kind"] = "consistent"
    return v

st.verdict = _forced
sys.argv = ["experiments.run_all"]
runpy.run_module("experiments.run_all", run_name="__main__")
"""
        p = subprocess.run(
            [sys.executable, "-c", driver],
            cwd=ROOT,
            env=_env(),
            capture_output=True,
            text=True,
        )
        out = p.stdout + p.stderr
        self.assertIn("consistent", out)
        self.assertNotEqual(
            p.returncode,
            0,
            "forcing every verdict to 'consistent' must fail the gate; got exit 0\n" + out,
        )


if __name__ == "__main__":
    unittest.main()
