"""Differential check: the Bend encoders (bend/PROOF.bend main) and the Python adapters (tool/adapters.py) must emit the
same structural edges for the same concrete inputs, and the Bend verdict decoder must agree with sheaf_tool.verdict on
(1) the raw core reports from every experiment (computing Bend's `zero` flag from raw `hodge.norm2`, never from Python's
verdict string) and (2) 360 seeded random/boundary inputs spanning zero/non-zero norms and share thresholds.
Run from the repo root:  python -m experiments.differential   (needs `bend` on PATH or BEND env, and SHEAF_BIN)
"""
from __future__ import annotations
import os, random, shutil, subprocess, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from tool import adapters as ad, sheaf_tool as st
from experiments import run_all

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# Independent documented zero rule (must NOT be imported from st.EPS or derived from st.verdict):
# a cochain carries no energy iff ||w||^2 <= 1e-12.
RAW_ZERO_EPS = 1e-12
RANDOM_SEED = 20250101
N_RANDOM = 300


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


def bend_main() -> dict[str, str]:
    bend = find_bend()
    p = subprocess.run([bend, os.path.join(ROOT, "bend", "PROOF.bend")], capture_output=True, text=True, timeout=600)
    assert p.returncode == 0, p.stderr[-800:]
    return dict(l.split(":", 1) for l in p.stdout.strip().splitlines() if ":" in l)


def bend_decode_batch(cases: list[tuple[bool, int, int]]) -> list[str]:
    """Run Bend's proved S.decode on all (zero, exact_pm, harm_pm) cases in a single Bend invocation."""
    if not cases:
        return []
    bend = find_bend()
    items = [
        f"Case{{{'True{}' if z else 'False{}'}, {int(e)}n, {int(h)}n}}"
        for z, e, h in cases
    ]
    prog = (
        "import Base\n"
        "import ./Sheaf.bend as S\n\n"
        "type Case is Data:\n"
        "  Case{z: Bool, e: Nat, h: Nat}\n\n"
        "def run_cases(xs: List<&2, Case>) -> String:\n"
        "  match xs:\n"
        "    case Nil{}:\n"
        "      \"\"\n"
        "    case Con{c, t}:\n"
        "      match c:\n"
        "        case Case{z, e, h}:\n"
        "          S.Verdict.show(S.decode(z, e, h)) ++ \",\" ++ run_cases(t)\n\n"
        "def main() -> IO(Unit):\n"
        "  do IO<Unit>:\n"
        "    IO.print(\"batch:\" ++ run_cases([" + ", ".join(items) + "]))\n"
    )
    with tempfile.TemporaryDirectory() as d:
        shutil.copy(os.path.join(ROOT, "bend", "Sheaf.bend"), os.path.join(d, "Sheaf.bend"))
        path = os.path.join(d, "batch_decode.bend")
        with open(path, "w") as f:
            f.write(prog)
        p = subprocess.run([bend, path], capture_output=True, text=True, timeout=300)
        assert p.returncode == 0, p.stderr[-800:]
    for line in p.stdout.splitlines():
        if line.startswith("batch:"):
            vals = [x for x in line[6:].split(",") if x]
            assert len(vals) == len(cases), f"expected {len(cases)} decoded verdicts, got {len(vals)}"
            return vals
    raise RuntimeError(f"missing batch output from bend: {p.stdout!r}")


def py_edges_memory() -> str:
    nodes = [{"id": f"n{i}", "kind": "source", "status": "verified"} for i in range(6)]
    edges = [
        {"u": "n0", "v": "n3", "type": "claim_of"},
        {"u": "n3", "v": "n5", "type": "about"},
        {"u": "n1", "v": "n2", "type": "same_slug"},
        {"u": "n0", "v": "n1", "type": "related"},
    ]
    sp = ad.memory_spec(nodes, edges)
    ids = {n["id"]: i for i, n in enumerate(sp.nodes)}
    return "".join(
        f"{ids[e['u']]}>{ids[e['v']]}:{len(e['Fu'])},{len(e['Fu'])}x{len(e['Fu'][0])},{len(e['Fv'])}x{len(e['Fv'][0])};"
        for e in sp.edges
    )


def py_edges_agents() -> str:
    agents = [f"a{i}" for i in range(4)]
    claims = [
        {"u": "a0", "v": "a1", "delta": [0, 0]},
        {"u": "a1", "v": "a2", "delta": [0, 0]},
        {"u": "a2", "v": "a0", "delta": [0, 0]},
        {"u": "a0", "v": "a3", "delta": [0, 0]},
    ]
    sp = ad.agents_spec(agents, 2, claims)
    ids = {n["id"]: i for i, n in enumerate(sp.nodes)}
    d = 2  # identity maps are omitted in the JSON (the core defaults them); structurally they are d x d
    return "".join(f"{ids[e['u']]}>{ids[e['v']]}:{d},{d}x{d},{d}x{d};" for e in sp.edges)


def py_verdict_from_raw(norm2: float, exact_share: float, harm_share: float) -> str:
    rep = {
        "hodge": {
            "norm2": norm2,
            "exact_share": exact_share,
            "harmonic_share": harm_share,
            "null_shuffled_values": {"degenerate": True},
            "null_random_gaussian": {},
        },
        "h0": {"dim": 1},
        "edges_by_harmonic_energy": [],
        "nodes_by_abs_potential": [],
        "nodes_by_incident_discord": [],
    }
    return st.verdict(rep)["kind"]


def py_verdict_kind(zero: bool, exact_pm: int, harm_pm: int) -> str:
    return py_verdict_from_raw(0.0 if zero else 1.0, exact_pm / 1000.0, harm_pm / 1000.0)


def generate_decoder_cases(seed: int = RANDOM_SEED, n_random: int = N_RANDOM) -> list[tuple[float, int, int]]:
    """Generate deterministic boundary + random (norm2, exact_pm, harm_pm) decoder test cases."""
    cases: list[tuple[float, int, int]] = []
    # Explicit boundary grid around norm2 = 1e-12 (and up through 1.0) and shares around 50 per mille
    norm_grid = [0.0, 1e-16, 1e-13, 1e-12, 1.1e-12, 1e-9, 1e-6, 1e-3, 0.01, 0.5, 1.0, 10.0]
    share_grid = [(0, 0), (50, 50), (51, 50), (50, 51), (51, 51)]
    for n2 in norm_grid:
        for e_pm, h_pm in share_grid:
            cases.append((n2, e_pm, h_pm))

    rng = random.Random(seed)
    near_thr = [0, 1, 48, 49, 50, 51, 52, 53, 948, 949, 950, 951, 1000]
    for i in range(n_random):
        bucket = i % 5
        if bucket == 0:
            n2 = 0.0 if (i % 10 == 0) else 10.0 ** rng.uniform(-16.0, -12.01)
        elif bucket in (1, 2):
            n2 = 10.0 ** rng.uniform(-11.9, 0.0)  # (1e-12, 1.0]
        else:
            n2 = 10.0 ** rng.uniform(0.01, 4.0)  # > 1.0

        if i % 2 == 0:
            e_pm = rng.choice(near_thr)
            h_pm = rng.choice(near_thr)
        else:
            e_pm = rng.randint(0, 1000)
            h_pm = rng.randint(0, 1000 - e_pm)
        cases.append((n2, e_pm, h_pm))
    return cases


def main() -> int:
    b = bend_main()
    checks: dict[str, tuple[str, str]] = {
        "memory_edges": (b["memory"], py_edges_memory()),
        "agents_edges": (b["agents"], py_edges_agents()),
        "decode_table": (
            b["decode"],
            ",".join(
                py_verdict_kind(*c)
                for c in [(True, 900, 100), (False, 1000, 0), (False, 0, 1000), (False, 835, 165)]
            ),
        ),
        "memory_ok": (b["memory_ok"], "True"),
        "agents_ok": (b["agents_ok"], "True"),
    }

    # Replay raw core reports from every experiment: Bend's `zero` flag comes from raw hodge.norm2 <= RAW_ZERO_EPS,
    # never from Python's verdict string.
    raw_reports = run_all.collect_raw_reports()
    exp_names: list[str] = []
    batch_inputs: list[tuple[bool, int, int]] = []
    exp_py_verdicts: list[str] = []
    for name in sorted(raw_reports):
        rep = raw_reports[name]
        h = rep["hodge"]
        norm2 = h.get("norm2", 0.0) or 0.0
        exact_share = h.get("exact_share", 0.0) or 0.0
        harm_share = h.get("harmonic_share", 0.0) or 0.0
        zero = norm2 <= RAW_ZERO_EPS
        e_pm, h_pm = round(exact_share * 1000), round(harm_share * 1000)
        exp_names.append(name)
        batch_inputs.append((zero, e_pm, h_pm))
        exp_py_verdicts.append(st.verdict(rep)["kind"])

    # Seeded boundary + random decoder inputs
    rand_cases = generate_decoder_cases()
    rand_offset = len(batch_inputs)
    rand_py_verdicts: list[str] = []
    for norm2, e_pm, h_pm in rand_cases:
        batch_inputs.append((norm2 <= RAW_ZERO_EPS, e_pm, h_pm))
        rand_py_verdicts.append(py_verdict_from_raw(norm2, e_pm / 1000.0, h_pm / 1000.0))

    bend_verdicts = bend_decode_batch(batch_inputs)

    for i, name in enumerate(exp_names):
        checks[f"verdict:{name}"] = (bend_verdicts[i], exp_py_verdicts[i])

    ok = True
    for k, (a, pyv) in checks.items():
        same = a == pyv
        ok &= same
        print(f"{'OK ' if same else 'MISMATCH'} {k:40s} bend={a!r} python={pyv!r}")

    rand_mismatches: list[tuple[int, tuple[float, int, int], str, str]] = []
    for idx, case in enumerate(rand_cases):
        bv = bend_verdicts[rand_offset + idx]
        pv = rand_py_verdicts[idx]
        if bv != pv:
            rand_mismatches.append((idx, case, bv, pv))
    if rand_mismatches:
        ok = False
        print(
            f"MISMATCH random_decoder ({len(rand_mismatches)}/{len(rand_cases)} mismatches, seed={RANDOM_SEED})"
        )
        for idx, (n2, e_pm, h_pm), bv, pv in rand_mismatches[:10]:
            print(f"  case {idx}: norm2={n2:.3e} exact_pm={e_pm} harm_pm={h_pm} bend={bv!r} python={pv!r}")
    else:
        print(f"OK  {'random_decoder':40s} {len(rand_cases)}/{len(rand_cases)} agree (seed={RANDOM_SEED})")

    print("ALL AGREE" if ok else "DIFFERENTIAL FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
