#!/usr/bin/env python3
"""Tests of reference_tool.py: --stub, --owners and --preview over a repository made for each test."""
import contextlib
import io
import tempfile
import unittest
from pathlib import Path

import reference_tool as rt

FILES = {
    "lua/fix/doors.lua": (
        'module ("fix.doors")\n\n'
        "--- Opens it.\n---@param door Entity The door.\nfunction Open (door, fast) end\n\n"
        "function Shut (door) end\n\nLIMIT = 3\n"
    ),
    "lua/fix/sh_init.lua": 'Load ("fix/doors.lua")\n',
    "lua/entities/fix_bot/init.lua": "function ENT:Hop (p) end\n",
    "lua/entities/fix_bot/cl_init.lua": "function ENT:Hop (p) end\n",
    "native/src/binding.rs": (
        "/// fix.engine.Look(bot, config): Looks.\n/// @param bot NextBot The bot.\nfn look() {}\n"
        'const FUNCTIONS: &[(&CStr, CFunction)] = &[\n    (c"Look", look),\n];\n'
    ),
    "docs/reference/doors.md": (
        "# fix.doors\n\n## fix.doors\n\n<!-- reference: module fix.doors lua/fix/doors.lua -->\n\n"
        "### `fix.doors.Open (door, fast)`\n<!-- reference: entry fix.doors.Open -->\n\n"
        "<!-- reference: rest fix.doors -->\n"
    ),
    "docs/reference/bot.md": (
        "<!-- reference: methods ENT lua/entities/fix_bot -->\n\n### `ENT:Hop (p)`\n\n"
        "<!-- reference: rust fix.engine FUNCTIONS native/src/binding.rs -->\n\n### `fix.engine.Look (bot, config)`\n"
    ),
    "docs/reference/more.md": "<!-- reference: module fix.doors lua/fix/doors.lua -->\n",
}


class Tool(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for path, text in FILES.items():
            (self.root / path).parent.mkdir(parents=True, exist_ok=True)
            (self.root / path).write_text(text, encoding="utf-8")

    def run_tool(self, *argv):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = rt.main(["--root", str(self.root)] + list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_a_stub_keeps_what_is_annotated_and_owes_the_rest(self):
        code, out, err = self.run_tool("--stub", "fix.doors.Open")
        self.assertEqual(code, 0)
        self.assertEqual(out, "--- Opens it.\n---@param door Entity The door.\n---@param fast any\n---@return any\n")
        self.assertIn("lua/fix/doors.lua:5", err)

    def test_a_stub_of_an_unannotated_function_is_its_parameters(self):
        self.assertEqual(self.run_tool("--stub", "fix.doors.Shut")[1], "--- \n---@param door any\n---@return any\n")

    def test_a_stub_of_a_name_defined_twice_names_each_place(self):
        code, out, _ = self.run_tool("--stub", "ENT:Hop")
        self.assertEqual(code, 0)
        self.assertEqual(out, (
            "-- lua/entities/fix_bot/cl_init.lua:1\n--- \n---@param p any\n---@return any\n"
            "-- lua/entities/fix_bot/init.lua:1\n--- \n---@param p any\n---@return any\n"))

    def test_a_rust_stub_begins_with_the_lua_call(self):
        self.assertEqual(self.run_tool("--stub", "fix.engine.Look")[1], (
            "/// fix.engine.Look(bot, config): Looks.\n/// @param bot NextBot The bot.\n/// @param config any\n"
            "/// @return any\n"))

    def test_a_stub_of_no_export_is_refused(self):
        code, _, err = self.run_tool("--stub", "fix.doors.Gone")
        self.assertEqual(code, 2)
        self.assertIn("fix.doors.Gone", err)

    def test_the_owners_map_each_source_file_to_its_pages(self):
        code, out, _ = self.run_tool("--owners")
        self.assertEqual(code, 0)
        self.assertEqual(out, (
            "lua/entities/fix_bot/cl_init.lua: bot.md\n"
            "lua/entities/fix_bot/init.lua: bot.md\n"
            "lua/fix/doors.lua: doors.md, more.md\n"
            "native/src/binding.rs: bot.md\n"))

    def test_a_preview_is_the_page_as_the_build_fills_it(self):
        code, out, _ = self.run_tool("--preview", "doors.md")
        self.assertEqual(code, 0)
        self.assertNotIn("<!-- reference: entry", out)
        self.assertIn("### `fix.doors.Open (door, fast)`\nOpens it.\n", out)
        self.assertIn("### `fix.doors.Shut (door)`\n", out)
        self.assertIn("| `LIMIT` | `3` | |", out)
        self.assertEqual(out, self.run_tool("--preview", "docs/reference/doors.md")[1])

    def test_names_are_a_rust_tables_rows_each_with_its_kind(self):
        code, out, _ = self.run_tool("--names", "native/src/binding.rs", "FUNCTIONS")
        self.assertEqual((code, out), (0, "function Look\n"))

    def test_names_of_rows_under_a_cfg_say_it(self):
        (self.root / "native/src/probe.rs").write_text(
            'const FUNCTIONS: &[(&CStr, CFunction)] = &[\n    (c"Look", look),\n'
            '    #[cfg(feature = "probe")]\n    (c"Probe", probe),\n];\n', encoding="utf-8")
        code, out, _ = self.run_tool("--names", "native/src/probe.rs", "FUNCTIONS")
        self.assertEqual((code, out), (0, 'function Look\nfunction Probe cfg(feature = "probe")\n'))

    def test_names_without_a_table_are_those_registered_one_by_one(self):
        (self.root / "native/src/open.rs").write_text(
            'fn open(l: L) {\n    set_function(l, c"Hop", hop);\n    (api.setfield)(l, -2, c"refused".as_ptr());\n}\n',
            encoding="utf-8")
        code, out, _ = self.run_tool("--names", "native/src/open.rs")
        self.assertEqual((code, out), (0, "function Hop\nfield refused\n"))

    def test_names_of_a_table_the_file_lacks_are_refused(self):
        code, _, err = self.run_tool("--names", "native/src/binding.rs", "GONE")
        self.assertEqual(code, 2)
        self.assertIn("GONE", err)

    def test_a_preview_of_no_page_is_refused(self):
        self.assertEqual(self.run_tool("--preview", "gone.md")[0], 2)


if __name__ == "__main__":
    unittest.main()
