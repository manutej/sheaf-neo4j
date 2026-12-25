"""Minimal MCP (stdio, JSON-RPC 2.0) server exposing sheaf_analyze / sheaf_extend / sheaf_explain + the adapters.
No dependencies beyond the standard library. Run:  python -m tool.mcp_server   (from the repo root)
Register in Claude Code: claude mcp add sheaf -- python /path/to/sheaf-products/tool/mcp_server.py
"""
from __future__ import annotations
import json, sys, traceback
from . import sheaf_tool as st
from . import adapters as ad
from . import memory_audit as ma

TOOLS = [
    {"name": "sheaf_analyze", "description": "Certified sheaf consistency report for a frontier-sheaf/v1 spec: H0, Hodge split (exact vs harmonic), per-edge discord, suspect nodes, nulls, verdict.",
     "inputSchema": {"type": "object", "properties": {"spec": {"type": "object"}}, "required": ["spec"]}},
    {"name": "sheaf_extend", "description": "Harmonic extension: fill unpinned node values consistently given boundary values; returns uniqueness certificate (H0 relative).",
     "inputSchema": {"type": "object", "properties": {"spec": {"type": "object"}, "boundary": {"type": "array", "items": {"type": "object", "properties": {"node": {"type": "string"}, "value": {"type": "array", "items": {"type": "number"}}}}}}, "required": ["spec", "boundary"]}},
    {"name": "sheaf_explain", "description": "Plain-language findings for a report produced by sheaf_analyze / sheaf_extend.",
     "inputSchema": {"type": "object", "properties": {"report": {"type": "object"}}, "required": ["report"]}},
    {"name": "sheaf_memory_audit", "description": "Memory/knowledge-base integrity audit: nodes {id,kind,status,assertive}, edges {u,v,type in related|same_slug|about|logged|claim_of}. Returns every flagged edge + verdict.",
     "inputSchema": {"type": "object", "properties": {"nodes": {"type": "array"}, "edges": {"type": "array"}}, "required": ["nodes", "edges"]}},
    {"name": "sheaf_reconcile", "description": "Multi-system reconciliation: records {id: {field: value}}, links {u,v,fields,scale_u,scale_v}. Returns which records/links disagree and whether disagreement is local or cyclic.",
     "inputSchema": {"type": "object", "properties": {"records": {"type": "object"}, "links": {"type": "array"}}, "required": ["records", "links"]}},
    {"name": "sheaf_agents_consensus", "description": "Multi-agent consensus: agents, dim, pairwise claims {u,v,delta}. Returns whether claims admit one global score and which claims are circular.",
     "inputSchema": {"type": "object", "properties": {"agents": {"type": "array"}, "dim": {"type": "integer"}, "claims": {"type": "array"}}, "required": ["agents", "dim", "claims"]}},
]

def call(name: str, a: dict):
    if name == "sheaf_analyze": return st.sheaf_analyze(a["spec"])
    if name == "sheaf_extend": return st.sheaf_extend(a["spec"], [(b["node"], b["value"]) for b in a["boundary"]])
    if name == "sheaf_explain": return {"text": st.sheaf_explain(a["report"])}
    if name == "sheaf_memory_audit":
        c = {"nodes": a.get("nodes"), "edges": a.get("edges")}
        if "ingest_errors" in a: c["ingest_errors"] = a["ingest_errors"]
        errs = ma.validate_corpus(c)
        if errs: raise ValueError("corpus invalid: " + "; ".join(errs[:20]))
        r = ma.run(c); return {"verdict": r["report"]["verdict"], "flags": r["flags"], "explain": st.sheaf_explain(r["report"])}
    if name == "sheaf_reconcile":
        r = st.sheaf_analyze(ad.reconciliation_spec(a["records"], a["links"])); return {"verdict": r["verdict"], "edges_by_discord": r["edges_by_discord"], "explain": st.sheaf_explain(r)}
    if name == "sheaf_agents_consensus":
        r = st.sheaf_analyze(ad.agents_spec(a["agents"], a["dim"], a["claims"])); return {"verdict": r["verdict"], "edges_by_harmonic_energy": r["edges_by_harmonic_energy"], "explain": st.sheaf_explain(r)}
    raise KeyError(name)

def main():
    for line in sys.stdin:
        line = line.strip()
        if not line: continue
        req = json.loads(line); rid = req.get("id"); m = req.get("method")
        def reply(result=None, error=None):
            if rid is None: return
            msg = {"jsonrpc": "2.0", "id": rid}
            if error: msg["error"] = error
            else: msg["result"] = result
            sys.stdout.write(json.dumps(msg) + "\n"); sys.stdout.flush()
        try:
            if m == "initialize":
                reply({"protocolVersion": "2024-11-05", "capabilities": {"tools": {}}, "serverInfo": {"name": "sheaf", "version": "0.1.0"}})
            elif m == "tools/list": reply({"tools": TOOLS})
            elif m == "tools/call":
                out = call(req["params"]["name"], req["params"].get("arguments", {}))
                reply({"content": [{"type": "text", "text": json.dumps(out, sort_keys=True)}]})
            elif m == "ping": reply({})
            elif rid is not None: reply(error={"code": -32601, "message": f"unknown method {m}"})
        except Exception as e:
            reply(error={"code": -32000, "message": f"{type(e).__name__}: {e}", "data": traceback.format_exc()[-800:]})

if __name__ == "__main__":
    main()
