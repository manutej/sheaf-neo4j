"""Differential check: the Bend encoders (bend/PROOF.bend main) and the Python adapters (tool/adapters.py) must emit the
same structural edges for the same inputs, and the Bend verdict decoder must agree with sheaf_tool.verdict on the
shares every experiment produced. Bend proves the encoders are structurally sound (LAWS L1–L3); this test proves
the Python mirror is the same function on concrete inputs, which is what the runtime path actually executes.
Run from the repo root:  python -m experiments.differential   (needs `bend` on PATH or BEND env)
"""
from __future__ import annotations
import json, os, subprocess, sys, shutil
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from tool import adapters as ad, sheaf_tool as st

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BEND = os.environ.get("BEND") or shutil.which("bend") or os.path.expanduser("~/.local/bin/bend")

def bend_main() -> dict[str, str]:
    p = subprocess.run([BEND, os.path.join(ROOT, "bend", "PROOF.bend")], capture_output=True, text=True, timeout=600)
    assert p.returncode == 0, p.stderr[-800:]
    return dict(l.split(":", 1) for l in p.stdout.strip().splitlines() if ":" in l)

def py_edges_memory() -> str:
    nodes = [{"id": f"n{i}", "kind": "source", "status": "verified"} for i in range(6)]
    edges = [{"u": "n0", "v": "n3", "type": "claim_of"}, {"u": "n3", "v": "n5", "type": "about"}, {"u": "n1", "v": "n2", "type": "same_slug"}, {"u": "n0", "v": "n1", "type": "related"}]
    sp = ad.memory_spec(nodes, edges)
    ids = {n["id"]: i for i, n in enumerate(sp.nodes)}
    return "".join(f"{ids[e['u']]}>{ids[e['v']]}:{len(e['Fu'])},{len(e['Fu'])}x{len(e['Fu'][0])},{len(e['Fv'])}x{len(e['Fv'][0])};" for e in sp.edges)

def py_edges_agents() -> str:
    agents = [f"a{i}" for i in range(4)]
    claims = [{"u": "a0", "v": "a1", "delta": [0, 0]}, {"u": "a1", "v": "a2", "delta": [0, 0]}, {"u": "a2", "v": "a0", "delta": [0, 0]}, {"u": "a0", "v": "a3", "delta": [0, 0]}]
    sp = ad.agents_spec(agents, 2, claims)
    ids = {n["id"]: i for i, n in enumerate(sp.nodes)}
    d = 2  # identity maps are omitted in the JSON (the core defaults them); structurally they are d x d
    return "".join(f"{ids[e['u']]}>{ids[e['v']]}:{d},{d}x{d},{d}x{d};" for e in sp.edges)

def py_verdict_kind(zero: bool, exact_pm: int, harm_pm: int) -> str:
    rep = {"hodge": {"norm2": 0.0 if zero else 1.0, "exact_share": exact_pm / 1000, "harmonic_share": harm_pm / 1000, "null_shuffled_values": {"degenerate": True}, "null_random_gaussian": {}},
           "h0": {"dim": 1}, "edges_by_harmonic_energy": [], "nodes_by_abs_potential": [], "nodes_by_incident_discord": []}
    return st.verdict(rep)["kind"]

if __name__ == "__main__":
    b = bend_main()
    checks = {
        "memory_edges": (b["memory"], py_edges_memory()),
        "agents_edges": (b["agents"], py_edges_agents()),
        "decode_table": (b["decode"], ",".join(py_verdict_kind(*c) for c in [(True, 900, 100), (False, 1000, 0), (False, 0, 1000), (False, 835, 165)])),
        "memory_ok": (b["memory_ok"], "True"), "agents_ok": (b["agents_ok"], "True"),
    }
    # the verdicts the experiments produced, replayed through both decoders
    res = json.load(open(os.path.join(ROOT, "experiments", "results.json")))
    for k, v in res.items():
        if isinstance(v, dict) and "exact_share" in v:
            e, h = round(v["exact_share"] * 1000), round(v["harmonic_share"] * 1000)
            zero = v["verdict"] == "consistent"
            # Bend decoder on the same per-mille shares (via a tiny program)
            prog = f"import Base\nimport ./Sheaf.bend as S\ndef main() -> String:\n  S.Verdict.show(S.decode({'True{}' if zero else 'False{}'}, {e}n, {h}n))\n"
            path = os.path.join(ROOT, "bend", "_decode_tmp.bend"); open(path, "w").write(prog)
            p = subprocess.run([BEND, path], capture_output=True, text=True, timeout=300); os.remove(path)
            checks[f"verdict:{k}"] = (p.stdout.strip().strip('"'), v["verdict"])
    ok = True
    for k, (a, pyv) in checks.items():
        same = a == pyv; ok &= same
        print(f"{'OK ' if same else 'MISMATCH'} {k:40s} bend={a!r} python={pyv!r}")
    print("ALL AGREE" if ok else "DIFFERENTIAL FAILED"); sys.exit(0 if ok else 1)
