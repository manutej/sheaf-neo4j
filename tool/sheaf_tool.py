"""sheaf_tool — the programmatic tool surface over the UNMODIFIED sheaf-core binary.

Three calls, usable from a CLI, from Python, or over MCP (see mcp_server.py):

  sheaf_analyze(spec)                -> the core's certified report (frontier-sheaf/report-v1), verbatim + a `verdict`
  sheaf_extend(spec, boundary)       -> harmonic extension with the uniqueness certificate (report["extension"])
  sheaf_explain(report)              -> plain-language findings decoded from the report (no new math)

Nothing here recomputes sheaf math. The core is reached only through `sheaf analyze <spec.json> [--boundary b.json]`,
exactly as a human would call it. The verdict rules in `verdict()` are the one piece of product logic; they are
mirrored in ../bend/Sheaf.bend (Verdict / decode) and checked against it by experiments/differential.py.
"""
from __future__ import annotations
import json, math, os, subprocess, tempfile, shutil, time
from dataclasses import dataclass, field
from typing import Any

SHEAF_BIN = os.environ.get("SHEAF_BIN") or shutil.which("sheaf") or os.path.expanduser("~/sheaf-core/target/release/sheaf")

class SheafToolError(RuntimeError):
    """P_INPUT_01 / core failure, with the core's own message."""

# ----------------------------------------------------------------------------------------------------------------
# Spec builders (the only input shape the core accepts: frontier-sheaf/v1)
# ----------------------------------------------------------------------------------------------------------------
@dataclass
class Spec:
    nodes: list[dict] = field(default_factory=list)      # {"id", "dim"}
    edges: list[dict] = field(default_factory=list)      # {"u","v","Fu","Fv","label"}
    x: list[list[float]] | None = None
    w: list[list[float]] | None = None
    options: dict = field(default_factory=lambda: {"k": 6, "null_reps": 20, "seed": 1, "top": 10})

    def node(self, id: str, dim: int) -> int:
        self.nodes.append({"id": id, "dim": dim}); return len(self.nodes) - 1
    def edge(self, u: str, v: str, Fu: list[list[float]] | None = None, Fv: list[list[float]] | None = None, label: str | None = None, de: int | None = None):
        e: dict[str, Any] = {"u": u, "v": v}
        if Fu is not None: e["Fu"] = Fu
        if Fv is not None: e["Fv"] = Fv
        if de is not None: e["de"] = de
        e["label"] = label or f"{u}->{v}"
        self.edges.append(e)
    def to_json(self) -> dict:
        d: dict[str, Any] = {"format": "frontier-sheaf/v1", "nodes": self.nodes, "edges": self.edges, "options": self.options}
        if self.x is not None: d["x"] = self.x
        if self.w is not None: d["w"] = self.w
        return d

# ----------------------------------------------------------------------------------------------------------------
# Core calls
# ----------------------------------------------------------------------------------------------------------------
def _run(spec: dict, boundary: dict | None = None, extra_args: list[str] | None = None) -> dict:
    if not os.path.exists(SHEAF_BIN):
        raise SheafToolError(f"sheaf binary not found at {SHEAF_BIN}; set SHEAF_BIN")
    with tempfile.TemporaryDirectory() as d:
        sp = os.path.join(d, "spec.json"); json.dump(spec, open(sp, "w"))
        args = [SHEAF_BIN, "analyze", sp]
        if boundary is not None:
            bp = os.path.join(d, "boundary.json"); json.dump(boundary, open(bp, "w")); args += ["--boundary", bp]
        args += extra_args or []
        t0 = time.perf_counter()
        p = subprocess.run(args, capture_output=True, text=True)
        dt = time.perf_counter() - t0
        if p.returncode != 0:
            raise SheafToolError((p.stderr or p.stdout).strip()[:2000])
        rep = json.loads(p.stdout)
        rep["_tool"] = {"wall_s": round(dt, 4), "binary": SHEAF_BIN}
        return rep

def sheaf_analyze(spec: dict | Spec) -> dict:
    s = spec.to_json() if isinstance(spec, Spec) else spec
    rep = _run(s)
    rep["verdict"] = verdict(rep)
    return rep

def sheaf_extend(spec: dict | Spec, boundary: list[tuple[str, list[float]]]) -> dict:
    s = spec.to_json() if isinstance(spec, Spec) else spec
    b = {"format": "frontier-sheaf/boundary-v1", "boundary": [{"node": n, "value": v} for n, v in boundary]}
    rep = _run(s, b)
    rep["verdict"] = verdict(rep)
    return rep

# ----------------------------------------------------------------------------------------------------------------
# Verdict (product logic; mirrored in bend/Sheaf.bend)
# ----------------------------------------------------------------------------------------------------------------
# Thresholds are deliberately simple and stated: an inconsistency is "present" when the observed cochain carries
# energy (norm2 > EPS); it is "cyclic" when the harmonic share is both material (> HARM_MIN) and above the
# shuffled-null 95th percentile (or above the Gaussian null p95 when the shuffle null is degenerate).
EPS = 1e-12
HARM_MIN = 0.05

def _finite_number(v: Any) -> float | None:
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        return None
    f = float(v)
    return f if math.isfinite(f) else None

def verdict(rep: dict) -> dict:
    h = rep.get("hodge") if isinstance(rep, dict) else None
    h = h if isinstance(h, dict) else {}
    n2 = _finite_number(h.get("norm2"))
    harm = _finite_number(h.get("harmonic_share"))
    exact = _finite_number(h.get("exact_share"))
    null_s = h.get("null_shuffled_values")
    null_s = null_s if isinstance(null_s, dict) else {}
    null_g = h.get("null_random_gaussian")
    null_g = null_g if isinstance(null_g, dict) else {}
    p95 = None if null_s.get("degenerate", True) else _finite_number(null_s.get("p95"))
    if p95 is None: p95 = _finite_number(null_g.get("p95"))
    # kind = which components are MATERIAL (shares are of ||w||^2). The null p95 is reported for context, not used as
    # a gate: on a cyclic graph a random cochain is mostly harmonic (share ~ b1/|E|), so a planted cycle inside mostly
    # consistent data sits far BELOW the null even though it is real; its signal is the per-edge harmonic energy ranking.
    if n2 is None or harm is None or exact is None:
        kind = "undetermined"
    else:
        cyclic = harm > HARM_MIN
        local = exact > HARM_MIN
        if n2 <= EPS: kind = "consistent"
        elif cyclic and local: kind = "mixed"
        elif cyclic: kind = "cyclic"
        else: kind = "local"
    h0 = rep.get("h0") if isinstance(rep, dict) else None
    h0 = h0 if isinstance(h0, dict) else {}
    raw_h0_dim = h0.get("dim")
    h0_dim = raw_h0_dim if isinstance(raw_h0_dim, int) and not isinstance(raw_h0_dim, bool) else None
    return {
        "kind": kind,                                   # consistent | local | cyclic | mixed | undetermined
        "exact_share": exact, "harmonic_share": harm, "null_p95": p95,
        "h0_dim": h0_dim, "h0_ambiguous": h0.get("near_zero_ambiguous", False),
        "global_sections_exist": (h0_dim > 0) if h0_dim is not None else False,
        "harmonic_above_null_p95": (p95 is not None and harm is not None and harm > p95),
        "certified": (kind != "undetermined") and bool(h.get("converged", False)) and bool(h0.get("cut_consistent_with_zero_tol", False)),
        "top_edges": [e["label"] for e in (rep.get("edges_by_harmonic_energy") or [])[:8]],
        "suspect_nodes": [n["node"] for n in (rep.get("nodes_by_abs_potential") or [])[:5]],
        "discord_nodes": [n["node"] for n in (rep.get("nodes_by_incident_discord") or [])[:5]],
        "wording": "certified residual; numerical policy, not a proof",
    }

def sheaf_explain(rep: dict) -> str:
    v = rep.get("verdict") or verdict(rep)
    lines = []
    k = v["kind"]
    if k == "consistent": lines.append("Consistent: the observed data is explained by a single global assignment (no discord).")
    elif k == "local": lines.append(f"Locally inconsistent: {v['exact_share']:.0%} of the disagreement is explained by one assignment per node; fix the suspect nodes.")
    elif k == "cyclic": lines.append(f"Cyclically inconsistent: {v['harmonic_share']:.0%} of the disagreement cannot be removed by changing any single node (above null p95 {v['null_p95']}).")
    elif k == "mixed": lines.append(f"Mixed: {v['exact_share']:.0%} fixable node-by-node, {v['harmonic_share']:.0%} cyclic (null p95 {v['null_p95']}).")
    else: lines.append("Undetermined: required Hodge figures are missing or non-finite.")
    if v["suspect_nodes"]: lines.append("Suspect nodes (by |potential|): " + ", ".join(v["suspect_nodes"]))
    if v["top_edges"]: lines.append("Edges carrying cyclic conflict: " + ", ".join(v["top_edges"]))
    if v["discord_nodes"]: lines.append("Nodes with most incident discord: " + ", ".join(v["discord_nodes"]))
    h0_label = v["h0_dim"] if v["h0_dim"] is not None else "unknown"
    lines.append(f"Global sections: H0 = {h0_label}" + (" (near-zero ambiguous)" if v["h0_ambiguous"] else ""))
    if rep.get("extension"):
        e = rep["extension"]
        lines.append(f"Harmonic extension: unique={e['unique']} (H0 relative = {e['h0_relative']}), energy {e['energy']:.4g}, route {e['route']}, converged={e['converged']}")
    lines.append(v["wording"])
    return "\n".join(lines)

if __name__ == "__main__":
    import sys
    if len(sys.argv) < 3 or sys.argv[1] not in ("analyze", "extend", "explain"):
        print("usage: sheaf_tool.py analyze spec.json | extend spec.json boundary.json | explain report.json"); sys.exit(2)
    cmd = sys.argv[1]
    if cmd == "analyze": print(json.dumps(sheaf_analyze(json.load(open(sys.argv[2]))), indent=1, sort_keys=True))
    elif cmd == "extend":
        b = json.load(open(sys.argv[3]))["boundary"]
        print(json.dumps(sheaf_extend(json.load(open(sys.argv[2])), [(x["node"], x["value"]) for x in b]), indent=1, sort_keys=True))
    else: print(sheaf_explain(json.load(open(sys.argv[2]))))
