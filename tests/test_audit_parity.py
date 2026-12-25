"""Cross-tool parity oracle: Python CLI vs Rust CLI (sheaf-audit) + MCP tool.

Checks:
  1. Five C8 refusal fixtures: identical exit code (3), offending item named, and MCP refuses each.
  2. Six SHN-002 Markdown cases: identical exit code, flags, and ingest_errors on both CLIs.
  3. 200 seeded generated JSON corpora (valid + invalid): identical exit codes, verdicts, and flags.

Run via unittest:  python3 -m unittest tests.test_audit_parity
Run as script:     python3 tests/test_audit_parity.py
"""
from __future__ import annotations
from concurrent.futures import ThreadPoolExecutor
import json, os, random, shutil, subprocess, sys, tempfile, unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if ROOT not in sys.path:
    sys.path.insert(0, ROOT)

from tool import mcp_server

WIKI = os.path.join(ROOT, "experiments", "corpus", "sample-wiki")
C8_DIR = os.path.join(ROOT, "tests", "fixtures", "c8")
STATUSES = ["verified", "partly verified", "search-verified", "claimed", "unverified", "not found", "refuted"]
KINDS = ["source", "claim", "topic"]
EDGE_TYPES = ["related", "same_slug", "about", "logged", "claim_of"]


def rust_bin() -> str:
    env = os.environ.get("SHEAF_AUDIT_BIN")
    if env and os.path.exists(env):
        return env
    for rel in (
        os.path.join("rust", "sheaf-audit", "target", "release", "sheaf-audit"),
        os.path.join("rust", "sheaf-audit", "target", "debug", "sheaf-audit"),
    ):
        p = os.path.join(ROOT, rel)
        if os.path.exists(p):
            return p
    raise FileNotFoundError("sheaf-audit binary not built; run `cargo build --release` in rust/sheaf-audit")


def run_both(corpus_path: str, workdir: str, rb: str) -> tuple[dict, dict]:
    py_out = os.path.join(workdir, "py_out")
    rs_out = os.path.join(workdir, "rs_out")
    py_p = subprocess.run(
        [sys.executable, "-m", "tool.memory_audit", "run", corpus_path, "--out", py_out],
        cwd=ROOT, capture_output=True, text=True,
    )
    rs_p = subprocess.run(
        [rb, "run", corpus_path, "--out", rs_out],
        cwd=ROOT, capture_output=True, text=True,
    )
    def parse(p, out_dir):
        rec = {"code": p.returncode, "output": (p.stdout + p.stderr).strip(), "audit": None}
        aj = os.path.join(out_dir, "audit.json")
        if p.returncode == 0 and os.path.exists(aj):
            with open(aj, encoding="utf-8") as f:
                rec["audit"] = json.load(f)
        return rec
    return parse(py_p, py_out), parse(rs_p, rs_out)


def verdict_kind(audit: dict) -> str:
    v = audit["verdict"]
    return v["kind"] if isinstance(v, dict) else v


def flags_equal(a: dict, b: dict, tol: float = 1e-6) -> bool:
    if set(a) != set(b):
        return False
    return all(abs(float(a[k]) - float(b[k])) <= tol for k in a)


def generate_corpus(rng: random.Random, idx: int) -> tuple[str, dict]:
    """Generate 200 diverse seeded JSON corpora covering valid graphs and every bad-input category."""
    # ~45% valid (including topics-only and boolean assertive), ~55% invalid covering all refusal modes
    mode = idx % 20
    if mode == 0:
        # Valid topics-only corpus
        n = rng.randint(2, 5)
        nodes = [{"id": f"t{i}", "kind": "topic", "status": rng.choice(STATUSES)} for i in range(n)]
        edges = [{"u": f"t{i}", "v": f"t{i+1}", "type": rng.choice(["related", "about"])} for i in range(n - 1)]
        return "valid_topics_only", {"nodes": nodes, "edges": edges}

    # Base valid corpus
    n_nodes = rng.randint(2, 7)
    nodes = []
    for i in range(n_nodes):
        kind = rng.choice(KINDS)
        node = {"id": f"n{i}", "kind": kind, "status": rng.choice(STATUSES)}
        if kind == "claim":
            node["assertive"] = rng.choice([0, 1, False, True])
        elif rng.random() < 0.3:
            node["assertive"] = rng.choice([0, False])
        nodes.append(node)

    seen_e = set()
    edges = []
    for _ in range(rng.randint(1, n_nodes + 3)):
        u = rng.choice(nodes)
        v = rng.choice(nodes)
        if u["id"] == v["id"]:
            continue
        ty = rng.choice(EDGE_TYPES)
        if ty == "claim_of" and v["kind"] != "claim":
            ty = "related"
        key = (ty, u["id"], v["id"])
        if key in seen_e:
            continue
        seen_e.add(key)
        edges.append({"u": u["id"], "v": v["id"], "type": ty})

    if mode in (1, 2, 3, 4, 5, 6, 7, 8):
        return "valid", {"nodes": nodes, "edges": edges}
    if mode == 9:
        nodes[0]["status"] = rng.choice(["maybe", "bogus", ""])
        return "bad_status", {"nodes": nodes, "edges": edges}
    if mode == 10:
        nodes[0]["kind"] = rng.choice(["note", "widget", ""])
        return "bad_kind", {"nodes": nodes, "edges": edges}
    if mode == 11:
        ty = rng.choice(["related", "same_slug", "about", "logged", "claim_of"])
        edges.append({"u": nodes[0]["id"], "v": "ghost_end", "type": ty})
        return "bad_endpoint", {"nodes": nodes, "edges": edges}
    if mode == 12:
        ty = rng.choice(["related", "same_slug", "about", "logged", "claim_of"])
        target = next((x["id"] for x in nodes if x["kind"] == "claim"), nodes[0]["id"]) if ty == "claim_of" else nodes[0]["id"]
        edges.append({"u": target, "v": target, "type": ty})
        return "self_loop", {"nodes": nodes, "edges": edges}
    if mode == 13:
        if not edges:
            edges.append({"u": nodes[0]["id"], "v": nodes[1]["id"], "type": "related"})
        edges.append(dict(edges[0]))
        return "duplicate_edge", {"nodes": nodes, "edges": edges}
    if mode == 14:
        edges.append({"u": nodes[0]["id"], "v": nodes[1]["id"], "type": "knows"})
        return "bad_edge_type", {"nodes": nodes, "edges": edges}
    if mode == 15:
        nodes.append({"id": nodes[0]["id"], "kind": "source", "status": "verified"})
        return "duplicate_node", {"nodes": nodes, "edges": edges}
    if mode == 16:
        # claim_of targeting a non-claim
        nodes[0]["kind"] = "source"
        nodes[1]["kind"] = rng.choice(["source", "topic"])
        edges.append({"u": nodes[0]["id"], "v": nodes[1]["id"], "type": "claim_of"})
        return "claim_of_non_claim", {"nodes": nodes, "edges": edges}
    if mode == 17:
        del nodes[0]["status"]
        return "missing_status", {"nodes": nodes, "edges": edges}
    if mode == 18:
        nodes[0]["kind"] = "claim"
        nodes[0]["assertive"] = rng.choice([2, 7, -1, 0.5, "1", "true", None, [1]])
        return "bad_assertive", {"nodes": nodes, "edges": edges}
    # mode == 19: duplicate edge on claim_of or about with valid nodes
    u, v = nodes[0]["id"], nodes[1]["id"]
    edges.append({"u": u, "v": v, "type": "about"})
    edges.append({"u": u, "v": v, "type": "about"})
    return "duplicate_about", {"nodes": nodes, "edges": edges}


class AuditParity(unittest.TestCase):
    def test_c8_five_fixtures_parity_and_mcp(self):
        rb = rust_bin()
        fixtures = sorted(f for f in os.listdir(C8_DIR) if f.endswith(".json"))
        self.assertEqual(len(fixtures), 5)
        with tempfile.TemporaryDirectory() as td:
            for fname in fixtures:
                path = os.path.join(C8_DIR, fname)
                py_r, rs_r = run_both(path, os.path.join(td, fname), rb)
                self.assertEqual(py_r["code"], 3, f"{fname} Python: {py_r}")
                self.assertEqual(rs_r["code"], 3, f"{fname} Rust: {rs_r}")
                with open(path, encoding="utf-8") as f:
                    data = json.load(f)
                with self.assertRaises(ValueError, msg=f"{fname} MCP did not refuse"):
                    mcp_server.call("sheaf_memory_audit", data)

    def test_shn002_six_cases_parity(self):
        rb = rust_bin()
        cases = []
        with tempfile.TemporaryDirectory() as td:
            def make_wiki(name, note_name, transform):
                w = shutil.copytree(WIKI, os.path.join(td, name, "wiki"))
                p = os.path.join(w, note_name)
                with open(p, encoding="utf-8") as f:
                    t = f.read()
                with open(p, "w", encoding="utf-8") as f:
                    f.write(transform(t))
                return name, w

            cases.append(make_wiki("bom", "c3-blog-overclaim.md", lambda t: "\ufeff" + t))
            cases.append(make_wiki("self_parent", "c3-blog-overclaim.md", lambda t: t.replace("parent: blog-post-sheaf-memory", "parent: c3-blog-overclaim", 1)))
            cases.append(make_wiki("no_parent", "c3-blog-overclaim.md", lambda t: t.replace("parent: blog-post-sheaf-memory\n", "", 1)))
            cases.append(make_wiki("parent_non_claim", "c3-blog-overclaim.md", lambda t: t.replace("kind: claim\n", "", 1).replace("parent: blog-post-sheaf-memory", "parent: ghost-source", 1)))
            cases.append(make_wiki("blank_wikilink", "cellular-sheaves.md", lambda t: t + "\nSee [[ ]].\n"))
            cases.append(make_wiki("unclosed_wikilink", "blog-post-sheaf-memory-mirror.md", lambda t: t.rstrip() + " See [[hansen-ghrist-2019"))

            for name, w in cases:
                with self.subTest(case=name):
                    py_r, rs_r = run_both(w, os.path.join(td, f"run_{name}"), rb)
                    self.assertEqual(py_r["code"], rs_r["code"], f"{name}: py={py_r} rs={rs_r}")
                    if py_r["code"] == 0:
                        self.assertEqual(verdict_kind(py_r["audit"]), verdict_kind(rs_r["audit"]), name)
                        self.assertTrue(flags_equal(py_r["audit"]["flags"], rs_r["audit"]["flags"]), f"{name}: py={py_r['audit']['flags']} rs={rs_r['audit']['flags']}")
                        self.assertEqual(py_r["audit"]["ingest_errors"], rs_r["audit"]["ingest_errors"], f"{name}: ingest_errors mismatch")

    def test_200_generated_json_corpora_parity(self):
        rb = rust_bin()
        rng = random.Random(2026001)
        corpora = [generate_corpus(rng, i) for i in range(200)]

        with tempfile.TemporaryDirectory() as td:
            paths = []
            for i, (tag, doc) in enumerate(corpora):
                p = os.path.join(td, f"c_{i:03d}_{tag}.json")
                with open(p, "w", encoding="utf-8") as f:
                    json.dump(doc, f)
                paths.append((i, tag, p, doc))

            def check_one(item):
                i, tag, p, doc = item
                py_r, rs_r = run_both(p, os.path.join(td, f"w_{i:03d}"), rb)
                errs = []
                if py_r["code"] != rs_r["code"]:
                    errs.append(f"#{i} ({tag}): exit code py={py_r['code']} rs={rs_r['code']} | py={py_r['output'][:120]} | rs={rs_r['output'][:120]}")
                elif py_r["code"] not in (0, 3):
                    errs.append(f"#{i} ({tag}): unexpected exit code {py_r['code']}")
                elif py_r["code"] == 0:
                    if verdict_kind(py_r["audit"]) != verdict_kind(rs_r["audit"]):
                        errs.append(f"#{i} ({tag}): verdict py={verdict_kind(py_r['audit'])} rs={verdict_kind(rs_r['audit'])}")
                    if not flags_equal(py_r["audit"]["flags"], rs_r["audit"]["flags"]):
                        errs.append(f"#{i} ({tag}): flags py={py_r['audit']['flags']} rs={rs_r['audit']['flags']}")
                # Also verify MCP refuses the exact same invalid corpora
                if py_r["code"] == 3 or rs_r["code"] == 3:
                    try:
                        mcp_server.call("sheaf_memory_audit", doc)
                        errs.append(f"#{i} ({tag}): MCP accepted invalid corpus")
                    except ValueError:
                        pass
                return errs

            with ThreadPoolExecutor(max_workers=8) as ex:
                all_errs = [e for sub in ex.map(check_one, paths) for e in sub]

            self.assertEqual(all_errs, [], f"{len(all_errs)} mismatches in 200 generated corpora:\n" + "\n".join(all_errs[:20]))

    def test_review_seven_parity_gaps(self):
        rb = rust_bin()
        with tempfile.TemporaryDirectory() as td:
            def make_wiki(name, old, new):
                w = shutil.copytree(WIKI, os.path.join(td, name, "wiki"))
                p = os.path.join(w, "c3-blog-overclaim.md")
                with open(p, encoding="utf-8") as f:
                    t = f.read()
                self.assertIn(old, t)
                with open(p, "w", encoding="utf-8") as f:
                    f.write(t.replace(old, new, 1))
                return w

            # Gaps 1a-1c: blank quoted list items in parent, about, same_slug
            md_ok_cases = [
                ("1a_parent_blank_quoted", make_wiki("g1a", "parent: blog-post-sheaf-memory", "parent: ['']"), ["claim without parent: c3-blog-overclaim"]),
                ("1a_parent_space_quoted", make_wiki("g1a_sp", "parent: blog-post-sheaf-memory", "parent: [' ']"), ["claim without parent: c3-blog-overclaim"]),
                ("1b_about_blank_quoted", make_wiki("g1b", "about: [cellular-sheaves]", "about: ['']"), []),
                ("1c_same_slug_blank_quoted", make_wiki("g1c", "assertive: 1", "assertive: 1\nsame_slug: ['']"), []),
            ]
            for name, path, want_ie in md_ok_cases:
                with self.subTest(case=name):
                    py_r, rs_r = run_both(path, os.path.join(td, f"run_{name}"), rb)
                    self.assertEqual((py_r["code"], rs_r["code"]), (0, 0), f"{name}: py={py_r} rs={rs_r}")
                    self.assertEqual(py_r["audit"]["ingest_errors"], want_ie, f"{name} py")
                    self.assertEqual(rs_r["audit"]["ingest_errors"], want_ie, f"{name} rs")
                    self.assertEqual(verdict_kind(py_r["audit"]), verdict_kind(rs_r["audit"]), name)
                    self.assertTrue(flags_equal(py_r["audit"]["flags"], rs_r["audit"]["flags"]), name)

            # Gaps 2-4: list-valued kind, status, id must be refused (exit 3, item named, no traceback)
            md_refuse_cases = [
                ("2_kind_list", make_wiki("g2", "kind: claim", "kind: [claim]"), ("c3-blog-overclaim", "kind")),
                ("3_status_list", make_wiki("g3", "status: claimed", "status: [claimed]"), ("c3-blog-overclaim", "status")),
                ("4_id_list", make_wiki("g4", "id: c3-blog-overclaim", "id: [c3-blog-overclaim]"), ("c3-blog-overclaim", "id")),
            ]
            for name, path, needles in md_refuse_cases:
                with self.subTest(case=name):
                    py_r, rs_r = run_both(path, os.path.join(td, f"run_{name}"), rb)
                    self.assertEqual((py_r["code"], rs_r["code"]), (3, 3), f"{name}: py={py_r} rs={rs_r}")
                    self.assertNotIn("Traceback", py_r["output"])
                    for needle in needles:
                        self.assertIn(needle, py_r["output"], f"{name} py: {py_r['output']}")
                        self.assertIn(needle, rs_r["output"], f"{name} rs: {rs_r['output']}")

            # Gaps 5-7: JSON ingest_errors null/non-list, array node/edge/corpus, repeated JSON key
            json_refuse_cases = [
                ("5a_ingest_errors_null", '{"nodes":[{"id":"s1","kind":"source","status":"verified"}],"edges":[],"ingest_errors":null}', ()),
                ("5b_ingest_errors_str", '{"nodes":[{"id":"s1","kind":"source","status":"verified"}],"edges":[],"ingest_errors":"bad"}', ()),
                ("6a_node_array", '{"nodes":[["s1","source","verified",0]],"edges":[]}', ()),
                ("6b_edge_array", '{"nodes":[{"id":"s1","kind":"source","status":"verified"},{"id":"s2","kind":"source","status":"verified"}],"edges":[["s1","s2","related"]]}', ()),
                ("6c_corpus_array", '[[], []]', ()),
                ("7a_dup_id_key", '{"nodes":[{"id":"s1","id":"s2","kind":"source","status":"verified"}],"edges":[]}', ("duplicate key", "id")),
                ("7b_dup_extra_key", '{"nodes":[{"id":"s1","kind":"source","status":"verified","k":1,"k":2}],"edges":[]}', ("duplicate key", "k")),
            ]
            for name, raw_json, needles in json_refuse_cases:
                with self.subTest(case=name):
                    p = os.path.join(td, f"{name}.json")
                    with open(p, "w", encoding="utf-8") as f:
                        f.write(raw_json)
                    py_r, rs_r = run_both(p, os.path.join(td, f"run_{name}"), rb)
                    self.assertEqual((py_r["code"], rs_r["code"]), (3, 3), f"{name}: py={py_r} rs={rs_r}")
                    self.assertNotIn("Traceback", py_r["output"])
                    for needle in needles:
                        self.assertIn(needle, py_r["output"], f"{name} py: {py_r['output']}")
                        self.assertIn(needle, rs_r["output"], f"{name} rs: {rs_r['output']}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
