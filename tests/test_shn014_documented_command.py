"""SHN-014 tests: starting the MCP server exactly as documented must succeed."""
from __future__ import annotations

import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import unittest

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
README_PATH = os.path.join(REPO_ROOT, "README.md")
MCP_SERVER_PATH = os.path.join(REPO_ROOT, "tool", "mcp_server.py")

INIT_REQUEST = json.dumps(
    {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {"name": "test-shn014", "version": "0.1.0"},
        },
    }
) + "\n"

_CLAUDE_MCP_RE = re.compile(r"claude\s+mcp\s+add\s+sheaf\s+--\s+(.+)")
_PLACEHOLDER_REPO_RE = re.compile(r"/(?:abs/path|path/to)/(?:sheaf-products|sheaf-neo4j)(?=/|$)")


def extract_documented_mcp_command(text: str) -> list[str]:
    """Extract the server argv documented after `claude mcp add sheaf -- `."""
    for line in text.splitlines():
        m = _CLAUDE_MCP_RE.search(line)
        if m:
            raw_cmd = m.group(1).strip()
            # Strip trailing markdown backticks if inline code was used.
            raw_cmd = raw_cmd.rstrip("`").strip()
            return shlex.split(raw_cmd, comments=True)
    raise AssertionError("No `claude mcp add sheaf -- ...` command found")


def resolve_for_host(argv: list[str]) -> tuple[list[str], bool]:
    """Resolve documented placeholder paths and map `python` -> `python3` if needed.

    Returns (resolved_argv, mapped_python_to_python3).
    """
    if not argv:
        raise AssertionError("Empty server command")
    resolved = [_PLACEHOLDER_REPO_RE.sub(REPO_ROOT, arg) for arg in argv]
    mapped = False
    if resolved[0] == "python" and shutil.which("python") is None:
        resolved[0] = sys.executable
        mapped = True
    return resolved, mapped


class TestShn014DocumentedCommand(unittest.TestCase):
    def _assert_server_initializes(self, source_label: str, text: str) -> None:
        doc_argv = extract_documented_mcp_command(text)
        run_argv, _mapped = resolve_for_host(doc_argv)

        proc = subprocess.run(
            run_argv,
            input=INIT_REQUEST,
            capture_output=True,
            text=True,
            cwd=REPO_ROOT,
            timeout=15,
        )
        self.assertEqual(
            proc.returncode,
            0,
            f"{source_label} command {doc_argv!r} (executed as {run_argv!r}) failed "
            f"with exit {proc.returncode}.\nstderr:\n{proc.stderr}\nstdout:\n{proc.stdout}",
        )
        lines = [ln for ln in proc.stdout.splitlines() if ln.strip()]
        self.assertTrue(
            lines,
            f"{source_label} command produced no JSON-RPC response on stdout.\nstderr:\n{proc.stderr}",
        )
        resp = json.loads(lines[0])
        self.assertEqual(resp.get("jsonrpc"), "2.0")
        self.assertEqual(resp.get("id"), 1)
        self.assertNotIn("error", resp, f"Unexpected JSON-RPC error: {resp}")
        result = resp.get("result")
        self.assertIsInstance(result, dict)
        self.assertIn("protocolVersion", result)
        self.assertIn("capabilities", result)
        self.assertEqual(result.get("serverInfo", {}).get("name"), "sheaf")

    def test_readme_documented_mcp_command_starts_server(self) -> None:
        with open(README_PATH, encoding="utf-8") as f:
            readme = f.read()
        self._assert_server_initializes("README.md", readme)

    def test_mcp_server_docstring_command_starts_server(self) -> None:
        with open(MCP_SERVER_PATH, encoding="utf-8") as f:
            src = f.read()
        self._assert_server_initializes("tool/mcp_server.py", src)


if __name__ == "__main__":
    unittest.main()
