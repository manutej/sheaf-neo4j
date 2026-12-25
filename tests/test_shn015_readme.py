"""SHN-015 tests: README lists every top-level folder, uses one name, and matches spec.json counts."""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import unittest

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
README_PATH = os.path.join(REPO_ROOT, "README.md")
SPEC_PATH = os.path.join(REPO_ROOT, "neo4j", "v2", "spec.json")
BEND_LAWS_PATH = os.path.join(REPO_ROOT, "bend", "LAWS.bend")
HS_LAWS_PATH = os.path.join(REPO_ROOT, "haskell", "Laws.hs")
CI_WORKFLOW_PATH = os.path.join(REPO_ROOT, ".github", "workflows", "sheaf-chrono.yml")
RUNBOOK_PATH = os.path.join(REPO_ROOT, "neo4j", "RUNBOOK.md")
EXPLAINER_INDEX_PATH = os.path.join(REPO_ROOT, "neo4j", "explainer", "index.html")
EXPLAINER_V2_PATH = os.path.join(REPO_ROOT, "neo4j", "explainer", "v2.html")
COUNTS_SCRIPT = os.path.join(REPO_ROOT, "scripts", "readme_counts.py")

BEGIN_MARKER = "<!-- BEGIN:spec-counts -->"
END_MARKER = "<!-- END:spec-counts -->"


class TestShn015Readme(unittest.TestCase):
    def setUp(self) -> None:
        with open(README_PATH, encoding="utf-8") as f:
            self.readme = f.read()

    def test_single_repo_name_in_readme_and_ci(self) -> None:
        first_line = self.readme.splitlines()[0].strip()
        self.assertEqual(first_line, "# sheaf-neo4j", f"Expected '# sheaf-neo4j', got {first_line!r}")
        self.assertNotIn("sheaf-products", self.readme, "README.md still references old name 'sheaf-products'")

        with open(CI_WORKFLOW_PATH, encoding="utf-8") as f:
            ci = f.read()
        self.assertNotIn("sheaf-products", ci, ".github/workflows/sheaf-chrono.yml still uses 'sheaf-products'")
        self.assertIn("path: sheaf-neo4j", ci)
        self.assertIn("sheaf-neo4j/rust/sheaf-chrono", ci)
        self.assertIn("sheaf-neo4j/rust/sheaf-graph", ci)

        for rel_path, full_path in (
            ("neo4j/RUNBOOK.md", RUNBOOK_PATH),
            ("neo4j/explainer/index.html", EXPLAINER_INDEX_PATH),
            ("neo4j/explainer/v2.html", EXPLAINER_V2_PATH),
        ):
            with open(full_path, encoding="utf-8") as f:
                content = f.read()
            self.assertNotIn(
                "sheaf-products",
                content,
                f"{rel_path} still references old name 'sheaf-products'",
            )

    def test_every_top_level_folder_listed_in_readme(self) -> None:
        # Extract the fenced code block inside the "## Repository layout" section only.
        section_match = re.search(
            r"^##\s+Repository layout\s*\n(.*?)(?=^##\s+|\Z)",
            self.readme,
            re.M | re.S,
        )
        self.assertIsNotNone(section_match, "README.md missing '## Repository layout' section")
        section_body = section_match.group(1)

        code_match = re.search(r"```[^\n]*\n(.*?)\n```", section_body, re.S)
        self.assertIsNotNone(
            code_match,
            "README.md '## Repository layout' section missing fenced code block",
        )
        layout_block = code_match.group(1)

        row_dirs: list[str] = []
        for raw_line in layout_block.splitlines():
            line = raw_line.strip()
            if not line:
                continue
            m = re.match(r"^([A-Za-z0-9._-]+)/\s+\S", line)
            self.assertIsNotNone(
                m,
                f"Malformed row in 'Repository layout' code block (expected '<dir>/ <description>'): {raw_line!r}",
            )
            row_dirs.append(m.group(1))

        self.assertEqual(
            len(row_dirs),
            len(set(row_dirs)),
            f"Duplicate directory rows in 'Repository layout' code block: {row_dirs}",
        )

        # Include all non-hidden top-level folders plus `.github`, while ignoring
        # transient local tool/cache dot-directories such as `.git` or `.pytest_cache`.
        top_dirs = sorted(
            entry
            for entry in os.listdir(REPO_ROOT)
            if os.path.isdir(os.path.join(REPO_ROOT, entry))
            and (not entry.startswith(".") or entry == ".github")
        )
        self.assertIn("scripts", top_dirs, "Expected top-level scripts/ directory to exist")
        missing = [d for d in top_dirs if d not in row_dirs]
        self.assertEqual(
            missing,
            [],
            f"Top-level folders missing a row in README.md 'Repository layout' code block: {missing}",
        )

    def test_readme_counts_generated_from_spec_json(self) -> None:
        self.assertIn(BEGIN_MARKER, self.readme, f"README.md missing {BEGIN_MARKER}")
        self.assertIn(END_MARKER, self.readme, f"README.md missing {END_MARKER}")
        start = self.readme.index(BEGIN_MARKER) + len(BEGIN_MARKER)
        end = self.readme.index(END_MARKER)
        block = self.readme[start:end]

        with open(SPEC_PATH, encoding="utf-8") as f:
            spec = json.load(f)
        nodes = len(spec["nodes"])
        nodes_exec = sum(1 for n in spec["nodes"] if n.get("status") == "executed")
        nodes_target = sum(1 for n in spec["nodes"] if n.get("status") == "target")
        edges = len(spec["edges"])
        laws = len(spec["laws"])
        executed_tiers = {"R", "X", "S", "C", "P"}
        laws_exec = sum(1 for l in spec["laws"] if l.get("tier") in executed_tiers)
        laws_target = sum(1 for l in spec["laws"] if l.get("tier") not in executed_tiers)
        rxs_tests_named = sum(
            1 for l in spec["laws"] if l.get("tier") in {"R", "X", "S"} and l.get("test")
        )
        holes = len(spec["holes"])
        addresses = len(spec["addresses"])

        with open(BEND_LAWS_PATH, encoding="utf-8") as f:
            bend_laws = len(re.findall(r"^law [A-Za-z0-9_]+", f.read(), re.M))
        with open(HS_LAWS_PATH, encoding="utf-8") as f:
            hs_props = len(re.findall(r'^  [,\[] \("[A-Za-z0-9_]+"', f.read(), re.M))

        for label, value in (
            ("spec nodes", nodes),
            ("spec executed nodes", nodes_exec),
            ("spec target nodes", nodes_target),
            ("spec edges", edges),
            ("spec laws", laws),
            ("spec executed-tier laws", laws_exec),
            ("spec target-tier laws", laws_target),
            ("spec R/X/S named tests", rxs_tests_named),
            ("spec holes", holes),
            ("spec P1 rows", addresses),
            ("Bend laws", bend_laws),
            ("Haskell properties", hs_props),
        ):
            self.assertRegex(
                block,
                rf"\b{value}\b",
                f"Generated README counts block missing {label} ({value}):\n{block}",
            )

        self.assertTrue(os.path.isfile(COUNTS_SCRIPT), f"Missing count generator script {COUNTS_SCRIPT}")
        proc = subprocess.run(
            [sys.executable, COUNTS_SCRIPT, "--check"],
            capture_output=True,
            text=True,
            cwd=REPO_ROOT,
            timeout=15,
        )
        self.assertEqual(
            proc.returncode,
            0,
            f"scripts/readme_counts.py --check failed (exit {proc.returncode}):\n"
            f"stdout:\n{proc.stdout}\nstderr:\n{proc.stderr}",
        )


if __name__ == "__main__":
    unittest.main()
