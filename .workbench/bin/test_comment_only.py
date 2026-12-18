#!/usr/bin/env python3
"""Tests of comment_only.py: a range of commits that changes only comments in Lua, and one that changes code."""
import contextlib
import io
import subprocess
import tempfile
import unittest
from pathlib import Path

import comment_only as co


class Strip(unittest.TestCase):
    def test_line_comments_and_doc_blocks_go(self):
        before = "local x = 1\nfunction F (a)\n\treturn a\nend\n"
        after = "--- F's contract.\n---@param a number\nlocal x = 1 -- one\nfunction F (a)\n\treturn a\nend\n"
        self.assertEqual(co.strip_lua(before), co.strip_lua(after))

    def test_a_long_comment_goes(self):
        self.assertEqual(co.strip_lua("--[[ a\nlong note ]]\nx = 1\n"), co.strip_lua("x = 1\n"))
        self.assertEqual(co.strip_lua("--[==[ a ]] note ]==]\nx = 1\n"), co.strip_lua("x = 1\n"))

    def test_dashes_in_a_string_stay(self):
        self.assertNotEqual(co.strip_lua('x = "a -- b"\n'), co.strip_lua('x = "a"\n'))
        self.assertNotEqual(co.strip_lua("x = [[a -- b]]\n"), co.strip_lua("x = [[a]]\n"))
        self.assertNotEqual(co.strip_lua("x = 'it''s -- b'\n"), co.strip_lua("x = 'it''s'\n"))

    def test_a_code_change_is_seen(self):
        self.assertNotEqual(co.strip_lua("x = 1 -- a\n"), co.strip_lua("x = 2 -- a\n"))

    def test_spacing_between_tokens_is_not_code(self):
        aligned = 'ENT.Base      = "base"\nENT.PrintName = "City Scanner"\n'
        single = 'ENT.Base = "base"\nENT.PrintName = "City Scanner"\n'
        self.assertEqual(co.strip_lua(aligned), co.strip_lua(single))
        self.assertEqual(co.strip_lua("\tx = 1\n"), co.strip_lua("x\t=  1\n"))

    def test_spacing_in_a_string_stays(self):
        self.assertNotEqual(co.strip_lua('x = "a  b"\n'), co.strip_lua('x = "a b"\n'))
        self.assertNotEqual(co.strip_lua("x = [[a  b]]\n"), co.strip_lua("x = [[a b]]\n"))

    def test_spacing_that_parts_two_tokens_stays(self):
        self.assertNotEqual(co.strip_lua("local ab = 1\n"), co.strip_lua("local a b = 1\n"))

    def test_an_escaped_quote_keeps_the_string_open(self):
        self.assertNotEqual(co.strip_lua('x = "a\\" -- b"\n'), co.strip_lua('x = "a\\"\n'))


def _git(root, *args):
    subprocess.run(["git", "-C", str(root)] + list(args), check=True, capture_output=True,
                   env={"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
                        "GIT_COMMITTER_EMAIL": "t@t", "PATH": "/usr/bin:/bin", "HOME": str(root)})


def _commit(root, files, message):
    for name, text in files.items():
        path = Path(root) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    _git(root, "add", "-A")
    _git(root, "-c", "commit.gpgsign=false", "commit", "-q", "-m", message)


def _run(root, revisions):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = co.main(["--root", str(root), revisions])
    return code, out.getvalue()


class Range(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        _git(self.root, "init", "-q")
        _commit(self.root, {"lua/a.lua": "local x = 1\n", "docs/a.md": "A page.\n"}, "first")

    def tearDown(self):
        self.folder.cleanup()

    def test_comments_only_passes(self):
        _commit(self.root, {"lua/a.lua": "--- X.\nlocal x = 1 -- one\n", "docs/a.md": "Another page.\n"}, "comments")
        code, out = _run(self.root, "HEAD~1..HEAD")
        self.assertEqual(code, 0)
        self.assertEqual(out, "comments only\n")

    def test_a_code_change_fails_naming_its_file(self):
        _commit(self.root, {"lua/a.lua": "--- X.\nlocal x = 2\n"}, "code")
        code, out = _run(self.root, "HEAD~1..HEAD")
        self.assertEqual(code, 1)
        self.assertIn("lua/a.lua", out)

    def test_a_new_file_with_code_fails(self):
        _commit(self.root, {"lua/b.lua": "local y = 1\n"}, "new")
        code, out = _run(self.root, "HEAD~1..HEAD")
        self.assertEqual(code, 1)
        self.assertIn("lua/b.lua", out)

    def test_a_range_is_required(self):
        with self.assertRaises(SystemExit):
            with contextlib.redirect_stderr(io.StringIO()):
                co.main(["--root", str(self.root), "HEAD"])


if __name__ == "__main__":
    unittest.main(verbosity=0)
