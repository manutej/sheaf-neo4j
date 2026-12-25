#!/usr/bin/env python3
"""Generate or verify the specification and law counts block in README.md.

Reads neo4j/v2/spec.json (plus bend/LAWS.bend, bend/OPEN.bend, haskell/Laws.hs)
and renders the Markdown block between:
  <!-- BEGIN:spec-counts -->
  <!-- END:spec-counts -->

Usage:
  python3 scripts/readme_counts.py           # print generated block to stdout
  python3 scripts/readme_counts.py --write   # update README.md in place
  python3 scripts/readme_counts.py --check   # exit 0 if README.md matches, 1 otherwise
"""
from __future__ import annotations

import argparse
import collections
import difflib
import json
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
README_PATH = os.path.join(REPO_ROOT, "README.md")
SPEC_PATH = os.path.join(REPO_ROOT, "neo4j", "v2", "spec.json")
BEND_LAWS_PATH = os.path.join(REPO_ROOT, "bend", "LAWS.bend")
BEND_OPEN_PATH = os.path.join(REPO_ROOT, "bend", "OPEN.bend")
HS_LAWS_PATH = os.path.join(REPO_ROOT, "haskell", "Laws.hs")

BEGIN_MARKER = "<!-- BEGIN:spec-counts -->"
END_MARKER = "<!-- END:spec-counts -->"

_TIER_ORDER = ("R", "X", "S", "C", "P", "B", "H", "TARGET")


def collect_counts() -> dict[str, object]:
    with open(SPEC_PATH, encoding="utf-8") as f:
        spec = json.load(f)

    nodes = spec["nodes"]
    edges = spec["edges"]
    laws = spec["laws"]
    holes = spec["holes"]
    addresses = spec.get("addresses", {})

    nodes_exec = sum(1 for n in nodes if n.get("status") == "executed")
    nodes_target = sum(1 for n in nodes if n.get("status") == "target")
    executed_tiers = {"R", "X", "S", "C", "P"}
    laws_exec = sum(1 for l in laws if l.get("tier") in executed_tiers)
    laws_target = sum(1 for l in laws if l.get("tier") not in executed_tiers)
    rxs_tests_named = sum(1 for l in laws if l.get("tier") in {"R", "X", "S"} and l.get("test"))
    tier_counts = collections.Counter(l.get("tier") for l in laws)

    with open(BEND_LAWS_PATH, encoding="utf-8") as f:
        bend_laws = len(re.findall(r"^law [A-Za-z0-9_]+", f.read(), re.M))
    with open(BEND_OPEN_PATH, encoding="utf-8") as f:
        bend_open = len(re.findall(r"^law [A-Za-z0-9_]+", f.read(), re.M))
    with open(HS_LAWS_PATH, encoding="utf-8") as f:
        hs_props = len(re.findall(r'^  [,\[] \("[A-Za-z0-9_]+"', f.read(), re.M))

    return {
        "spec_version": spec.get("version", ""),
        "nodes": len(nodes),
        "nodes_exec": nodes_exec,
        "nodes_target": nodes_target,
        "edges": len(edges),
        "laws": len(laws),
        "laws_exec": laws_exec,
        "laws_target": laws_target,
        "rxs_tests_named": rxs_tests_named,
        "tier_counts": tier_counts,
        "holes": len(holes),
        "addresses": len(addresses),
        "bend_laws": bend_laws,
        "bend_open": bend_open,
        "hs_props": hs_props,
    }


def render_block(c: dict[str, object]) -> str:
    tier_counts: collections.Counter[str] = c["tier_counts"]  # type: ignore[assignment]
    ordered_tiers = [t for t in _TIER_ORDER if tier_counts.get(t)] + sorted(
        t for t in tier_counts if t not in _TIER_ORDER
    )
    tier_str = ", ".join(f"{t}={tier_counts[t]}" for t in ordered_tiers)
    lines = [
        BEGIN_MARKER,
        "| Source | Metric | Count | Breakdown |",
        "| --- | --- | ---: | --- |",
        f"| `neo4j/v2/spec.json` (v{c['spec_version']}) | Nodes | {c['nodes']} | {c['nodes_exec']} executed, {c['nodes_target']} target |",
        f"| `neo4j/v2/spec.json` | Edges | {c['edges']} | Sibling interface edges |",
        f"| `neo4j/v2/spec.json` | Laws | {c['laws']} | {c['laws_exec']} executed-tier, {c['laws_target']} target-tier ({tier_str}); {c['rxs_tests_named']} R/X/S tests named |",
        f"| `neo4j/v2/spec.json` | Holes | {c['holes']} | Declared specification gaps |",
        f"| `neo4j/v2/spec.json` | Addressed P1 rows | {c['addresses']} | Adversarial ledger P1 rows mapped to laws/holes |",
        f"| `bend/LAWS.bend` | Bend laws | {c['bend_laws']} | Kernel-checked abstract laws (`bend/OPEN.bend`: {c['bend_open']} open) |",
        f"| `haskell/Laws.hs` | Haskell properties | {c['hs_props']} | QuickCheck properties mirroring Bend laws + H-only laws |",
        END_MARKER,
    ]
    return "\n".join(lines)


def replace_block(readme_text: str, new_block: str) -> str:
    if BEGIN_MARKER not in readme_text or END_MARKER not in readme_text:
        raise ValueError(f"README.md must contain {BEGIN_MARKER} and {END_MARKER}")
    start = readme_text.index(BEGIN_MARKER)
    end = readme_text.index(END_MARKER) + len(END_MARKER)
    if end <= start:
        raise ValueError("Markers are out of order in README.md")
    return readme_text[:start] + new_block + readme_text[end:]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate or check README.md spec counts.")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="Update README.md between markers.")
    mode.add_argument("--check", action="store_true", help="Exit 1 if README.md is out of date.")
    args = parser.parse_args(argv)

    block = render_block(collect_counts())
    if not args.write and not args.check:
        print(block)
        return 0

    with open(README_PATH, encoding="utf-8") as f:
        current = f.read()

    try:
        updated = replace_block(current, block)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    if args.write:
        with open(README_PATH, "w", encoding="utf-8") as f:
            f.write(updated)
        print(f"Updated {README_PATH}")
        return 0

    if current == updated:
        print("README.md counts match neo4j/v2/spec.json (and Bend/Haskell law files).")
        return 0

    diff = difflib.unified_diff(
        current.splitlines(keepends=True),
        updated.splitlines(keepends=True),
        fromfile="README.md (current)",
        tofile="README.md (generated)",
    )
    sys.stderr.writelines(diff)
    print(
        "\nREADME.md counts are out of date. Run: python3 scripts/readme_counts.py --write",
        file=sys.stderr,
    )
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
