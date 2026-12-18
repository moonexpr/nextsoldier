#!/usr/bin/env python3
"""Tests of reference_tool.py: --stub, --owners, --preview, --meta and --witness over a repository made for each test, and the meta and the witness of this repository's pilot pages."""
import contextlib
import io
import re
import shutil
import subprocess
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
        "/// fix.engine.SetupLook(bot, config): Looks.\n/// @param bot NextBot The bot.\nfn look() {}\n"
        'const FUNCTIONS: &[(&CStr, CFunction)] = &[\n    (c"SetupLook", look),\n];\n'
    ),
    "docs/reference/doors.md": (
        "# fix.doors\n\n## fix.doors\n\n<!-- reference: module fix.doors lua/fix/doors.lua -->\n\n"
        "### `fix.doors.Open (door, fast)`\n<!-- reference: entry fix.doors.Open -->\n\n"
        "<!-- reference: rest fix.doors -->\n"
    ),
    "docs/reference/bot.md": (
        "<!-- reference: methods ENT lua/entities/fix_bot -->\n\n### `ENT:Hop (p)`\n\n"
        "<!-- reference: rust fix.engine FUNCTIONS native/src/binding.rs -->\n\n### `fix.engine.SetupLook (bot, config)`\n"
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
        self.assertEqual(self.run_tool("--stub", "fix.engine.SetupLook")[1], (
            "/// fix.engine.SetupLook(bot, config): Looks.\n/// @param bot NextBot The bot.\n/// @param config any\n"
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
        self.assertEqual((code, out), (0, "function SetupLook\n"))

    def test_names_of_rows_under_a_cfg_say_it(self):
        (self.root / "native/src/probe.rs").write_text(
            'const FUNCTIONS: &[(&CStr, CFunction)] = &[\n    (c"SetupLook", look),\n'
            '    #[cfg(feature = "probe")]\n    (c"Probe", probe),\n];\n', encoding="utf-8")
        code, out, _ = self.run_tool("--names", "native/src/probe.rs", "FUNCTIONS")
        self.assertEqual((code, out), (0, 'function SetupLook\nfunction Probe cfg(feature = "probe")\n'))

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

    def test_the_meta_holds_the_contracted_sections_alone_a_file_a_root(self):
        folder = self.root / "meta"
        code, _, err = self.run_tool("--meta", str(folder))
        self.assertEqual(code, 0, err)
        self.assertEqual(sorted(path.name for path in folder.iterdir()), ["fix.lua"])
        meta = (folder / "fix.lua").read_text(encoding="utf-8")
        self.assertTrue(meta.startswith("---@meta\n"))
        self.assertIn("fix = {}\nfix.doors = {}\n", meta)
        self.assertIn("--- Opens it.\n---@param door Entity The door.\n---@param fast any\n---@return any\n"
                      "function fix.doors.Open (door, fast) end\n", meta)
        self.assertIn("function fix.doors.Shut (door) end\n", meta)
        self.assertIn("---@type number\nfix.doors.LIMIT = 3\n", meta)
        self.assertNotIn("Hop", meta)
        compile_lua(self, folder / "fix.lua")

    def test_the_meta_is_the_same_text_each_time(self):
        self.run_tool("--meta", str(self.root / "a"))
        self.run_tool("--meta", str(self.root / "b"))
        self.assertEqual((self.root / "a/fix.lua").read_text(), (self.root / "b/fix.lua").read_text())

    def test_the_witness_holds_the_contracted_sections_calls_and_says_how_many(self):
        path = self.root / "out/witness.lua"
        code, out, err = self.run_tool("--witness", str(path))
        self.assertEqual(code, 0, err)
        self.assertEqual(out, "%s: 2 functions\n" % path)
        witness = path.read_text(encoding="utf-8")
        self.assertIn('name = "fix.doors.Open", place = "lua/fix/doors.lua:5", receiver = false,', witness)
        self.assertIn('parameters = { { name = "door", at = 1, types = { "table", "userdata" } } },', witness)
        self.assertIn('parameters = {},\n\t\t\treturns = {}\n', witness)
        self.assertIn('name = "fix.doors.Shut"', witness)
        self.assertNotIn("Hop", witness)
        self.assertNotIn("SetupLook", witness)
        compile_lua(self, path)


def compile_lua(case, path):
    """Fails `case` unless LuaJIT's loadstring takes the file."""
    luajit = shutil.which("luajit")
    case.assertIsNotNone(luajit, "LuaJIT is not on the path (apt-get install luajit)")
    loaded = subprocess.run([luajit, "-e", "assert (loadstring (io.read ('*a'), '=%s'))" % path.name],
                            input=path.read_text(encoding="utf-8"), capture_output=True, text=True)
    case.assertEqual(loaded.returncode, 0, loaded.stderr)


def find_class_block(meta, name):
    """The lines of the `do ... end` block that declares a class in a meta file."""
    start = meta.find("---@class %s\n" % name)
    if start < 0:
        return None
    return meta[start:meta.find("\nend\n", start)]


class PilotMeta(unittest.TestCase):
    """D-01's three pages, from this repository: their meta parses and names every contracted export."""
    PAGES = ("nextbot2/world.md", "nextbot2/behavior.md", "nextbot2/host.md")

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory()
        cls.reference = rt.Reference(ROOT)
        with contextlib.redirect_stdout(io.StringIO()):
            cls.code = rt.main(["--root", str(ROOT), "--meta", cls.folder.name])

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def test_each_file_parses_under_luajit(self):
        self.assertEqual(self.code, 0)
        files = sorted(Path(self.folder.name).glob("*.lua"))
        self.assertIn("nextbot2.lua", [path.name for path in files])
        for path in files:
            compile_lua(self, path)

    def test_every_contracted_export_of_the_pilot_pages_is_named(self):
        meta = (Path(self.folder.name) / "nextbot2.lua").read_text(encoding="utf-8")
        sections = [(page, kind, args) for page, (kind, args) in self.reference.list_contracted_sections()
                    if page in self.PAGES]
        self.assertEqual(sorted({page for page, _, _ in sections}), sorted(self.PAGES))
        named = 0
        for page, kind, args in sections:
            block = find_class_block(meta, args[0]) if kind in ("class", "port") else meta
            self.assertIsNotNone(block, "%s: no class %s in the meta" % (page, args[0]))
            for contract in self.reference.sources.read_contracts(kind, args):
                member = contract.name[len(args[0]) + 1:]
                if kind == "port":
                    wanted = r"^\s*---@field %s fun\(" % re.escape(member)
                elif kind == "class":
                    wanted = r"^\s*function \w+[.:]%s \(" % re.escape(member)
                elif contract.kind.value in ("function", "method"):
                    wanted = r"^function %s \(" % re.escape(contract.name)
                else:
                    wanted = r"^%s = " % re.escape(contract.name)
                self.assertRegex(block, re.compile(wanted, re.MULTILINE), "%s: %s" % (page, contract.name))
                named += 1
        self.assertGreater(named, 60)


class PilotWitness(unittest.TestCase):
    """D-01's three pages, from this repository: the witness names every function and method of them."""

    def test_every_contracted_call_of_the_pilot_pages_is_witnessed(self):
        reference = rt.Reference(ROOT)
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "witness.lua"
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(rt.main(["--root", str(ROOT), "--witness", str(path)]), 0)
            witness = path.read_text(encoding="utf-8")
            compile_lua(self, path)
        named = 0
        for page, (kind, args) in reference.list_contracted_sections():
            if page not in PilotMeta.PAGES:
                continue
            for contract in reference.sources.read_contracts(kind, args):
                if contract.kind.value in ("function", "method"):
                    shown = contract.name if kind == "module" else contract.name[len(args[0]) + 1:]
                    self.assertIn('name = "%s", place = ' % shown, witness, "%s: %s" % (page, contract.name))
                    named += 1
        self.assertIn('class = "nextbot2.world.travel.Queries"', witness)
        self.assertGreater(named, 30)


ROOT = Path(__file__).resolve().parents[2]


if __name__ == "__main__":
    unittest.main()
