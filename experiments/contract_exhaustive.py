"""Exhaustive cross-check of the Product 1 detection contract across all three layers.

Bend proves (LAWS L8–L10) that, on the abstract data, a related/same_slug/about/logged edge flags iff the statuses
differ and a claim_of edge flags iff level(source) != assert_level(claim), for EVERY status pair. This script first
reads the proved level and assert_level tables directly by running Bend on bend/print_table.bend (which imports the
proved bend/Sheaf.bend) and verifies that the Python copies (LEVEL, ASSERT_LEVEL, tool/adapters.py STATUS) and Rust
copies (rust/sheaf-audit/src/types.rs Status::level and detect.rs assert_level) match the proved Bend table. It then
runs the full 210-case universe (7x7 status pairs x 4 edge types + 7x2 claim cases) through the Python adapter and the
Rust core, checking that the core's floating-point discord equals Bend's integer discord to 1e-9 and flags agree.
Run from the repo root: python -m experiments.contract_exhaustive
"""
from __future__ import annotations
import itertools, os, re, shutil, subprocess, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from tool import sheaf_tool as st, adapters as ad

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LEVEL = {"verified": 6, "partly verified": 5, "search-verified": 4, "claimed": 3, "unverified": 2, "not found": 1, "refuted": 0}
ASSERT_LEVEL = {1: 6, 0: 2}

RUST_VARIANT_TO_STATUS = {
    "Verified": "verified",
    "Partly": "partly verified",
    "SearchVerified": "search-verified",
    "Claimed": "claimed",
    "Unverified": "unverified",
    "NotFound": "not found",
    "Refuted": "refuted",
}


def find_bend() -> str:
    for cand in (
        os.environ.get("BEND"),
        shutil.which("bend"),
        os.path.expanduser("~/.bend/bin/bend"),
        os.path.expanduser("~/.local/bin/bend"),
    ):
        if cand and os.path.exists(cand):
            return cand
    raise RuntimeError("bend binary not found; set BEND env var")


def read_bend_tables(bend_dir: str | None = None) -> tuple[dict[str, int], dict[int, int]]:
    """Run Bend on print_table.bend (which imports ./Sheaf.bend) and parse level / assert_level."""
    bdir = bend_dir or os.path.join(ROOT, "bend")
    prog = os.path.join(bdir, "print_table.bend")
    p = subprocess.run([find_bend(), prog], capture_output=True, text=True, timeout=300)
    if p.returncode != 0:
        raise RuntimeError(f"bend failed on {prog}: {p.stderr[-800:]}")
    levels: dict[str, int] = {}
    assert_levels: dict[int, int] = {}
    for line in p.stdout.splitlines():
        if line.startswith("level:") and "=" in line:
            k, v = line[len("level:"):].split("=", 1)
            levels[k.strip()] = int(v.strip())
        elif line.startswith("assert_level:") and "=" in line:
            k, v = line[len("assert_level:"):].split("=", 1)
            assert_levels[int(k.strip())] = int(v.strip())
    if set(levels.keys()) != set(RUST_VARIANT_TO_STATUS.values()):
        raise RuntimeError(f"unexpected Bend level keys: {sorted(levels.keys())}")
    if set(assert_levels.keys()) != {0, 1}:
        raise RuntimeError(f"unexpected Bend assert_level keys: {sorted(assert_levels.keys())}")
    return levels, assert_levels


def read_rust_tables(
    types_rs: str | None = None,
    detect_rs: str | None = None,
) -> tuple[dict[str, int], dict[int, int]]:
    """Extract Status::level() from types.rs and assert_level() from detect.rs."""
    tpath = types_rs or os.path.join(ROOT, "rust", "sheaf-audit", "src", "types.rs")
    dpath = detect_rs or os.path.join(ROOT, "rust", "sheaf-audit", "src", "detect.rs")

    with open(tpath) as f:
        tsrc = f.read()
    m_fn = re.search(r"pub\s+fn\s+level\s*\(\s*self\s*\)\s*->\s*u64\s*\{(.*?)\n\s*\}", tsrc, re.S)
    if not m_fn:
        raise RuntimeError(f"could not locate Status::level() in {tpath}")
    levels: dict[str, int] = {}
    for var, val in re.findall(r"Status::(\w+)\s*=>\s*(\d+)", m_fn.group(1)):
        if var in RUST_VARIANT_TO_STATUS:
            levels[RUST_VARIANT_TO_STATUS[var]] = int(val)

    with open(dpath) as f:
        dsrc = f.read()
    m_if = re.search(
        r"pub\s+fn\s+assert_level\s*\(\s*assertive\s*:\s*bool\s*\)\s*->\s*u64\s*\{\s*if\s+assertive\s*\{\s*(\d+)\s*\}\s*else\s*\{\s*(\d+)\s*\}\s*\}",
        dsrc,
        re.S,
    )
    assert_levels: dict[int, int] = {}
    if m_if:
        assert_levels = {1: int(m_if.group(1)), 0: int(m_if.group(2))}
    else:
        m_match = re.search(r"pub\s+fn\s+assert_level\s*\(\s*assertive\s*:\s*bool\s*\)\s*->\s*u64\s*\{(.*?)\}", dsrc, re.S)
        if m_match:
            for b, val in re.findall(r"\b(true|false)\s*=>\s*(\d+)", m_match.group(1)):
                assert_levels[1 if b == "true" else 0] = int(val)
    if not assert_levels:
        raise RuntimeError(f"could not locate assert_level() in {dpath}")
    return levels, assert_levels


def check_tables(
    bend_dir: str | None = None,
    py_level: dict[str, int] | None = None,
    py_assert_level: dict[int, int] | None = None,
    types_rs: str | None = None,
    detect_rs: str | None = None,
    py_adapter_status: dict[str, float] | None = None,
) -> tuple[dict[str, int], dict[int, int], list[str]]:
    """Compare Python and Rust level/assert_level tables against Bend's proved Sheaf.bend output."""
    bend_levels, bend_assert = read_bend_tables(bend_dir)
    rust_levels, rust_assert = read_rust_tables(types_rs, detect_rs)
    py_l = LEVEL if py_level is None else py_level
    py_a = ASSERT_LEVEL if py_assert_level is None else py_assert_level
    ad_s = ad.STATUS if py_adapter_status is None else py_adapter_status

    mismatches: list[str] = []
    for k in sorted(set(bend_levels) | set(py_l)):
        if bend_levels.get(k) != py_l.get(k):
            mismatches.append(f"python LEVEL[{k!r}]={py_l.get(k)} != bend={bend_levels.get(k)}")
    for k in sorted(set(bend_assert) | set(py_a)):
        if bend_assert.get(k) != py_a.get(k):
            mismatches.append(f"python ASSERT_LEVEL[{k!r}]={py_a.get(k)} != bend={bend_assert.get(k)}")
    for k in sorted(set(bend_levels) | set(ad_s)):
        if k not in ad_s or k not in bend_levels:
            mismatches.append(f"python adapters.STATUS missing key {k!r}")
        else:
            expected_s = (bend_levels[k] - 2) / ad.G
            if abs(ad_s[k] - expected_s) > 1e-12:
                mismatches.append(f"python adapters.STATUS[{k!r}]={ad_s[k]} != (bend {bend_levels[k]}-2)/{ad.G}={expected_s}")
    for k in sorted(set(bend_levels) | set(rust_levels)):
        if bend_levels.get(k) != rust_levels.get(k):
            mismatches.append(f"rust Status::level({k!r})={rust_levels.get(k)} != bend={bend_levels.get(k)}")
    for k in sorted(set(bend_assert) | set(rust_assert)):
        if bend_assert.get(k) != rust_assert.get(k):
            mismatches.append(f"rust detect::assert_level({k!r})={rust_assert.get(k)} != bend={bend_assert.get(k)}")
    return bend_levels, bend_assert, mismatches


def bend_rule_related(a: str, b: str, levels: dict[str, int] = LEVEL) -> tuple[int, bool]:
    d = (levels[a] - levels[b]) ** 2
    return d, d > 0


def bend_rule_claim(src: str, assertive: int, levels: dict[str, int] = LEVEL, assert_levels: dict[int, int] = ASSERT_LEVEL) -> tuple[int, bool]:
    d = (levels[src] - assert_levels[assertive]) ** 2
    return d, d > 0


def main() -> int:
    bend_levels, bend_assert, table_mism = check_tables()
    if table_mism:
        for m in table_mism:
            print("TABLE MISMATCH:", m)
        print("CONTRACT BROKEN (table mismatch against bend/Sheaf.bend)")
        return 1
    print(f"tables: Bend == Python == Rust ({len(bend_levels)} status levels, {len(bend_assert)} assert_levels)")

    nodes, edges, expect = [], [], {}
    k = 0
    for t in ("related", "same_slug", "about", "logged"):
        for a, b in itertools.product(bend_levels, bend_levels):
            u, v = f"u{k}", f"v{k}"
            k += 1
            nodes += [{"id": u, "kind": "source", "status": a}, {"id": v, "kind": "source", "status": b}]
            edges.append({"u": u, "v": v, "type": t})
            expect[f"{t}:{u}->{v}"] = bend_rule_related(a, b, bend_levels)
    for src, asrt in itertools.product(bend_levels, (0, 1)):
        u, v = f"s{k}", f"c{k}"
        k += 1
        nodes += [{"id": u, "kind": "source", "status": src}, {"id": v, "kind": "claim", "status": src, "assertive": asrt}]
        edges.append({"u": u, "v": v, "type": "claim_of"})
        expect[f"claim_of:{u}->{v}"] = bend_rule_claim(src, asrt, bend_levels, bend_assert)
    spec = ad.memory_spec(nodes, edges)
    spec.options["top"] = len(edges)
    rep = st.sheaf_analyze(spec)
    got = {e["label"]: e["discord"] for e in rep["edges_by_discord"]}
    # the report lists only discord > 0; absent means 0
    worst = 0.0
    mism = []
    for lab, (d_bend, f_bend) in expect.items():
        d_core = got.get(lab, 0.0)
        worst = max(worst, abs(d_core - d_bend))
        if abs(d_core - d_bend) > 1e-9 or (d_core > 0.5) != f_bend:
            mism.append((lab, d_core, d_bend, f_bend))
    print(f"cases: {len(expect)} (4 edge types x 49 status pairs + 14 claim_of) | worst |discord_core - discord_bend| = {worst:.2e} | mismatches = {len(mism)} | wall {rep['_tool']['wall_s']} s")
    for m in mism[:10]:
        print("MISMATCH", m)
    print("CONTRACT HOLDS ACROSS BEND / PYTHON / RUST" if not mism else "CONTRACT BROKEN")
    return 1 if mism else 0


if __name__ == "__main__":
    sys.exit(main())
