"""The Python auditor and its MCP door on notes that are slightly wrong. Needs the core: SHEAF_BIN, or `sheaf` on PATH.

    python -m unittest tests.test_memory_audit      (from the repo root)
"""
import io, json, os, shutil, tempfile, unittest
from contextlib import redirect_stdout
from tool import mcp_server, memory_audit as ma

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WIKI = os.path.join(ROOT, "experiments", "corpus", "sample-wiki")
BASELINE = os.path.join(ROOT, "experiments", "corpus", "sample-wiki-baseline", "audit.json")
C8_DIR = os.path.join(ROOT, "tests", "fixtures", "c8")

C8_FIXTURES = [
    ("01_unknown_status.json", ("s1", "unknown status", "maybe")),
    ("02_unknown_kind.json", ("n1", "unknown kind", "note")),
    ("03_unknown_endpoint.json", ("ghost", "unknown endpoint")),
    ("04_self_loop.json", ("s1", "self-loop")),
    ("05_duplicate_edge.json", ("related:s1->s2", "duplicate")),
]


class Audit(unittest.TestCase):
    def wiki(self, old: str = "", new: str = "", note_name: str = "c3-blog-overclaim.md") -> str:
        """The sample wiki, with one edit to a note."""
        d = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, d)
        w = shutil.copytree(WIKI, os.path.join(d, "wiki")); note = os.path.join(w, note_name)
        with open(note, encoding="utf-8") as f: text = f.read()
        if old:
            self.assertIn(old, text)
            with open(note, "w", encoding="utf-8") as f: f.write(text.replace(old, new, 1))
        return w

    def run_cli(self, corpus_path: str) -> tuple[int, str, str]:
        out = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, out)
        buf = io.StringIO()
        with redirect_stdout(buf):
            code = ma.main(["run", corpus_path, "--out", out])
        return code, buf.getvalue(), out

    def write_json(self, data: dict) -> str:
        d = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, d)
        p = os.path.join(d, "corpus.json")
        with open(p, "w", encoding="utf-8") as f: json.dump(data, f)
        return p

    def test_the_sample_wiki_loads_whole(self):
        c = ma.load_corpus(self.wiki())
        self.assertEqual((ma.validate_corpus(c), c["ingest_errors"]), ([], []))

    def test_sample_wiki_matches_baseline(self):
        code, _, out = self.run_cli(WIKI)
        self.assertEqual(code, 0)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: got = json.load(f)
        with open(BASELINE, encoding="utf-8") as f: base = json.load(f)
        self.assertEqual(got["verdict"], base["verdict"])
        self.assertEqual(got["flags"], base["flags"])
        self.assertEqual(got["ingest_errors"], [])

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

    def test_assertive_list_in_markdown_is_refused_without_crash(self):
        w = self.wiki("assertive: 1", "assertive: [1]")
        code, out_text, _ = self.run_cli(w)
        self.assertEqual(code, 3, out_text)
        self.assertIn("assertive", out_text)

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

    # ---- SHN-001: C8 refusal fixtures, JSON assertive, MCP, claim_of, missing status, topics-only ----
    def test_c8_five_fixtures_refused_by_cli_and_mcp(self):
        for fname, needles in C8_FIXTURES:
            path = os.path.join(C8_DIR, fname)
            with self.subTest(fixture=fname):
                code, out_text, _ = self.run_cli(path)
                self.assertEqual(code, 3, f"{fname}: expected exit 3, got {code}: {out_text}")
                for needle in needles:
                    self.assertIn(needle, out_text, f"{fname}: missing {needle!r} in {out_text!r}")
                with open(path, encoding="utf-8") as f:
                    data = json.load(f)
                with self.assertRaises(ValueError) as ctx:
                    mcp_server.call("sheaf_memory_audit", data)
                for needle in needles:
                    self.assertIn(needle, str(ctx.exception), f"{fname} MCP: missing {needle!r} in {ctx.exception}")

    def test_json_and_mcp_assertive_validation(self):
        def make_doc(val):
            return {
                "nodes": [
                    {"id": "s1", "kind": "source", "status": "claimed"},
                    {"id": "c1", "kind": "claim", "status": "claimed", "assertive": val},
                ],
                "edges": [{"u": "s1", "v": "c1", "type": "claim_of"}],
            }
        # Booleans true/false match 1/0
        for bval, ival in [(True, 1), (False, 0)]:
            with self.subTest(valid_assertive=bval):
                c_b, _, out_b = self.run_cli(self.write_json(make_doc(bval)))
                c_i, _, out_i = self.run_cli(self.write_json(make_doc(ival)))
                self.assertEqual((c_b, c_i), (0, 0))
                with open(os.path.join(out_b, "audit.json"), encoding="utf-8") as fb, open(os.path.join(out_i, "audit.json"), encoding="utf-8") as fi:
                    self.assertEqual(json.load(fb)["flags"], json.load(fi)["flags"])
                self.assertEqual(
                    mcp_server.call("sheaf_memory_audit", make_doc(bval))["flags"],
                    mcp_server.call("sheaf_memory_audit", make_doc(ival))["flags"],
                )
        # Invalid assertive values must be refused (exit 3, never crash) in CLI and ValueError in MCP
        for bad in [2, 7, -1, 0.5, "1", "true", None, [1]]:
            with self.subTest(bad_assertive=bad):
                code, out_text, _ = self.run_cli(self.write_json(make_doc(bad)))
                self.assertEqual(code, 3, f"assertive={bad!r}: got {code}: {out_text}")
                self.assertIn("assertive", out_text)
                with self.assertRaisesRegex(ValueError, "assertive"):
                    mcp_server.call("sheaf_memory_audit", make_doc(bad))

    def test_json_and_mcp_refuse_claim_of_to_non_claim_and_missing_status(self):
        non_claim = {
            "nodes": [
                {"id": "s1", "kind": "source", "status": "verified"},
                {"id": "s2", "kind": "source", "status": "verified"},
            ],
            "edges": [{"u": "s1", "v": "s2", "type": "claim_of"}],
        }
        code, out_text, _ = self.run_cli(self.write_json(non_claim))
        self.assertEqual(code, 3, out_text)
        self.assertIn("claim", out_text)
        with self.assertRaisesRegex(ValueError, "claim"):
            mcp_server.call("sheaf_memory_audit", non_claim)

        no_status = {
            "nodes": [{"id": "s1", "kind": "source"}],
            "edges": [],
        }
        code, out_text, _ = self.run_cli(self.write_json(no_status))
        self.assertEqual(code, 3, out_text)
        self.assertIn("status", out_text)
        with self.assertRaisesRegex(ValueError, "status"):
            mcp_server.call("sheaf_memory_audit", no_status)

    def test_topics_only_corpus_is_consistent_with_zero_flags(self):
        doc = {
            "nodes": [
                {"id": "t1", "kind": "topic", "status": "verified"},
                {"id": "t2", "kind": "topic", "status": "refuted"},
            ],
            "edges": [{"u": "t1", "v": "t2", "type": "related"}],
        }
        code, out_text, out = self.run_cli(self.write_json(doc))
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f:
            au = json.load(f)
        self.assertEqual(au["verdict"], "consistent")
        self.assertEqual(au["flags"], {})

    # ---- SHN-002: six cases where a Markdown note went unchecked ----
    def test_shn002_1_bom_front_matter_is_preserved(self):
        w = self.wiki()
        note = os.path.join(w, "c3-blog-overclaim.md")
        with open(note, encoding="utf-8") as f: text = f.read()
        with open(note, "w", encoding="utf-8") as f: f.write("\ufeff" + text)
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
        with open(BASELINE, encoding="utf-8") as f: base = json.load(f)
        self.assertEqual(au["flags"], base["flags"])
        self.assertEqual(au["ingest_errors"], [])

    def test_shn002_2_claim_self_parent_is_refused(self):
        w = self.wiki("parent: blog-post-sheaf-memory", "parent: c3-blog-overclaim")
        code, out_text, _ = self.run_cli(w)
        self.assertEqual(code, 3, out_text)
        self.assertIn("claim_of:c3-blog-overclaim->c3-blog-overclaim", out_text)
        self.assertIn("self-loop", out_text)

    def test_shn002_3_claim_without_parent_is_named(self):
        w = self.wiki("parent: blog-post-sheaf-memory\n", "")
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
        self.assertIn("claim without parent: c3-blog-overclaim", au["ingest_errors"])
        with open(os.path.join(out, "summary.md"), encoding="utf-8") as f:
            self.assertIn("claim without parent: c3-blog-overclaim", f.read())

    def test_shn002_4_parent_on_non_claim_or_missing_kind_is_named(self):
        # Missing kind: claim (defaults to source) with a ghost parent
        w1 = self.wiki("kind: claim\nstatus: claimed\nparent: blog-post-sheaf-memory", "status: claimed\nparent: ghost-source")
        code, out_text, out = self.run_cli(w1)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
        self.assertIn("parent on non-claim source:c3-blog-overclaim->ghost-source", au["ingest_errors"])
        # Explicit kind: source with a parent
        w2 = self.wiki("status: claimed", "status: claimed\nparent: hansen-ghrist-2019", note_name="blog-post-sheaf-memory.md")
        code2, out_text2, out2 = self.run_cli(w2)
        self.assertEqual(code2, 0, out_text2)
        with open(os.path.join(out2, "audit.json"), encoding="utf-8") as f: au2 = json.load(f)
        self.assertIn("parent on non-claim source:blog-post-sheaf-memory->hansen-ghrist-2019", au2["ingest_errors"])

    def test_shn002_5_blank_wikilink_is_named_not_dangling_edge(self):
        w = self.wiki("Topic.", "Topic with [[ ]] link.", note_name="cellular-sheaves.md")
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
        self.assertIn("blank wikilink in cellular-sheaves", au["ingest_errors"])
        self.assertFalse(any(e.startswith("dangling link ") for e in au["ingest_errors"]), au["ingest_errors"])

    def test_shn002_6_unclosed_wikilink_is_named_not_real_edge(self):
        w = self.wiki("status never checked.", "status never checked. See [[hansen-ghrist-2019", note_name="blog-post-sheaf-memory-mirror.md")
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
        self.assertIn("unclosed wikilink in blog-post-sheaf-memory-mirror: [[hansen-ghrist-2019", au["ingest_errors"])
        self.assertNotIn("related:blog-post-sheaf-memory-mirror->hansen-ghrist-2019", au["flags"])

    def test_shn002_self_wikilink_not_counted_as_pointing_nowhere(self):
        w = self.wiki("Related to [[hansen-ghrist-2019]].", "Related to [[hansen-ghrist-2019]] and [[blog-post-sheaf-memory]].", note_name="blog-post-sheaf-memory.md")
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
        self.assertEqual(au["ingest_errors"], ["self-link related:blog-post-sheaf-memory"])
        self.assertNotIn("point nowhere", out_text)
        self.assertIn("1 note/link issue(s)", out_text)

    # ---- Review parity follow-up: 7 edge cases ----
    def test_parity_gap1_blank_quoted_list_items_in_front_matter(self):
        # parent: [''] (and [' ']) on a claim -> treated as empty parent -> claim without parent
        for val in ("['']", '[""]', "[' ']"):
            with self.subTest(parent=val):
                w = self.wiki("parent: blog-post-sheaf-memory", f"parent: {val}")
                code, out_text, out = self.run_cli(w)
                self.assertEqual(code, 0, out_text)
                with open(os.path.join(out, "audit.json"), encoding="utf-8") as f: au = json.load(f)
                self.assertEqual(au["ingest_errors"], ["claim without parent: c3-blog-overclaim"])
        # about: [''] and same_slug: [''] -> treated as empty list, no dangling link
        w_about = self.wiki("about: [cellular-sheaves]", "about: ['']")
        code, out_text, out = self.run_cli(w_about)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["ingest_errors"], [])
        w_slug = self.wiki("assertive: 1", "assertive: 1\nsame_slug: ['']")
        code, out_text, out = self.run_cli(w_slug)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f:
            self.assertEqual(json.load(f)["ingest_errors"], [])

    def test_parity_gaps2_to_4_list_valued_scalar_front_matter_refused(self):
        cases = [
            ("kind: claim", "kind: [claim]", ("c3-blog-overclaim", "kind")),
            ("status: claimed", "status: [claimed]", ("c3-blog-overclaim", "status")),
            ("id: c3-blog-overclaim", "id: [c3-blog-overclaim]", ("c3-blog-overclaim", "id")),
        ]
        for old, new, needles in cases:
            with self.subTest(edit=new):
                w = self.wiki(old, new)
                code, out_text, _ = self.run_cli(w)
                self.assertEqual(code, 3, out_text)
                for needle in needles:
                    self.assertIn(needle, out_text)

    def test_parity_gaps5_to_7_json_ingest_errors_array_node_and_duplicate_key(self):
        # Gap 5: ingest_errors null / non-list / non-string item
        for bad_ie in (None, "err", 123, {}, [123]):
            with self.subTest(ingest_errors=bad_ie):
                doc = {"nodes": [{"id": "s1", "kind": "source", "status": "verified"}], "edges": [], "ingest_errors": bad_ie}
                code, out_text, _ = self.run_cli(self.write_json(doc))
                self.assertEqual(code, 3, out_text)
                self.assertIn("ingest_errors", out_text)
                with self.assertRaisesRegex(ValueError, "ingest_errors"):
                    mcp_server.call("sheaf_memory_audit", doc)

        # Gap 6: JSON node / edge written as array
        for bad_doc in (
            {"nodes": [["s1", "source", "verified", 0]], "edges": []},
            {"nodes": [{"id": "s1", "kind": "source", "status": "verified"}, {"id": "s2", "kind": "source", "status": "verified"}], "edges": [["s1", "s2", "related"]]},
        ):
            code, out_text, _ = self.run_cli(self.write_json(bad_doc))
            self.assertEqual(code, 3, out_text)
            with self.assertRaises(ValueError):
                mcp_server.call("sheaf_memory_audit", bad_doc)

        # Gap 7: JSON node with repeated key
        d = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, d)
        p = os.path.join(d, "dup_key.json")
        with open(p, "w", encoding="utf-8") as f:
            f.write('{"nodes":[{"id":"s1","id":"s2","kind":"source","status":"verified"}],"edges":[]}')
        code, out_text, _ = self.run_cli(p)
        self.assertEqual(code, 3, out_text)
        self.assertIn("duplicate key", out_text)
        self.assertIn("id", out_text)

    # ---- SHN-003: explicit tests for F02-F05 ----
    def test_shn003_f02_mcp_fills_topics_before_flagging(self):
        # s1 verified (1.0), s2 unverified (0.0), t topic: fill puts t at 0.5, so BOTH about edges flag at discord 4.0.
        # Without the fill, t stays at 0.0 and only about:s1->t flags at discord 16.0.
        doc = {
            "nodes": [
                {"id": "s1", "kind": "source", "status": "verified"},
                {"id": "s2", "kind": "source", "status": "unverified"},
                {"id": "t", "kind": "topic", "status": "unverified"},
            ],
            "edges": [
                {"u": "s1", "v": "t", "type": "about"},
                {"u": "s2", "v": "t", "type": "about"},
            ],
        }
        got = mcp_server.call("sheaf_memory_audit", doc)
        expected = ma.run(doc)
        self.assertEqual(got["flags"], expected["flags"])
        self.assertEqual({f["edge"] for f in got["flags"]}, {"about:s1->t", "about:s2->t"})
        for f in got["flags"]:
            self.assertAlmostEqual(f["discord"], 4.0, places=6)

        # g2_prime: t1 between verified (1.0) and partly verified (0.75) fills to 0.875 (discord 0.25 <= 0.5) -> NOT flagged
        doc_g2 = {
            "nodes": [
                {"id": "a", "kind": "source", "status": "verified"},
                {"id": "b", "kind": "source", "status": "partly verified"},
                {"id": "t1", "kind": "topic", "status": "unverified"},
            ],
            "edges": [
                {"u": "a", "v": "t1", "type": "about"},
                {"u": "b", "v": "t1", "type": "about"},
            ],
        }
        got_g2 = mcp_server.call("sheaf_memory_audit", doc_g2)
        self.assertEqual(got_g2["flags"], ma.run(doc_g2)["flags"])
        self.assertEqual(got_g2["flags"], [])

    def test_shn003_f03_cli_stdout_prints_dangling_and_issue_counts(self):
        w_dangling = self.wiki("assertive: 1", "assertive: 1\nsame_slug: [no-such-note]")
        code1, out1, _ = self.run_cli(w_dangling)
        self.assertEqual(code1, 0, out1)
        self.assertIn("1 link(s) point nowhere", out1)

        w_issue = self.wiki("parent: blog-post-sheaf-memory\n", "")
        code2, out2, _ = self.run_cli(w_issue)
        self.assertEqual(code2, 0, out2)
        self.assertIn("1 note/link issue(s)", out2)

    def test_shn003_f04_summary_md_lists_dangling_and_self_link(self):
        w = self.wiki("assertive: 1", "assertive: 1\nsame_slug: [no-such-note]")
        src = os.path.join(w, "blog-post-sheaf-memory.md")
        with open(src, encoding="utf-8") as f:
            text = f.read()
        with open(src, "w", encoding="utf-8") as f:
            f.write(text.replace("Related to [[hansen-ghrist-2019]].", "Related to [[hansen-ghrist-2019]] and [[blog-post-sheaf-memory]].", 1))
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "summary.md"), encoding="utf-8") as f:
            summary = f.read()
        self.assertIn("## Ingest errors (2)", summary)
        self.assertIn("- dangling link same_slug:c3-blog-overclaim->no-such-note", summary)
        self.assertIn("- self-link related:blog-post-sheaf-memory", summary)

    def test_shn003_f05_audit_json_records_self_link(self):
        w = self.wiki(
            "Related to [[hansen-ghrist-2019]].",
            "Related to [[hansen-ghrist-2019]] and [[blog-post-sheaf-memory]].",
            note_name="blog-post-sheaf-memory.md",
        )
        code, out_text, out = self.run_cli(w)
        self.assertEqual(code, 0, out_text)
        with open(os.path.join(out, "audit.json"), encoding="utf-8") as f:
            au = json.load(f)
        self.assertIn("self-link related:blog-post-sheaf-memory", au["ingest_errors"])


if __name__ == "__main__":
    unittest.main()
