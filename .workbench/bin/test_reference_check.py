#!/usr/bin/env python3
"""Tests of reference_check.py: what it reads from source, from pages, and what it reports."""
import tempfile
import unittest
from pathlib import Path

import reference_check as rc

LUA_MODULE = '''\
-- A fixture module.
local Port = core.port
Stray = 1
module ("fixture.host")

NEXTBOT = Port.New ("host", { "Movement" })
LOW, HIGH = 1, 2
_PRIVATE = 3

local Cmd = {}

-- Installs it.
function Install (host)
	current = host
	return current
end

-- Whether it is spent, and whether it is not.
function IsSpent () return true end
function IsFresh () return false end

function Alone () end

function Long ()
	-- a comment of its body
	return 1
end
function After () end

function Cmd:With (fields)
	local t = {}
	function t:Inner () end
	return t
end

Cmd.ZERO = 0

local function Hidden () end
'''

LUA_ENTITY = '''\
ENT.Base = "base_nextbot"
ENT.Behavior = "NextBot2"
ENT.Low, ENT.High = 1, 2

function ENT:Initialize ()
	self.inner = 1
end

function ENT:_Private () end

local function helper () end
'''

RUST_TABLE = '''\
const OTHER: &[(&CStr, CFunction)] = &[
    (c"Nope", nope),
];

const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"Pace", pace),
    (
        c"SetCullByPVS",
        set_cull,
    ),
    #[cfg(feature = "probe")]
    (c"Probe", probe),
];
'''

LUA_CONSOLE = '''\
concommand.Add ("nb2_walker_add", function () end)
CreateConVar ("nb2_debug", "0", FCVAR_NONE, "help")
	CreateClientConVar("nb2_view",   "1")
local name = "x" .. y
concommand.Add (name, f)
local COMMANDS = {}
COMMANDS.nb2_debug_select = function (self) end
function COMMANDS.nb2_select (key, args) end
local convar = G.CreateConVar (
	"nb2_walker_follow_engine", "1")
'''

PAGE = '''\
# fixture.host

Prose with `Install` in it is not an entry.

<!-- reference: module fixture.host lua/fixture/host.lua -->

| Name | What |
|---|---|
| `NEXTBOT` | the port |
| `fixture.host.LOW` | low |
| Plain cell | `HIGH` in a second cell is not an entry |

### `fixture.host.Install (host)`

| Parameter | What |
|---|---|
| `host` | a table whose first cell is no entry: its table's first heading is not Name |

| Name | What |
|---|---|
| `IsSpent ()` | spent |
| `IsFresh ()` | fresh |
| `Alone ()` | alone |
| `Long ()` | long |
| `After ()` | after |

### `Cmd:With (fields)` → a copy

## Not code

<!-- reference: none -->

### `Anything (at, all)`
'''


class ExtractTest(unittest.TestCase):
    def test_module_globals_are_what_follows_the_module_line(self):
        exports = rc.read_module_exports("lua/fixture/host.lua", LUA_MODULE)
        self.assertEqual(exports.module, "fixture.host")
        self.assertEqual(exports.required, frozenset({"NEXTBOT", "LOW", "HIGH", "Install", "IsSpent", "IsFresh", "Alone", "Long", "After"}))

    def test_module_members_are_allowed_not_required(self):
        exports = rc.read_module_exports("lua/fixture/host.lua", LUA_MODULE)
        self.assertEqual(exports.allowed, frozenset({"Cmd.With", "Cmd.ZERO", "t.Inner"}))

    def test_a_file_without_a_module_line_is_no_module(self):
        self.assertIsNone(rc.read_module_exports("lua/fixture/host.lua", "local x = 1\n"))

    def test_methods_of_a_prefix(self):
        exports = rc.read_method_exports([("lua/fixture/shared.lua", LUA_ENTITY)], "ENT")
        self.assertEqual(exports.required, frozenset({"ENT.Base", "ENT.Behavior", "ENT.Initialize", "ENT.Low", "ENT.High"}))

    def test_rust_table_names_one_table_only(self):
        exports = rc.read_rust_exports("native/src/binding.rs", RUST_TABLE, "FUNCTIONS")
        self.assertEqual(exports.required, frozenset({"Pace", "SetCullByPVS", "Probe"}))

    def test_rust_table_missing_is_refused(self):
        with self.assertRaises(rc.ReferenceFault):
            rc.read_rust_exports("native/src/binding.rs", RUST_TABLE, "ABSENT")

    def test_console_names_are_the_literal_ones(self):
        exports = rc.read_console_exports([("lua/fixture/console.lua", LUA_CONSOLE)])
        self.assertEqual(exports.required, frozenset({"nb2_walker_add", "nb2_debug", "nb2_view", "nb2_debug_select", "nb2_select",
                       "nb2_walker_follow_engine"}))


class PageTest(unittest.TestCase):
    def test_sections_and_their_entries(self):
        sections = rc.read_page_sections("host.md", PAGE)
        self.assertEqual(len(sections), 1)
        section = sections[0]
        self.assertEqual((section.kind, section.args), ("module", ("fixture.host", "lua/fixture/host.lua")))
        self.assertEqual(
            [entry.name for entry in section.entries],
            ["NEXTBOT", "LOW", "Install", "IsSpent", "IsFresh", "Alone", "Long", "After", "Cmd.With"],
        )

    def test_an_unknown_kind_is_refused(self):
        with self.assertRaises(rc.ReferenceFault):
            rc.read_page_sections("x.md", "<!-- reference: modul a b -->\n")

    def test_entry_names(self):
        self.assertEqual(rc.parse_entry_name("nextbot2.host.Install (host)", "nextbot2.host"), "Install")
        self.assertEqual(rc.parse_entry_name("ENT:ChasePath (target)", ""), "ENT.ChasePath")
        self.assertEqual(rc.parse_entry_name("ENT.Behavior = \"NextBot2\"", ""), "ENT.Behavior")
        self.assertEqual(rc.parse_entry_name("engine.Pace (bot)", "engine"), "Pace")
        self.assertIsNone(rc.parse_entry_name("(nothing)", ""))


class CheckTest(unittest.TestCase):
    def make_tree(self, page):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        (root / "lua/fixture").mkdir(parents=True)
        (root / "lua/fixture/host.lua").write_text(LUA_MODULE)
        (root / "docs/reference").mkdir(parents=True)
        (root / "docs/reference/host.md").write_text(page)
        return rc.Layout(root=root, pages=root / "docs/reference", module_roots=("lua/fixture",), folder_roots=())

    def test_a_missing_and_a_stale_name_are_both_listed(self):
        page = PAGE.replace("| `NEXTBOT` | the port |\n", "| `GONE` | no longer there |\n")
        problems = rc.check_reference(self.make_tree(page))
        self.assertEqual(
            sorted(problem.render() for problem in problems),
            [
                "docs/reference/host.md: fixture.host: `GONE` is documented but not in lua/fixture/host.lua",
                "docs/reference/host.md: fixture.host: `HIGH` is exported by lua/fixture/host.lua but has no entry",
                "docs/reference/host.md: fixture.host: `NEXTBOT` is exported by lua/fixture/host.lua but has no entry",
            ],
        )

    def test_a_complete_page_passes(self):
        page = PAGE.replace("| Plain cell |", "| `HIGH` |")
        self.assertEqual(rc.check_reference(self.make_tree(page)), [])

    def test_a_methods_section_may_show_its_prefix_under_another_name(self):
        layout = self.make_tree(PAGE.replace("| Plain cell |", "| `HIGH` |") + """
<!-- reference: methods path=Path lua/fixture/path.lua -->

### `Path.SharedBudget ()`
""")
        (layout.root / "lua/fixture/path.lua").write_text("local path = {}\nfunction path.SharedBudget () end\n")
        self.assertEqual([problem.render() for problem in rc.check_reference(layout)], [])

    def test_a_quote_that_matches_its_file_passes_and_one_that_strays_is_listed(self):
        quoted = "function Install (host)\n\tcurrent = host\n\treturn current\nend\n"
        guide = "# A guide\n\n<!-- reference: quote lua/fixture/host.lua -->\n\n```lua\n%s```\n"
        layout = self.make_tree(PAGE.replace("| Plain cell |", "| `HIGH` |"))
        (layout.pages / "guide.md").write_text(guide % quoted)
        self.assertEqual(rc.check_reference(layout), [])
        (layout.pages / "guide.md").write_text(guide % quoted.replace("return current", "return host"))
        self.assertEqual(
            [problem.render() for problem in rc.check_reference(layout)],
            ["docs/reference/guide.md:5: the quoted code is not in lua/fixture/host.lua as it is written there"],
        )

    def test_a_quote_marker_with_no_code_block_after_it_is_refused(self):
        with self.assertRaises(rc.ReferenceFault):
            rc.read_page_quotes("g.md", "<!-- reference: quote a.lua -->\n\nNo code follows.\n")

    def test_a_quote_marker_leaves_the_section_it_is_in_open(self):
        page = PAGE.replace("### `fixture.host.Install (host)`", "<!-- reference: quote lua/fixture/host.lua -->\n\n```lua\nStray = 1\n```\n\n### `fixture.host.Install (host)`")
        names = [entry.name for entry in rc.read_page_sections("host.md", page)[0].entries]
        self.assertIn("Install", names)

    def test_a_module_with_no_section_is_listed(self):
        layout = self.make_tree("# nothing\n")
        self.assertEqual(
            [problem.render() for problem in rc.check_reference(layout)],
            ["lua/fixture/host.lua: module fixture.host has no section in the reference"],
        )

    def test_a_section_naming_the_wrong_module_is_listed(self):
        page = PAGE.replace("module fixture.host lua", "module fixture.hosts lua").replace("Plain cell", "`HIGH`")
        rendered = [problem.render() for problem in rc.check_reference(self.make_tree(page))]
        self.assertIn(
            "docs/reference/host.md: section says fixture.hosts but lua/fixture/host.lua is module fixture.host",
            rendered,
        )

    def test_a_tag_the_reader_refuses_is_named_by_its_file_and_line(self):
        layout = self.make_tree(PAGE.replace("| Plain cell |", "| `HIGH` |") + """
<!-- reference: methods ENT lua/fixture/entity -->

### `ENT:Hop (p)`
""")
        (layout.root / "lua/fixture/entity").mkdir()
        (layout.root / "lua/fixture/entity/init.lua").write_text("function ENT:Hop (p) end\n")
        (layout.root / "lua/fixture/entity/shared.lua").write_text("ENT.Base = 1\n--- Bad.\n---@see x\nfunction ENT:Bad () end\n")
        with self.assertRaises(rc.ReferenceFault) as caught:
            rc.check_reference(layout)
        self.assertTrue(str(caught.exception).startswith("lua/fixture/entity/shared.lua:3: "), str(caught.exception))

    def test_a_skeleton_lists_each_export_with_its_comment(self):
        skeleton = rc.render_module_skeleton(LUA_MODULE, "lua/fixture/host.lua")
        self.assertIn("<!-- reference: module fixture.host lua/fixture/host.lua -->", skeleton)
        self.assertIn("| `Install (host)` | Installs it. |", skeleton)
        self.assertIn("| `NEXTBOT` |", skeleton)

    def test_a_skeleton_shares_a_comment_within_a_paragraph_only(self):
        skeleton = rc.render_module_skeleton(LUA_MODULE, "lua/fixture/host.lua")
        self.assertIn("| `IsFresh ()` | Whether it is spent, and whether it is not. |", skeleton)
        self.assertIn("| `Alone ()` |  |", skeleton)
        self.assertIn("| `After ()` |  |", skeleton)


if __name__ == "__main__":
    unittest.main()
