"""Exhaustive cross-check of the Product 1 detection contract across all three layers.

Bend proves (LAWS L8–L10) that, on the abstract data, a related/same_slug/about/logged edge flags iff the statuses
differ and a claim_of edge flags iff level(source) != assert_level(claim), for EVERY status pair. This script runs the
same universe through the Python adapter and the Rust core — all 7x7 status pairs x 4 edge types + 7x2 claim cases —
and checks that the core's floating-point discord equals Bend's integer discord (level difference squared) to 1e-9
and that the flags agree. Run from the repo root: python -m experiments.contract_exhaustive
"""
from __future__ import annotations
import os, sys, itertools
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from tool import sheaf_tool as st, adapters as ad

LEVEL = {"verified": 6, "partly verified": 5, "search-verified": 4, "claimed": 3, "unverified": 2, "not found": 1, "refuted": 0}
ASSERT_LEVEL = {1: 6, 0: 2}

def bend_rule_related(a: str, b: str) -> tuple[int, bool]:
    d = (LEVEL[a] - LEVEL[b]) ** 2; return d, d > 0
def bend_rule_claim(src: str, assertive: int) -> tuple[int, bool]:
    d = (LEVEL[src] - ASSERT_LEVEL[assertive]) ** 2; return d, d > 0

if __name__ == "__main__":
    nodes, edges, expect = [], [], {}
    k = 0
    for t in ("related", "same_slug", "about", "logged"):
        for a, b in itertools.product(LEVEL, LEVEL):
            u, v = f"u{k}", f"v{k}"; k += 1
            nodes += [{"id": u, "kind": "source", "status": a}, {"id": v, "kind": "source", "status": b}]
            edges.append({"u": u, "v": v, "type": t}); expect[f"{t}:{u}->{v}"] = bend_rule_related(a, b)
    for src, asrt in itertools.product(LEVEL, (0, 1)):
        u, v = f"s{k}", f"c{k}"; k += 1
        nodes += [{"id": u, "kind": "source", "status": src}, {"id": v, "kind": "claim", "status": src, "assertive": asrt}]
        edges.append({"u": u, "v": v, "type": "claim_of"}); expect[f"claim_of:{u}->{v}"] = bend_rule_claim(src, asrt)
    spec = ad.memory_spec(nodes, edges); spec.options["top"] = len(edges)
    rep = st.sheaf_analyze(spec)
    got = {e["label"]: e["discord"] for e in rep["edges_by_discord"]}
    # the report lists only discord > 0; absent means 0
    worst = 0.0; mism = []
    for lab, (d_bend, f_bend) in expect.items():
        d_core = got.get(lab, 0.0); worst = max(worst, abs(d_core - d_bend))
        if abs(d_core - d_bend) > 1e-9 or (d_core > 0.5) != f_bend: mism.append((lab, d_core, d_bend, f_bend))
    print(f"cases: {len(expect)} (4 edge types x 49 status pairs + 14 claim_of) | worst |discord_core - discord_bend| = {worst:.2e} | mismatches = {len(mism)} | wall {rep['_tool']['wall_s']} s")
    for m in mism[:10]: print("MISMATCH", m)
    print("CONTRACT HOLDS ACROSS BEND / PYTHON / RUST" if not mism else "CONTRACT BROKEN"); sys.exit(1 if mism else 0)
