"""Product 1 — Memory Integrity Auditor as a repeatable baseline.

    python -m tool.memory_audit run <corpus> --out <dir> [--baseline <dir>/audit.json] [--selftest]

<corpus> is either a JSON file {"nodes": [...], "edges": [...]} (nodes: id, kind source|claim|topic, status, assertive;
edges: u, v, type related|same_slug|about|logged|claim_of) or a folder of Markdown notes with front matter:

    ---
    id: note-id            kind: source | claim | topic       status: verified | partly verified | ...
    parent: source-id      assertive: 1 (or true)             about: [topic-a, topic-b]
    ---
    body with [[wikilinks]]  -> related edges

A claim whose parent is not a note is refused (exit 3). Any other link to a note that does not exist is named in summary.md.

Every run writes, deterministically, into --out: report.json (the core's certified report), audit.json (the baseline
record), flags.csv, summary.md and studio.html. With --baseline, the run is diffed against a previous audit.json and
exits 2 when NEW flags appeared (a CI gate). The detection rule is the one proven in bend/LAWS.bend (L8–L10) and
cross-checked exhaustively against the core by experiments/contract_exhaustive.py.
"""
from __future__ import annotations
import argparse, csv, hashlib, json, os, re, sys
from .sheaf_tool import sheaf_analyze, sheaf_extend, sheaf_explain
from .adapters import memory_spec, memory_fill_spec, memory_findings, STATUS

FLAG_THRESHOLD = 0.5
VALID_TYPES = {"related", "same_slug", "about", "logged", "claim_of"}

# ---------------------------------------------------------------------------------------------------- ingest
def _no_duplicate_keys(pairs: list[tuple[str, object]]) -> dict:
    d = {}
    for k, v in pairs:
        if k in d: raise ValueError(f"duplicate key {k!r}")
        d[k] = v
    return d

def load_corpus(path: str) -> dict:
    if os.path.isdir(path): return load_markdown_folder(path)
    with open(path, encoding="utf-8") as fh: return json.load(fh, object_pairs_hook=_no_duplicate_keys)

_FM = re.compile(r"^---\s*\n(.*?)\n---\s*\n?(.*)$", re.S)
def _front_matter(text: str) -> tuple[dict, str]:
    t = text[1:] if text.startswith("\ufeff") else text
    m = _FM.match(t)
    if not m: return {}, t
    fm = {}
    for line in m.group(1).splitlines():
        if ":" not in line: continue
        k, v = line.split(":", 1); v = v.strip()
        if v.startswith("[") and v.endswith("]"): fm[k.strip()] = [s for x in v[1:-1].split(",") if (s := x.strip().strip("'\"").strip())]
        else: fm[k.strip()] = v.strip("'\"")
    return fm, m.group(2)

def _list(v) -> list[str]:
    if isinstance(v, list): return v
    if isinstance(v, str):
        s = v.strip()
        return [s] if s else []
    return []

def _scalar(ctx: str, field: str, v, default: str) -> str:
    if v is None: return default
    if not isinstance(v, str): raise ValueError(f"{ctx}: {field} must be a string, got {v!r}")
    return v

def _assertive(nid: str, v) -> int:
    if not isinstance(v, str):
        raise ValueError(f"{nid}: assertive must be 1, 0, true or false, got {v!r}")
    if v.lower() in ("1", "true"): return 1
    if v.lower() in ("0", "false"): return 0
    raise ValueError(f"{nid}: assertive must be 1, 0, true or false, got {v!r}")

def _wikilinks(nid: str, body: str) -> tuple[list[str], list[str]]:
    links, errs = [], []
    i, n = 0, len(body)
    while i < n:
        start = body.find("[[", i)
        if start == -1: break
        after = start + 2
        close = body.find("]]", after)
        nl = body.find("\n", after)
        next_open = body.find("[[", after)
        end_limit = min([x for x in (nl, next_open, n) if x != -1])
        if close != -1 and close < end_limit:
            inner = body[after:close]
            target = inner.split("|", 1)[0].split("#", 1)[0].strip()
            if target: links.append(target)
            else: errs.append(f"blank wikilink in {nid}")
            i = close + 2
        else:
            snippet = body[after:end_limit].strip()
            errs.append(f"unclosed wikilink in {nid}: [[{snippet}")
            i = end_limit
    return links, errs

def load_markdown_folder(folder: str) -> dict:
    nodes, edges, errs = [], [], set()
    files = sorted(f for f in os.listdir(folder) if f.endswith(".md"))
    for f in files:
        with open(os.path.join(folder, f), encoding="utf-8") as fh:
            fm, body = _front_matter(fh.read())
        stem = f[:-3]
        nid = _scalar(stem, "id", fm.get("id"), stem)
        kind = _scalar(nid, "kind", fm.get("kind"), "source")
        status = _scalar(nid, "status", fm.get("status"), "unverified")
        node = {"id": nid, "kind": kind, "status": status}
        if kind == "claim": node["assertive"] = _assertive(nid, fm.get("assertive", "0"))
        nodes.append(node)
        parents = _list(fm.get("parent"))
        if kind == "claim":
            if not parents: errs.add(f"claim without parent: {nid}")
            for p in parents: edges.append({"u": p, "v": nid, "type": "claim_of"})
        else:
            for p in parents: errs.add(f"parent on non-claim {kind}:{nid}->{p}")
        for t in _list(fm.get("about")): edges.append({"u": nid, "v": t, "type": "about"})
        links, wl_errs = _wikilinks(nid, body)
        errs.update(wl_errs)
        for link in links: edges.append({"u": nid, "v": link, "type": "related"})
        for s in _list(fm.get("same_slug")): edges.append({"u": nid, "v": s, "type": "same_slug"})
    # dedupe, canonical order (deterministic). A link to a note that does not exist is named, never dropped in silence.
    # A claim's parent is what the claim is checked against, so that edge stays and validate_corpus refuses it.
    ids = {n["id"] for n in nodes}
    uniq = {}
    for e in edges:
        if e["type"] != "claim_of" and not (e["u"] in ids and e["v"] in ids): errs.add(f"dangling link {e['type']}:{e['u']}->{e['v']}")
        elif e["type"] != "claim_of" and e["u"] == e["v"]: errs.add(f"self-link {e['type']}:{e['u']}")
        else: uniq[(e["type"], e["u"], e["v"])] = e
    edges = [uniq[k] for k in sorted(uniq)]
    return {"nodes": sorted(nodes, key=lambda n: n["id"]), "edges": edges, "ingest_errors": sorted(errs)}

def _valid_json_assertive(v) -> bool:
    return isinstance(v, bool) or (type(v) is int and v in (0, 1))

def validate_corpus(c: dict) -> list[str]:
    if not isinstance(c, dict) or not isinstance(c.get("nodes"), list) or not isinstance(c.get("edges"), list):
        return ["corpus must be a JSON object with 'nodes' and 'edges' lists"]
    errs = []; by_id = {}
    if "ingest_errors" in c:
        ie = c["ingest_errors"]
        if not isinstance(ie, list) or not all(isinstance(x, str) for x in ie):
            errs.append(f"ingest_errors must be a list of strings, got {ie!r}")
    for n in c["nodes"]:
        if not isinstance(n, dict) or not isinstance(n.get("id"), str):
            errs.append(f"node {n!r}: missing string id"); continue
        nid = n["id"]
        if nid in by_id: errs.append(f"duplicate node id {nid}")
        else: by_id[nid] = n
        kind = n.get("kind")
        if not isinstance(kind, str) or kind not in ("source", "claim", "topic"):
            errs.append(f"{nid}: unknown kind {kind!r}")
        status = n.get("status")
        if not isinstance(status, str) or status not in STATUS:
            errs.append(f"{nid}: unknown status {status!r}")
        if "assertive" in n and not _valid_json_assertive(n["assertive"]):
            errs.append(f"{nid}: assertive must be 0, 1, true or false, got {n['assertive']!r}")
    seen_edges = set()
    for e in c["edges"]:
        if not isinstance(e, dict) or not all(isinstance(e.get(k), str) for k in ("type", "u", "v")):
            errs.append(f"edge {e!r}: missing string type/u/v"); continue
        ty, u, v = e["type"], e["u"], e["v"]
        if ty not in VALID_TYPES:
            errs.append(f"edge {ty}:{u}->{v}: unknown type"); continue
        if u not in by_id or v not in by_id:
            errs.append(f"edge {ty}:{u}->{v}: unknown endpoint"); continue
        if u == v:
            errs.append(f"edge {ty}:{u}->{v}: self-loop"); continue
        if (ty, u, v) in seen_edges:
            errs.append(f"edge {ty}:{u}->{v}: duplicate"); continue
        seen_edges.add((ty, u, v))
        if ty == "claim_of":
            vk = by_id[v].get("kind")
            if vk in ("source", "topic"):
                errs.append(f"edge claim_of:{u}->{v}: target is a {vk}, not a claim"); continue
    return errs

# ------------------------------------------------------------------------------------------------------ run
def corpus_hash(c: dict) -> str:
    return hashlib.sha256(json.dumps({"nodes": c["nodes"], "edges": c["edges"]}, sort_keys=True, separators=(",", ":")).encode()).hexdigest()

def run(corpus: dict, seed: int = 1) -> dict:
    spec = memory_spec(corpus["nodes"], corpus["edges"], seed=seed); spec.options["top"] = max(10, len(corpus["edges"]))
    # 1. topics carry no status of their own: pin every source/claim and FILL the topics by harmonic extension
    known = [n for n in corpus["nodes"] if n["kind"] != "topic"]
    pins = [(n["id"], [STATUS[n.get("status", "unverified")], float(n.get("assertive", 0)) if n["kind"] == "claim" else 0.0]) for n in known]
    fill_spec = memory_fill_spec(corpus["nodes"], corpus["edges"], seed=seed)
    ext = sheaf_extend(fill_spec, pins)["extension"] if pins and len(pins) < len(corpus["nodes"]) else None
    filled = {}
    if ext:
        for v in ext["values"]:
            if not v["boundary"]:
                s = v["value"][0]; nearest = min(STATUS, key=lambda k: abs(STATUS[k] - s))
                filled[v["id"]] = {"s": round(s, 6), "nearest_status": nearest}
    # 2. analyze with the filled topic values in place (unfilled topics carry s = 0, matching Rust encode::node_x)
    node_by_id = {n["id"]: n for n in corpus["nodes"]}
    ids = [n["id"] for n in spec.nodes]
    spec.x = [[filled[i]["s"], 0.0] if i in filled else ([0.0, 0.0] if node_by_id[i]["kind"] == "topic" else spec.x[k]) for k, i in enumerate(ids)]
    rep = sheaf_analyze(spec)
    flags = [f for f in memory_findings(rep, FLAG_THRESHOLD) if f["flag"]]
    audit = {
        "format": "sheaf-memory-audit/v1", "corpus_sha256": corpus_hash(corpus), "nodes": len(corpus["nodes"]), "edges": len(corpus["edges"]),
        "h0": rep["h0"]["dim"], "h0_ambiguous": rep["h0"]["near_zero_ambiguous"], "verdict": rep["verdict"]["kind"],
        "energy": rep.get("energy_xLx"), "flags": {f["edge"]: f["discord"] for f in flags},
        "discord_nodes": rep["verdict"]["discord_nodes"],
        "fill": {"unique": ext["unique"], "h0_relative": ext["h0_relative"], "energy": ext["energy"], "values": filled} if ext else None,
        "topics_filled_before_flagging": bool(ext), "rule": "flag iff discord > 0.5 (LAWS.bend L8–L10: iff statuses differ / iff level(source) != assert_level(claim))",
        "wording": rep["verdict"]["wording"], "ingest_errors": corpus.get("ingest_errors", []),
    }
    return {"report": rep, "spec": spec.to_json(), "audit": audit, "flags": flags}

def diff(prev: dict, cur: dict) -> dict:
    p, c = prev["flags"], cur["flags"]
    return {"new": sorted(set(c) - set(p)), "resolved": sorted(set(p) - set(c)),
            "changed": sorted(k for k in set(p) & set(c) if abs(p[k] - c[k]) > 1e-9),
            "h0_delta": cur["h0"] - prev["h0"], "corpus_changed": prev["corpus_sha256"] != cur["corpus_sha256"]}

# ---------------------------------------------------------------------------------------------------- write
def write_outputs(out: str, res: dict, d: dict | None):
    os.makedirs(out, exist_ok=True)
    json.dump(res["report"], open(os.path.join(out, "report.json"), "w"), indent=1, sort_keys=True)
    json.dump(res["audit"], open(os.path.join(out, "audit.json"), "w"), indent=1, sort_keys=True)
    with open(os.path.join(out, "flags.csv"), "w", newline="") as f:
        w = csv.writer(f); w.writerow(["edge", "discord", "flag"])
        for fl in res["flags"]: w.writerow([fl["edge"], f"{fl['discord']:.6g}", "FLAG"])
    a = res["audit"]
    lines = [f"# Memory integrity audit", "", f"- corpus sha256 `{a['corpus_sha256'][:12]}…` · {a['nodes']} nodes · {a['edges']} edges",
             f"- global sections H0 = {a['h0']}" + (" (near-zero ambiguous)" if a["h0_ambiguous"] else ""), f"- verdict: **{a['verdict']}** · flags: **{len(a['flags'])}**",
             f"- rule: {a['rule']}", f"- {a['wording']}", ""]
    if a["flags"]:
        lines += ["| edge | discord |", "| --- | --- |"] + [f"| {k} | {v:.4g} |" for k, v in sorted(a["flags"].items(), key=lambda kv: -kv[1])] + [""]
    if a["fill"]:
        lines += [f"## Status fill (harmonic extension) — unique: {a['fill']['unique']} (H0 relative {a['fill']['h0_relative']}), energy {a['fill']['energy']:.4g}", ""]
        lines += [f"- {k}: s = {v['s']} → nearest {v['nearest_status']}" for k, v in a["fill"]["values"].items()] + [""]
    if a["ingest_errors"]: lines += [f"## Ingest errors ({len(a['ingest_errors'])})", ""] + [f"- {x}" for x in a["ingest_errors"]] + [""]
    if d is not None:
        lines += ["## Diff vs baseline", "", f"- new flags: {len(d['new'])} {d['new'][:10]}", f"- resolved: {len(d['resolved'])} {d['resolved'][:10]}", f"- changed: {len(d['changed'])}", f"- H0 delta: {d['h0_delta']:+d} · corpus changed: {d['corpus_changed']}", ""]
    lines += ["", sheaf_explain(res["report"])]
    open(os.path.join(out, "summary.md"), "w").write("\n".join(lines))
    tpl = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "studio", "index.html")
    if os.path.exists(tpl):
        h = open(tpl, encoding="utf-8").read()
        h = re.sub(r'(<script id="sample-report"[^>]*>)[\s\S]*?(</script>)', lambda m: m.group(1) + json.dumps(res["report"]) + m.group(2), h)
        h = re.sub(r'(<script id="sample-spec"[^>]*>)[\s\S]*?(</script>)', lambda m: m.group(1) + json.dumps(res["spec"]) + m.group(2), h)
        open(os.path.join(out, "studio.html"), "w", encoding="utf-8").write(h)

def main(argv=None):
    ap = argparse.ArgumentParser(prog="memory_audit"); sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run"); r.add_argument("corpus"); r.add_argument("--out", required=True); r.add_argument("--baseline"); r.add_argument("--selftest", action="store_true"); r.add_argument("--seed", type=int, default=1)
    a = ap.parse_args(argv)
    try: corpus = load_corpus(a.corpus)
    except ValueError as e: print(f"corpus invalid:\n  {e}"); return 3
    errs = validate_corpus(corpus)
    if errs: print("corpus invalid:\n  " + "\n  ".join(errs[:20])); return 3
    res = run(corpus, a.seed)
    if a.selftest:
        res2 = run(corpus, a.seed)
        strip = lambda r: json.dumps({k: v for k, v in r.items() if k != "_tool"}, sort_keys=True)   # _tool holds wall time
        same = strip(res["report"]) == strip(res2["report"])
        print("selftest: byte-identical rerun =", same)
        if not same: return 4
    d = diff(json.load(open(a.baseline)), res["audit"]) if a.baseline else None
    write_outputs(a.out, res, d)
    au = res["audit"]
    print(f"{au['nodes']} nodes, {au['edges']} edges | H0 = {au['h0']} | verdict {au['verdict']} | flags {len(au['flags'])} | fill unique = {au['fill']['unique'] if au['fill'] else 'n/a'} → {a.out}/")
    dangling = sum(1 for e in au["ingest_errors"] if e.startswith("dangling link "))
    other = len(au["ingest_errors"]) - dangling
    if dangling: print(f"{dangling} link(s) point nowhere and were not checked; summary.md names them")
    if other: print(f"{other} note/link issue(s) were not checked; summary.md names them")
    if d: print(f"diff vs baseline: new {len(d['new'])}, resolved {len(d['resolved'])}, changed {len(d['changed'])}, H0 {d['h0_delta']:+d}")
    return 2 if (d and d["new"]) else 0

if __name__ == "__main__":
    sys.exit(main())
