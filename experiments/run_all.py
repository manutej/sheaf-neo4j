"""Use-case experiments against the unmodified core through the tool layer. Synthetic data with PLANTED faults; each
experiment records the verdict, whether the planted fault was attributed (hit), and wall time. Output: results.json.
Run from the repo root:  python -m experiments.run_all
"""
from __future__ import annotations
import contextlib, io, json, random, sys, os, time
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from tool import sheaf_tool as st, adapters as ad

# Explicit expected verdicts (and planted-fault hits). The gate compares the run against this table and exits 1
# on any mismatch: a hit flag alone is not enough, because attribution can stay true after the verdict is forced.
EXPECTED: dict = {
    "uc1a_memory_status_audit": {"verdict": "local", "hit": True},
    "uc1b_memory_pairwise_cycle": {"verdict": "mixed", "hit": True},
    "uc2a_reconcile_node_data": {"verdict": "local", "hit": True},
    "uc2b_reconcile_delta_cochain": {"verdict": "mixed", "hit": True},
    "uc3_agents_circular_claims": {"verdict": "mixed", "hit": True},
    "uc3_agents_control_consistent": {"verdict": "local", "hit": True},
    "uc5_schema_mapping": {"broken_verdict": "local", "hit": True},
    "uc6_translation_loop": {"verdict": "mixed", "hit": True},
}

R: dict = {}
RAW_REPORTS: dict[str, dict] = {}
def rec(name, rep, planted: list[str], hit_from: str, extra=None):
    RAW_REPORTS[name] = rep
    v = rep["verdict"]
    got = v[hit_from]
    hits = [p for p in planted if any(p in g for g in got)]
    recall = (len(hits) / len(planted)) if planted else 1.0
    R[name] = {"recall": recall,"verdict": v["kind"], "exact_share": v["exact_share"], "harmonic_share": v["harmonic_share"], "null_p95": v["null_p95"],
               "h0": v["h0_dim"], "certified": v["certified"], "planted": planted, "attributed": got, "hit": recall >= 0.75,
               "wall_s": rep["_tool"]["wall_s"], **(extra or {})}
    print(f"{name:34s} {v['kind']:10s} exact={v['exact_share']:.3f} harm={v['harmonic_share']:.3f} h0={v['h0_dim']} hit={R[name]['hit']} {rep['_tool']['wall_s']}s")

rng = random.Random(7)

# ---- UC1a memory audit: node data (statuses), planted claim-vs-source and same_slug conflicts ----------------------
def uc1():
    nodes, edges = [], []
    for i in range(30): nodes.append({"id": f"src{i}", "kind": "source", "status": rng.choice(["verified", "partly verified", "search-verified"])})
    for t in range(8): nodes.append({"id": f"topic{t}", "kind": "topic", "status": "verified"})
    for j in range(60):
        s = rng.randrange(30); src = nodes[s]
        nodes.append({"id": f"claim{j}", "kind": "claim", "status": src["status"], "assertive": 1 if src["status"] == "verified" else 0})
        edges.append({"u": f"src{s}", "v": f"claim{j}", "type": "claim_of"})
        edges.append({"u": f"claim{j}", "v": f"topic{rng.randrange(8)}", "type": "about"})
    # make 'about' consistent: topics inherit claim status -> set topic status = status of first claim about it (then conflicts are real)
    # planted fault A: an ASSERTIVE claim hung on a REFUTED source
    nodes[0]["status"] = "refuted"; nodes[30 + 8 + 0]["status"] = "refuted"
    edges.append({"u": "src0", "v": "claimX", "type": "claim_of"}); nodes.append({"id": "claimX", "kind": "claim", "status": "refuted", "assertive": 1})
    # planted fault B: same_slug pair with disagreeing statuses
    nodes[1]["status"] = "verified"; nodes[2]["status"] = "unverified"
    edges.append({"u": "src1", "v": "src2", "type": "same_slug"})
    spec = ad.memory_spec(nodes, edges)
    rep = st.sheaf_analyze(spec)
    RAW_REPORTS["uc1a_memory_status_audit"] = rep
    flags = [f for f in ad.memory_findings(rep) if f["flag"]]
    top = [f["edge"] for f in flags[:5]]
    R["uc1a_memory_status_audit"] = {"verdict": rep["verdict"]["kind"], "flagged_edges": len(flags), "top_flags": top,
        "hit": any("claim_of:src0->claimX" in f for f in top) and any("same_slug:src1->src2" in f for f in top),
        "discord_nodes": rep["verdict"]["discord_nodes"], "wall_s": rep["_tool"]["wall_s"], "nodes": len(nodes), "edges": len(edges)}
    print("uc1a_memory_status_audit", R["uc1a_memory_status_audit"]["verdict"], "flags", len(flags), "hit", R["uc1a_memory_status_audit"]["hit"], rep["_tool"]["wall_s"], "s")
    # UC1c: harmonic extension = fill UNKNOWN statuses from pinned ones (claims pinned, topics free) with uniqueness cert
    pins = [(n["id"], [ad.STATUS[n["status"]], float(n.get("assertive", 0)) if n["kind"] == "claim" else 0.0]) for n in nodes if n["kind"] != "topic"]
    ext = st.sheaf_extend(spec, pins)
    e = ext["extension"]
    filled = {v["id"]: v["value"] for v in e["values"] if not v["boundary"]}
    R["uc1c_memory_status_fill"] = {"unique": e["unique"], "h0_relative": e["h0_relative"], "energy": e["energy"], "route": e["route"], "converged": e["converged"],
                                    "filled_topics": len(filled), "example": dict(list(filled.items())[:3]), "wall_s": ext["_tool"]["wall_s"]}
    print("uc1c_memory_status_fill unique", e["unique"], "energy", e["energy"], "route", e["route"])

# ---- UC1b memory audit with an EDGE cochain: pairwise agreement scores between claims (LLM-judged), planted cycle ----
def uc1b():
    agents = [f"claim{i}" for i in range(12)]
    claims = []
    truth = {a: rng.uniform(-1, 1) for a in agents}
    for i in range(12):
        for j in range(i + 1, 12):
            if rng.random() < 0.5: claims.append({"u": agents[i], "v": agents[j], "delta": [truth[agents[j]] - truth[agents[i]] + rng.gauss(0, 0.02)]})
    # planted circular contradiction: claim0 agrees-more-than claim1 > claim2 > claim0 by +1 each
    for u, v in [("claim0", "claim1"), ("claim1", "claim2"), ("claim2", "claim0")]:
        claims = [c for c in claims if {c["u"], c["v"]} != {u, v}]
        claims.append({"u": u, "v": v, "delta": [1.0]})
    rep = st.sheaf_analyze(ad.agents_spec(agents, 1, claims))
    rec("uc1b_memory_pairwise_cycle", rep, ["claim0~claim1", "claim1~claim2", "claim2~claim0"], "top_edges")

# ---- UC2 reconciliation --------------------------------------------------------------------------------------------
def uc2():
    systems = ["crm", "erp", "sheet"]; ents = [f"acct{i}" for i in range(20)]
    base = {e: {"amount": rng.uniform(100, 10000), "qty": rng.randrange(1, 50)} for e in ents}
    # crm in USD / units; erp in EUR (0.92 per USD) / units; sheet in USD / dozens
    recs = {}
    for e in ents:
        recs[f"crm:{e}"] = {"amount": base[e]["amount"], "qty": base[e]["qty"]}
        recs[f"erp:{e}"] = {"amount": base[e]["amount"] * 0.92, "qty": base[e]["qty"]}
        recs[f"sheet:{e}"] = {"amount": base[e]["amount"], "qty": base[e]["qty"] / 12.0}
    # planted LOCAL fault: erp:acct7 amount wrong by 15%
    recs["erp:acct7"]["amount"] *= 1.15
    links = []
    for e in ents:
        links.append({"u": f"crm:{e}", "v": f"erp:{e}", "fields": ["amount", "qty"], "scale_u": [0.92, 1.0], "scale_v": [1.0, 1.0], "label": f"crm~erp:{e}"})
        links.append({"u": f"erp:{e}", "v": f"sheet:{e}", "fields": ["amount", "qty"], "scale_u": [1.0, 1.0], "scale_v": [0.92, 12.0], "label": f"erp~sheet:{e}"})
        # planted CYCLIC fault on acct3: the sheet->crm mapping uses a stale rate (the triangle of conversions does not close)
        rate = 1.0 if e != "acct3" else 1.06
        links.append({"u": f"sheet:{e}", "v": f"crm:{e}", "fields": ["amount", "qty"], "scale_u": [rate, 12.0], "scale_v": [1.0, 1.0], "label": f"sheet~crm:{e}"})
    rep = st.sheaf_analyze(ad.reconciliation_spec(recs, links))
    rec("uc2a_reconcile_node_data", rep, ["erp:acct7"], "suspect_nodes", {"h0_expected": "19 consistent triangles x 2 fields = 38 (acct3's triangle has holonomy)",
        "top_discord_edges": [e["label"] for e in rep["edges_by_discord"][:4]]})
    # UC2b: the observed object is the per-link reconciliation DELTA (what a finance team actually has): w, planted cyclic
    w_links = [l for l in links]; w = []
    for l in w_links:
        d = [0.0, 0.0]
        # acct5 (a triangle WITHOUT holonomy, so H1 = 1 per field): a circulation no single true value explains (left-null
        # vector of its delta is (1, 1, 0.92): 120 + 130 + 0.92*110 != 0 -> harmonic)
        if l["label"] == "crm~erp:acct5": d = [120.0, 0.0]
        if l["label"] == "erp~sheet:acct5": d = [130.0, 0.0]
        if l["label"] == "sheet~crm:acct5": d = [110.0, 0.0]
        # acct7: erp is +55 high -> delta pattern (+55, -55, 0) is EXACT; the potential must name erp:acct7
        if l["label"] == "crm~erp:acct7": d = [55.0, 0.0]
        if l["label"] == "erp~sheet:acct7": d = [-55.0, 0.0]
        w.append(d)
    spec = ad.reconciliation_spec(recs, w_links); spec.x = None; spec.w = w
    rep = st.sheaf_analyze(spec)
    rec("uc2b_reconcile_delta_cochain", rep, ["acct5"], "top_edges", {"suspect_nodes": rep["verdict"]["suspect_nodes"], "local_hit": "erp:acct7" in rep["verdict"]["suspect_nodes"][:1]})

# ---- UC3 multi-agent consensus --------------------------------------------------------------------------------------
def uc3():
    agents = [f"agent{i}" for i in range(8)]
    truth = {a: [rng.uniform(0, 10), rng.uniform(0, 10)] for a in agents}
    claims = []
    for i in range(8):
        for j in range(i + 1, 8):
            if rng.random() < 0.6:
                claims.append({"u": agents[i], "v": agents[j], "delta": [truth[agents[j]][k] - truth[agents[i]][k] + rng.gauss(0, 0.05) for k in range(2)]})
    # planted: a 4-cycle of circular preference on criterion 0: a0>a1>a2>a3>a0 by +3
    cyc = [("agent0", "agent1"), ("agent1", "agent2"), ("agent2", "agent3"), ("agent3", "agent0")]
    for u, v in cyc:
        claims = [c for c in claims if {c["u"], c["v"]} != {u, v}]
        claims.append({"u": u, "v": v, "delta": [3.0, truth[v][1] - truth[u][1]]})
    rep = st.sheaf_analyze(ad.agents_spec(agents, 2, claims))
    rec("uc3_agents_circular_claims", rep, [f"{u}~{v}" for u, v in cyc], "top_edges")
    # control: no planted cycle -> should be consistent/local with harmonic ~ noise
    claims2 = [{"u": agents[i], "v": agents[j], "delta": [truth[agents[j]][k] - truth[agents[i]][k] for k in range(2)]} for i in range(8) for j in range(i + 1, 8) if rng.random() < 0.6]
    rep2 = st.sheaf_analyze(ad.agents_spec(agents, 2, claims2))
    rec("uc3_agents_control_consistent", rep2, [], "top_edges")

# ---- UC5 schema mapping validator ----------------------------------------------------------------------------------
def uc5():
    schemas = {"crm": 3, "warehouse": 3, "analytics": 3}
    I3 = [[1,0,0],[0,1,0],[0,0,1]]; swap = [[0,1,0],[1,0,0],[0,0,1]]
    record = {"crm": [1.0, 2.0, 3.0], "warehouse": [1.0, 2.0, 3.0], "analytics": [2.0, 1.0, 3.0]}
    good = [{"u": "crm", "v": "warehouse", "M": I3}, {"u": "warehouse", "v": "analytics", "M": swap}, {"u": "analytics", "v": "crm", "M": swap}]
    bad = [{"u": "crm", "v": "warehouse", "M": I3}, {"u": "warehouse", "v": "analytics", "M": swap}, {"u": "analytics", "v": "crm", "M": I3, "label": "analytics=>crm (forgot swap)"}]
    rg = st.sheaf_analyze(ad.schema_spec(schemas, good, record)); rb = st.sheaf_analyze(ad.schema_spec(schemas, bad, record))
    RAW_REPORTS["uc5_schema_mapping_good"] = rg; RAW_REPORTS["uc5_schema_mapping_bad"] = rb
    R["uc5_schema_mapping"] = {"consistent_cycle_h0": rg["verdict"]["h0_dim"], "broken_cycle_h0": rb["verdict"]["h0_dim"], "broken_verdict": rb["verdict"]["kind"],
                               "broken_top_discord": [e["label"] for e in rb["edges_by_discord"][:2]], "hit": rb["verdict"]["h0_dim"] < rg["verdict"]["h0_dim"], "wall_s": rg["_tool"]["wall_s"] + rb["_tool"]["wall_s"]}
    print("uc5_schema_mapping h0 good", rg["verdict"]["h0_dim"], "bad", rb["verdict"]["h0_dim"], rb["verdict"]["kind"])

# ---- UC6 translation loop ---------------------------------------------------------------------------------------
def uc6():
    langs = ["en", "es", "fr", "de"]
    hops = [{"u": "en", "v": "es", "drift": [0.1, 0.0]}, {"u": "es", "v": "fr", "drift": [0.1, 0.0]}, {"u": "fr", "v": "en", "drift": [0.1, 0.0]},
            {"u": "en", "v": "de", "drift": [0.3, 0.0]}, {"u": "de", "v": "fr", "drift": [-0.3, 0.0]}]   # en-de-fr path explainable; en-es-fr loop circulates
    rep = st.sheaf_analyze(ad.translation_spec(langs, 2, hops))
    rec("uc6_translation_loop", rep, ["en->es", "es->fr", "fr->en"], "top_edges")

def collect_raw_reports() -> dict[str, dict]:
    """Run all use-case specs in memory and return raw core reports (including hodge.norm2) without writing results.json."""
    global rng
    rng = random.Random(7)
    R.clear(); RAW_REPORTS.clear()
    with contextlib.redirect_stdout(io.StringIO()):
        uc1(); uc1b(); uc2(); uc3(); uc5(); uc6()
    return dict(RAW_REPORTS)

def check_expected(results: dict) -> list[str]:
    mismatches: list[str] = []
    for name, exp in EXPECTED.items():
        got = results.get(name)
        if not isinstance(got, dict):
            mismatches.append(f"{name}: missing from results")
            continue
        for key, want in exp.items():
            have = got.get(key)
            if have != want:
                mismatches.append(f"{name}: {key} expected {want!r} got {have!r}")
    return mismatches

if __name__ == "__main__":
    t0 = time.time()
    uc1(); uc1b(); uc2(); uc3(); uc5(); uc6()
    R["_total_wall_s"] = round(time.time() - t0, 2)
    json.dump(R, open(os.path.join(os.path.dirname(__file__), "results.json"), "w"), indent=1, sort_keys=True)
    print("total", R["_total_wall_s"], "s ->", os.path.join(os.path.dirname(__file__), "results.json"))
    mismatches = check_expected(R)
    if mismatches:
        print("GATE FAIL: results do not match the expected-results table")
        for line in mismatches:
            print(" ", line)
        sys.exit(1)
    print("GATE OK: verdicts match expected-results table")
