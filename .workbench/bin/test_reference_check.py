#!/usr/bin/env python3
"""Tests of reference_check.py: what it reads from source, from pages, and what it reports."""
import contextlib
import io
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


LUA_ANNOTATED = """\
module ("fixture.doors")

--- Whether a door blocks a team.
---@param door Entity The door.
---@param team number The team.
---@return boolean blocked Whether it does.
function BlockedTeam (door, team) end

--- Opens it.
---@param door Entity The door.
---@return nil
function Open (door) end

--- A door's toggle state.
TS_AT_TOP, TS_AT_BOTTOM = 0, 1
"""

CONTRACTED_PAGE = """\
# fixture.doors

<!-- reference: module fixture.doors lua/fixture/doors.lua -->

### `fixture.doors.BlockedTeam (door, team)`
<!-- reference: entry fixture.doors.BlockedTeam -->

```lua
local blocked = fixture.doors.BlockedTeam (door, 2)
```

<!-- reference: rest fixture.doors -->
"""

RUST_KINDS = """\
/// kinds.TacticalMonitor(config) -> table: the top of a soldier's tree.
/// @param config table What it runs.
pub struct Tactical;

impl Act for Tactical {
    const NAME: &'static CStr = c"TacticalMonitor";
}

/// kinds.CreateWalker(model) -> userdata: a walker, registered.
/// @param model table The walker's model.
unsafe extern "C-unwind" fn create_walker(l: L) -> c_int {
    0
}

pub unsafe fn provide(l: L, table: c_int) {
    set_function(l, c"CreateWalker", create_walker);
    // why it registered no walker
    if let Err(why) = provide_search(l) {
        push_str(l, &why);
        (api.setfield)(l, table, c"CreateWalkerRefused".as_ptr());
    }
}
"""

RUST_HANDLE = """\
impl Native for Routes {
    const NAME: &'static CStr = c"NodeRoutes";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"__gc", routes_gc),
        (c"Count", routes_count),
        (c"Route", routes_route),
    ];
}

/// routes:Count() -> number: how many routes it holds.
/// @return number count The routes.
unsafe extern "C-unwind" fn routes_count(l: L) -> c_int {
    0
}

/// routes:Route(index) -> the route at an index.
unsafe extern "C-unwind" fn routes_route(l: L) -> c_int {
    0
}
"""

LUA_PORTED = """\
local Port = core.port
module ("fixture.ported")

--- What a door needs of its mode.
---@class fixture.ported.HOST
---@field Movement fun(self, ent: Entity): table The movement measures of a body.
---@field Spare fun(self): nil A method the port does not list.
HOST = Port.New ("Door host", { "Movement", "TeamOf" })

--- A store of charge.
---@class fixture.ported.Battery
local Battery = {}

--- The charge it holds now.
---@param now number The time, in seconds.
---@return number level
function Battery:Level (now) end

function Battery:Spend (amount) end
"""


class ContractedTest(unittest.TestCase):
    """Plan section 2.4: a section holding an entry or rest marker is contracted."""

    def make_tree(self, page, source=LUA_ANNOTATED, files=None):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        for path, text in dict({"lua/fixture/doors.lua": source}, **(files or {})).items():
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            (root / path).write_text(text)
        (root / "docs/reference").mkdir(parents=True)
        (root / "docs/reference/doors.md").write_text(page)
        return rc.Layout(root=root, pages=root / "docs/reference", module_roots=("lua/fixture",), folder_roots=())

    def check(self, page, source=LUA_ANNOTATED, files=None):
        return [problem.render() for problem in rc.check_reference(self.make_tree(page, source, files))]

    def test_a_section_with_a_fill_marker_is_contracted_and_one_without_is_legacy(self):
        contracted, = rc.read_page_sections("doors.md", CONTRACTED_PAGE)
        self.assertTrue(contracted.contracted)
        self.assertEqual([(fill.kind, fill.name) for fill in contracted.fills],
                         [("entry", "fixture.doors.BlockedTeam"), ("rest", "fixture.doors")])
        legacy, = rc.read_page_sections("host.md", PAGE)
        self.assertFalse(legacy.contracted)

    def test_a_contracted_section_whose_exports_are_annotated_passes(self):
        self.assertEqual(self.check(CONTRACTED_PAGE), [])

    # 1. D4 on contracted sections.

    def test_a_function_without_a_description_names_its_file_line_and_stub(self):
        source = LUA_ANNOTATED.replace("--- Opens it.\n", "")
        self.assertEqual(self.check(CONTRACTED_PAGE, source), [
            "lua/fixture/doors.lua:11: `fixture.doors.Open` lacks a description; "
            "reference_tool.py --stub fixture.doors.Open prints its block",
        ])

    def test_a_function_without_a_param_or_a_return_lacks_them(self):
        source = LUA_ANNOTATED.replace("---@param team number The team.\n", "").replace("---@return nil\n", "")
        self.assertEqual(self.check(CONTRACTED_PAGE, source), [
            "lua/fixture/doors.lua:6: `fixture.doors.BlockedTeam` lacks @param team; "
            "reference_tool.py --stub fixture.doors.BlockedTeam prints its block",
            "lua/fixture/doors.lua:10: `fixture.doors.Open` lacks @return; "
            "reference_tool.py --stub fixture.doors.Open prints its block",
        ])

    def test_params_out_of_the_codes_order_or_naming_no_parameter_are_problems(self):
        source = LUA_ANNOTATED.replace("---@param door Entity The door.\n---@param team number The team.\n",
                                       "---@param team number The team.\n---@param door Entity The door.\n"
                                       "---@param extra number None.\n")
        problems = self.check(CONTRACTED_PAGE, source)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("its @params in the code's order (door, team)", problems[0])
        self.assertIn("@param extra names no parameter", problems[0])

    def test_a_value_without_a_description_or_with_an_expression_and_no_type_lacks_them(self):
        source = LUA_ANNOTATED.replace("--- A door's toggle state.\n", "") + "\n--- How long it waits.\nWAIT = 2 * TICK\n"
        self.assertEqual(self.check(CONTRACTED_PAGE, source), [
            "lua/fixture/doors.lua:14: `fixture.doors.TS_AT_TOP` lacks a description; "
            "reference_tool.py --stub fixture.doors.TS_AT_TOP prints its block",
            "lua/fixture/doors.lua:14: `fixture.doors.TS_AT_BOTTOM` lacks a description; "
            "reference_tool.py --stub fixture.doors.TS_AT_BOTTOM prints its block",
            "lua/fixture/doors.lua:17: `fixture.doors.WAIT` lacks a ---@type; "
            "reference_tool.py --stub fixture.doors.WAIT prints its block",
        ])

    def test_a_type_outside_the_closed_vocabulary_is_a_problem(self):
        source = LUA_ANNOTATED.replace("---@param door Entity The door.\n---@return nil", "---@param door Dor The door.\n---@return nil")
        problems = self.check(CONTRACTED_PAGE, source)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("`fixture.doors.Open` lacks a known type for door (`Dor`)", problems[0])

    def test_a_class_the_source_declares_is_a_known_type(self):
        source = LUA_ANNOTATED.replace("---@param door Entity The door.\n---@return nil",
                                       "---@param door fixture.Door The door.\n---@return nil")
        files = {"lua/fixture/door.lua": "--- A door.\n---@class fixture.Door\nlocal Door = {}\n"}
        self.assertEqual(self.check(CONTRACTED_PAGE, source, files), [])

    def test_a_legacy_section_over_the_same_unannotated_source_keeps_the_names_only_comparison(self):
        source = LUA_ANNOTATED.replace("--- Opens it.\n", "").replace("---@return nil\n", "")
        page = ("<!-- reference: module fixture.doors lua/fixture/doors.lua -->\n\n| Name | What |\n|---|---|\n"
                "| `BlockedTeam` | x |\n| `Open` | x |\n| `TS_AT_TOP` | x |\n| `TS_AT_BOTTOM` | x |\n")
        self.assertEqual(self.check(page, source), [])

    # 2. The marker rules.

    def test_an_entry_marker_naming_no_export_is_a_problem(self):
        page = CONTRACTED_PAGE.replace("entry fixture.doors.BlockedTeam", "entry fixture.doors.Blocked")
        self.assertIn("docs/reference/doors.md:6: the entry marker names `fixture.doors.Blocked`, "
                      "no export of lua/fixture/doors.lua", self.check(page))

    def test_without_a_rest_every_export_needs_an_entry(self):
        page = CONTRACTED_PAGE.replace("<!-- reference: rest fixture.doors -->\n", "")
        self.assertEqual(self.check(page), [
            "docs/reference/doors.md: fixture.doors: `fixture.doors.%s` is reached by no entry marker, "
            "and the section has no rest marker" % name for name in ("Open", "TS_AT_BOTTOM", "TS_AT_TOP")
        ])

    def test_an_entry_for_every_export_needs_no_rest(self):
        page = CONTRACTED_PAGE.replace("<!-- reference: rest fixture.doors -->\n", "".join(
            "### `%s`\n<!-- reference: entry fixture.doors.%s -->\n\n" % (name, name)
            for name in ("Open", "TS_AT_TOP", "TS_AT_BOTTOM")))
        self.assertEqual(self.check(page), [])

    def test_a_rest_marker_naming_another_section_is_a_problem(self):
        page = CONTRACTED_PAGE.replace("rest fixture.doors", "rest fixture.windows")
        self.assertIn("docs/reference/doors.md:12: the rest of fixture.windows stands in the section of fixture.doors",
                      self.check(page))

    def test_an_export_placed_twice_is_a_problem(self):
        page = CONTRACTED_PAGE + "<!-- reference: entry fixture.doors.BlockedTeam -->\n"
        self.assertIn("docs/reference/doors.md:13: `fixture.doors.BlockedTeam` has an entry marker already, at line 6",
                      self.check(page))

    def test_a_hand_written_table_of_entries_is_refused_in_a_contracted_section(self):
        for heading in ("Name", "Function"):
            page = CONTRACTED_PAGE + "\n| %s | What |\n|---|---|\n| `Open (door)` | opens it |\n" % heading
            self.assertIn("docs/reference/doors.md:14: a hand-written table of entries in a contracted section: "
                          "the contract is filled from the source", self.check(page))

    def test_a_table_of_prose_stays_in_a_contracted_section(self):
        page = CONTRACTED_PAGE + "\n| Case | What |\n|---|---|\n| A team of one | it blocks |\n"
        self.assertEqual(self.check(page), [])

    def test_a_heading_naming_no_export_is_stale(self):
        page = CONTRACTED_PAGE + "\n### `fixture.doors.Close (door)`\n"
        self.assertIn("docs/reference/doors.md: fixture.doors: `Close` is documented but not in lua/fixture/doors.lua",
                      self.check(page))

    def test_a_fill_marker_in_no_section_or_naming_two_things_is_refused(self):
        with self.assertRaises(rc.ReferenceFault):
            rc.read_page_sections("doors.md", "<!-- reference: entry fixture.doors.Open -->\n")
        with self.assertRaises(rc.ReferenceFault):
            rc.read_page_sections("doors.md", CONTRACTED_PAGE + "<!-- reference: entry a b -->\n")

    def test_a_marker_inside_a_code_block_is_text(self):
        page = CONTRACTED_PAGE + "\n```markdown\n<!-- reference: entry fixture.doors.Gone -->\n```\n"
        self.assertEqual(self.check(page), [])

    # 4. An example per contracted module section.

    def test_a_contracted_module_section_owes_an_example(self):
        page = CONTRACTED_PAGE.replace("```lua\nlocal blocked = fixture.doors.BlockedTeam (door, 2)\n```\n", "")
        self.assertEqual(self.check(page), [
            "docs/reference/doors.md:3: fixture.doors: a contracted module section owes an example, "
            "a `lua` block or a quote"])

    def test_a_quote_is_an_example(self):
        page = CONTRACTED_PAGE.replace(
            "```lua\nlocal blocked = fixture.doors.BlockedTeam (door, 2)\n```\n",
            "<!-- reference: quote lua/fixture/doors.lua -->\n\n```lua\nfunction Open (door) end\n```\n")
        self.assertEqual(self.check(page), [])

    # 5. The new section kinds.

    def test_a_rust_fn_section_compares_the_names_registered_one_by_one(self):
        files = {"native/src/kinds.rs": RUST_KINDS}
        page = ("<!-- reference: rust-fn kinds native/src/kinds.rs -->\n\n"
                "### `kinds.TacticalMonitor (config)`\n\n### `kinds.Gone ()`\n")
        problems = self.check(CONTRACTED_PAGE + page, files=files)
        self.assertEqual(problems, [
            "docs/reference/doors.md: kinds: `CreateWalker` is exported by native/src/kinds.rs but has no entry",
            "docs/reference/doors.md: kinds: `CreateWalkerRefused` is exported by native/src/kinds.rs but has no entry",
            "docs/reference/doors.md: kinds: `Gone` is documented but not in native/src/kinds.rs",
        ])

    def test_a_contracted_rust_fn_section_holds_each_function_and_refusal_to_d4(self):
        files = {"native/src/kinds.rs": RUST_KINDS.replace("    // why it registered no walker\n", "")}
        page = "<!-- reference: rust-fn kinds native/src/kinds.rs -->\n\n<!-- reference: rest kinds -->\n"
        self.assertEqual(self.check(CONTRACTED_PAGE + page, files=files), [
            "native/src/kinds.rs:19: `kinds.CreateWalkerRefused` lacks a description; "
            "reference_tool.py --stub kinds.CreateWalkerRefused prints its block",
        ])

    def test_a_handle_section_lists_its_methods_and_holds_them_to_d4_when_contracted(self):
        files = {"native/src/routes.rs": RUST_HANDLE}
        legacy = "<!-- reference: handle NodeRoutes native/src/routes.rs -->\n\n### `NodeRoutes:Count ()`\n### `NodeRoutes:Route (index)`\n"
        self.assertEqual(self.check(CONTRACTED_PAGE + legacy, files=files), [])
        contracted = "<!-- reference: handle NodeRoutes native/src/routes.rs -->\n\n<!-- reference: rest NodeRoutes -->\n"
        self.assertEqual(self.check(CONTRACTED_PAGE + contracted, files=files), [
            "native/src/routes.rs:17: `NodeRoutes.Route` lacks a description, @param index, a known type for its return (`the`); "
            "reference_tool.py --stub NodeRoutes.Route prints its block",
        ])

    def test_a_port_section_owes_a_field_for_every_name_its_code_lists_and_none_besides(self):
        files = {"lua/fixture/ported.lua": LUA_PORTED}
        sections = ("<!-- reference: module fixture.ported lua/fixture/ported.lua -->\n\n### `HOST`\n\n"
                    "<!-- reference: port fixture.ported.HOST lua/fixture/ported.lua -->\n\n%s\n"
                    "<!-- reference: class fixture.ported.Battery lua/fixture/ported.lua -->\n\n"
                    "### `Battery:Level (now)`\n### `Battery:Spend (amount)`\n")
        legacy = sections % "### `HOST:Movement (ent)`\n### `fixture.ported.HOST.TeamOf (ent)`"
        self.assertEqual(self.check(CONTRACTED_PAGE + legacy, files=files), [])
        contracted = sections % "<!-- reference: rest fixture.ported.HOST -->"
        self.assertEqual(self.check(CONTRACTED_PAGE + contracted, files=files), [
            "lua/fixture/ported.lua:7: `fixture.ported.HOST.Spare` is a ---@field of a method the port does not list",
            "lua/fixture/ported.lua:8: `fixture.ported.HOST.TeamOf` lacks a ---@field; "
            "reference_tool.py --stub fixture.ported.HOST.TeamOf prints its block",
        ])

    def test_a_class_section_holds_each_method_of_its_table_to_d4_when_contracted(self):
        files = {"lua/fixture/ported.lua": LUA_PORTED}
        page = ("<!-- reference: module fixture.ported lua/fixture/ported.lua -->\n\n### `HOST`\n\n"
                "<!-- reference: port fixture.ported.HOST lua/fixture/ported.lua -->\n\n"
                "### `HOST:Movement (ent)`\n### `HOST:TeamOf (ent)`\n\n"
                "<!-- reference: class fixture.ported.Battery lua/fixture/ported.lua -->\n\n"
                "<!-- reference: rest fixture.ported.Battery -->\n")
        self.assertEqual(self.check(CONTRACTED_PAGE + page, files=files), [
            "lua/fixture/ported.lua:19: `fixture.ported.Battery.Spend` lacks a description, @param amount, @return; "
            "reference_tool.py --stub fixture.ported.Battery.Spend prints its block",
        ])

    def test_a_port_or_class_the_file_does_not_declare_is_refused(self):
        files = {"lua/fixture/ported.lua": LUA_PORTED}
        for kind in ("port", "class"):
            page = "<!-- reference: %s fixture.ported.Absent lua/fixture/ported.lua -->\n" % kind
            with self.assertRaises(rc.ReferenceFault):
                rc.check_reference(self.make_tree(CONTRACTED_PAGE + page, files=files))

    # 6. --report.

    def report(self, page, files=None):
        layout = self.make_tree(page, files=files)
        return rc.render_report(rc.measure_reference(layout))

    def test_the_report_lists_every_sections_state_and_the_counts(self):
        files = {"lua/fixture/ported.lua": LUA_PORTED.replace("---@param now number", "---@param now any")}
        page = CONTRACTED_PAGE + (
            "<!-- reference: module fixture.ported lua/fixture/ported.lua -->\n\n### `HOST`\n\n"
            "```lua\nlocal level = battery:Level (now)\nENT:Hop (p)\n```\n")
        report = self.report(page, files).splitlines()
        self.assertIn("docs/reference/doors.md: module fixture.doors: contracted", report)
        self.assertIn("docs/reference/doors.md: module fixture.ported: legacy", report)
        self.assertIn("sections: 1 contracted, 1 legacy", report)
        self.assertIn("functions annotated: 2 of 2", report)
        self.assertIn("parameters typed any: 0", report)
        self.assertIn("method calls in examples whose receiver is not resolved: 1", report)

    def test_the_report_names_a_legacy_rust_first_line_whose_prose_was_read_as_a_return_type(self):
        files = {"native/src/routes.rs": RUST_HANDLE}
        page = CONTRACTED_PAGE + "<!-- reference: handle NodeRoutes native/src/routes.rs -->\n\n### `Count`\n### `Route`\n"
        report = self.report(page, files).splitlines()
        self.assertIn("Rust returns whose type is no known type, prose read as a type: 1", report)
        self.assertIn("  native/src/routes.rs:17: `NodeRoutes.Route` returns `the`", report)

    def test_the_report_switch_prints_the_report_and_exits_zero(self):
        layout = self.make_tree(CONTRACTED_PAGE)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            status = rc.main(["--root", str(layout.root), "--report"])
        self.assertEqual(status, 0)
        self.assertIn("sections: 1 contracted, 0 legacy", output.getvalue())


if __name__ == "__main__":
    unittest.main()
