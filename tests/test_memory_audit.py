"""The Python auditor and its MCP door on notes that are slightly wrong. Needs the core: SHEAF_BIN, or `sheaf` on PATH.

    python -m unittest tests.test_memory_audit      (from the repo root)
"""
import os, shutil, tempfile, unittest
from tool import mcp_server, memory_audit as ma

WIKI = os.path.join(os.path.dirname(__file__), "..", "experiments", "corpus", "sample-wiki")


class Audit(unittest.TestCase):
    def wiki(self, old: str = "", new: str = "") -> str:
        """The sample wiki, with one edit to the note that holds its planted overclaim."""
        d = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, d)
        w = shutil.copytree(WIKI, os.path.join(d, "wiki")); note = os.path.join(w, "c3-blog-overclaim.md")
        with open(note, encoding="utf-8") as f: text = f.read()
        self.assertIn(old, text)
        with open(note, "w", encoding="utf-8") as f: f.write(text.replace(old, new) if old else text)
        return w

    def test_the_sample_wiki_loads_whole(self):
        c = ma.load_corpus(self.wiki())
        self.assertEqual((ma.validate_corpus(c), c["ingest_errors"]), ([], []))

    def test_a_claim_whose_parent_is_misspelt_is_refused(self):
        w = self.wiki("parent: blog-post-sheaf-memory", "parent: blog-post-sheaf-memry")
        self.assertIn("unknown endpoint", "; ".join(ma.validate_corpus(ma.load_corpus(w))))
        self.assertEqual(ma.main(["run", w, "--out", os.path.join(w, "..", "out")]), 3)

    def test_assertive_true_means_the_same_as_1(self):
        claim = lambda word: next(n for n in ma.load_corpus(self.wiki("assertive: 1", f"assertive: {word}"))["nodes"] if n["id"] == "c3-blog-overclaim")
        self.assertEqual(claim("true"), claim("1"))
        self.assertEqual(claim("1")["assertive"], 1)
        self.assertEqual(claim("False")["assertive"], 0)
        self.assertEqual(ma.main(["run", self.wiki("assertive: 1", "assertive: yes"), "--out", "/nonexistent"]), 3)

    def test_other_links_to_nowhere_are_named(self):
        c = ma.load_corpus(self.wiki("about: [cellular-sheaves]", "about: no-such-note"))  # one item, no brackets
        self.assertEqual(c["ingest_errors"], ["dangling link about:c3-blog-overclaim->no-such-note"])

    def test_the_mcp_tool_returns_every_flag_the_auditor_finds(self):
        nodes = [{"id": f"s{i}", "kind": "source", "status": "verified"} for i in range(12)] + [{"id": f"r{i}", "kind": "source", "status": "refuted"} for i in range(12)]
        edges = [{"u": f"s{i}", "v": f"r{i}", "type": "related"} for i in range(12)]
        got = mcp_server.call("sheaf_memory_audit", {"nodes": nodes, "edges": edges})
        self.assertEqual({f["edge"] for f in got["flags"]}, {f"related:s{i}->r{i}" for i in range(12)})
        self.assertEqual(got["flags"], ma.run({"nodes": nodes, "edges": edges})["flags"])

    def test_the_mcp_tool_refuses_a_link_to_nowhere(self):
        with self.assertRaisesRegex(ValueError, "unknown endpoint"):
            mcp_server.call("sheaf_memory_audit", {"nodes": [{"id": "a", "kind": "source", "status": "verified"}], "edges": [{"u": "a", "v": "b", "type": "related"}]})


if __name__ == "__main__":
    unittest.main()
