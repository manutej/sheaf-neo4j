"""A7 red-first gate: bend/mutate.sh must count a kill only on an explicit proof failure.

A stand-in prover that hangs, crashes, or is missing must be an error, not a KILLED count.
"""
from __future__ import annotations

import os
import shutil
import stat
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BEND_DIR = os.path.join(ROOT, "bend")
MUTATE = os.path.join(BEND_DIR, "mutate.sh")


def _write_exec(path: str, body: str) -> None:
    with open(path, "w") as f:
        f.write(body)
    os.chmod(path, os.stat(path).st_mode | stat.S_IEXEC)


def _stage_mutate(workdir: str) -> str:
    """Copy the mutation gate and Bend sources; shorten the prover timeout so a hang fails fast."""
    for name in ("Sheaf.bend", "LAWS.bend", "PROOF.bend", "mutate.sh"):
        shutil.copy(os.path.join(BEND_DIR, name), os.path.join(workdir, name))
    mutate = os.path.join(workdir, "mutate.sh")
    with open(mutate) as f:
        text = f.read()
    text = text.replace("timeout 300", "timeout 1")
    text = text.replace('timeout "$TIMEOUT"', "timeout 1")
    text = text.replace("timeout \"$TIMEOUT\"", "timeout 1")
    with open(mutate, "w") as f:
        f.write(text)
    os.chmod(mutate, os.stat(mutate).st_mode | stat.S_IEXEC)
    return mutate


def _run_mutate(mutate: str, workdir: str, env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    outdir = os.path.join(workdir, "out")
    os.makedirs(outdir, exist_ok=True)
    return subprocess.run(
        ["bash", mutate, outdir],
        cwd=workdir,
        env=env,
        capture_output=True,
        text=True,
        timeout=90,
    )


class MutateGateTests(unittest.TestCase):
    def test_hanging_prover_is_error_not_kill(self) -> None:
        with tempfile.TemporaryDirectory() as work:
            mutate = _stage_mutate(work)
            bindir = os.path.join(work, "bin")
            os.makedirs(bindir)
            _write_exec(
                os.path.join(bindir, "bend"),
                """#!/usr/bin/env bash
# Typecheck succeeds; the proof run hangs.
if [[ "$*" == *PROOF.bend* ]]; then sleep 30; fi
echo "ALL PROOFS CHECK"
echo "Use --verdict for mathematical validity."
exit 0
""",
            )
            env = os.environ.copy()
            env["PATH"] = bindir + os.pathsep + env.get("PATH", "")
            env["MUTATE_TIMEOUT"] = "1"
            p = _run_mutate(mutate, work, env)
            out = p.stdout + p.stderr
            self.assertNotEqual(p.returncode, 0, out)
            self.assertNotRegex(out, r": KILLED\b", "hang/timeout must not count as a kill\n" + out)
            self.assertRegex(out, r"ERROR|timed out|timeout", "hang/timeout must be reported as an error\n" + out)

    def test_crashing_prover_is_error_not_kill(self) -> None:
        with tempfile.TemporaryDirectory() as work:
            mutate = _stage_mutate(work)
            bindir = os.path.join(work, "bin")
            os.makedirs(bindir)
            _write_exec(
                os.path.join(bindir, "bend"),
                """#!/usr/bin/env bash
if [[ "$*" == *PROOF.bend* ]]; then echo "Segmentation fault" >&2; exit 139; fi
echo "ALL PROOFS CHECK"
echo "Use --verdict for mathematical validity."
exit 0
""",
            )
            env = os.environ.copy()
            env["PATH"] = bindir + os.pathsep + env.get("PATH", "")
            p = _run_mutate(mutate, work, env)
            out = p.stdout + p.stderr
            self.assertNotEqual(p.returncode, 0, out)
            self.assertNotRegex(out, r": KILLED\b", "crash must not count as a kill\n" + out)
            self.assertRegex(out, r"ERROR|crash", "crash must be reported as an error\n" + out)

    def test_missing_prover_is_error_not_kill(self) -> None:
        with tempfile.TemporaryDirectory() as work:
            mutate = _stage_mutate(work)
            env = os.environ.copy()
            env["PATH"] = "/usr/bin:/bin"
            env.pop("BEND", None)
            p = _run_mutate(mutate, work, env)
            out = p.stdout + p.stderr
            self.assertNotEqual(p.returncode, 0, out)
            self.assertNotRegex(out, r": KILLED\b", "missing prover must not count as a kill\n" + out)
            self.assertRegex(out, r"ERROR|missing|not found", "missing prover must be reported as an error\n" + out)


if __name__ == "__main__":
    unittest.main()
