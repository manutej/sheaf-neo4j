"""Tests for SHN-007: bridge A must require the seven expected lines and reject two silent programs."""
from __future__ import annotations
import os
import subprocess
import tempfile
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHECK_BRIDGE = os.path.join(ROOT, "haskell", "check_bridge.sh")

VALID_SEVEN = (
    "memory:0>3:1,1x2,1x2;3>5:1,1x2,1x2;1>2:1,1x2,1x2;0>1:1,1x2,1x2;\n"
    "memory_ok:True\n"
    "agents:0>1:2,2x2,2x2;1>2:2,2x2,2x2;2>0:2,2x2,2x2;0>3:2,2x2,2x2;\n"
    "agents_ok:True\n"
    "decode:consistent,local,cyclic,mixed\n"
    "fill:0>4:1,1x2,1x1;4>2:1,1x1,1x2;1>3:1,1x2,1x2;\n"
    "diff_new:2,False,True\n"
)


def run_check(bend_text: str, hs_text: str) -> subprocess.CompletedProcess[str]:
    with tempfile.TemporaryDirectory() as d:
        b = os.path.join(d, "bend.out")
        h = os.path.join(d, "hs.out")
        diff = os.path.join(d, "bridge.diff")
        with open(b, "w") as f:
            f.write(bend_text)
        with open(h, "w") as f:
            f.write(hs_text)
        return subprocess.run(
            ["bash", CHECK_BRIDGE, b, h, diff],
            capture_output=True,
            text=True,
            check=False,
        )


class TestSHN007Bridge(unittest.TestCase):
    def test_two_empty_outputs_fail(self) -> None:
        r = run_check("", "")
        self.assertNotEqual(r.returncode, 0, f"two silent programs must fail, got stdout={r.stdout!r}")

    def test_genuine_seven_line_match_passes(self) -> None:
        r = run_check(VALID_SEVEN, VALID_SEVEN)
        self.assertEqual(r.returncode, 0, f"expected pass, got stdout={r.stdout!r} stderr={r.stderr!r}")
        self.assertIn("BRIDGE-A: identical (7 lines)", r.stdout)

    def test_six_line_match_fails(self) -> None:
        six = "".join(VALID_SEVEN.splitlines(keepends=True)[:-1])
        r = run_check(six, six)
        self.assertNotEqual(r.returncode, 0, f"6-line match must fail, got stdout={r.stdout!r}")

    def test_duplicate_prefix_seven_lines_fails(self) -> None:
        lines = VALID_SEVEN.splitlines(keepends=True)
        dup = "".join(lines[:-1] + [lines[0]])
        r = run_check(dup, dup)
        self.assertNotEqual(r.returncode, 0, f"duplicate prefix must fail, got stdout={r.stdout!r}")

    def test_differing_seven_lines_fails(self) -> None:
        other = VALID_SEVEN.replace("memory_ok:True", "memory_ok:False")
        r = run_check(VALID_SEVEN, other)
        self.assertNotEqual(r.returncode, 0, f"differing outputs must fail, got stdout={r.stdout!r}")
        self.assertIn("BRIDGE-A: DIFFERS", r.stdout)


if __name__ == "__main__":
    unittest.main()
