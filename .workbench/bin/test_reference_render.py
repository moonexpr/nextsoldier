#!/usr/bin/env python3
"""Tests of reference_render.py: an entry rendered from its contract, and a section's rest without its placed entries."""
import shutil
import subprocess
import unittest

import reference_render as rr
from reference_source import Contract, Kind, Parameter, Return

BLOCKED = Contract(
    "fix.doors.BlockedTeam", Kind.FUNCTION, "lua/fix/doors.lua", 20,
    description="The team a door blocks routes for. It reads no entity.",
    arguments=("door", "team"),
    parameters=(
        Parameter("door", "table", "The door, as `{ floor, closed }`.", False),
        Parameter("team", "number|string", "Whose routes; a | in prose is kept.", True),
    ),
    returns=(Return("string", "blocked", "The team it blocks, or `nil`."),),
)
OPEN = Contract("fix.doors.Open", Kind.FUNCTION, "lua/fix/doors.lua", 30, description="Opens it.",
                arguments=("door",), parameters=(Parameter("door", "Entity", "The door.", False),),
                returns=(Return("nil", "", ""),))
SPLIT = Contract("fix.doors.Split", Kind.FUNCTION, "lua/fix/doors.lua", 40, description="Splits it.",
                 arguments=(), returns=(Return("number", "low", "The lower."), Return("number", "high", "")))
TOP = Contract("fix.doors.TS_AT_TOP", Kind.CONSTANT, "lua/fix/doors.lua", 5,
               description="A door's toggle state.", type="number", value="0")
WAIT = Contract("fix.doors.WAIT", Kind.CONSTANT, "lua/fix/doors.lua", 6,
                description="How long it waits | in seconds.", type="number")
HOP = Contract("ENT.Hop", Kind.METHOD, "lua/entities/fix/init.lua", 3, description="Hops.", owner="ENT",
               receiver=True, arguments=("p",), parameters=(Parameter("p", "Vector", "Where.", False),))


class Entry(unittest.TestCase):
    def test_an_entry_is_its_description_parameters_and_returns(self):
        self.assertEqual(rr.render_entry(BLOCKED), (
            "The team a door blocks routes for. It reads no entity.\n"
            "\n"
            "| Parameter | Type | |\n"
            "|---|---|---|\n"
            "| `door` | table | The door, as `{ floor, closed }`. |\n"
            "| `team` | number or string or nil | Whose routes; a \\| in prose is kept. |\n"
            "\n"
            "**Returns** `blocked`, string: The team it blocks, or `nil`.\n"
        ))

    def test_a_function_returning_nil_returns_nothing(self):
        self.assertEqual(rr.render_entry(OPEN), (
            "Opens it.\n\n| Parameter | Type | |\n|---|---|---|\n| `door` | Entity | The door. |\n\n"
            "**Returns** nothing.\n"))

    def test_several_returns_are_a_list_and_no_parameters_no_table(self):
        self.assertEqual(rr.render_entry(SPLIT), (
            "Splits it.\n\n**Returns**\n\n- `low`, number: The lower.\n- `high`, number\n"))

    def test_parameters_none_describes_are_a_table_of_names_and_types(self):
        team = Contract("fix.Host.TeamOf", Kind.METHOD, "lua/fix/host.lua", 4, description="The team `ent` fights for.",
                        owner="fix.Host", receiver=True, arguments=("ent",),
                        parameters=(Parameter("ent", "Entity", "", False),), returns=(Return("number", "team", ""),))
        self.assertEqual(rr.render_entry(team), (
            "The team `ent` fights for.\n\n| Parameter | Type |\n|---|---|\n| `ent` | Entity |\n\n"
            "**Returns** `team`, number\n"))

    def test_a_return_shows_its_alternatives_as_a_parameter_does(self):
        clearance = Contract("fix.Host.PathClearance", Kind.METHOD, "lua/fix/host.lua", 4, description="Its clearance.",
                             owner="fix.Host", receiver=True, arguments=(), returns=(Return("userdata|nil", "clearance", ""),))
        self.assertEqual(rr.render_entry(clearance), "Its clearance.\n\n**Returns** `clearance`, userdata or nil\n")

    def test_a_contract_with_no_annotation_renders_nothing(self):
        self.assertEqual(rr.render_entry(Contract("fix.doors.Bare", Kind.FUNCTION, "f", 1, arguments=())), "")

    def test_a_type_bracket_keeps_its_bar_escaped(self):
        self.assertEqual(rr.render_type("fun(a: x|y): z|nil"), "fun(a: x\\|y): z or nil")


class Rest(unittest.TestCase):
    def test_the_rest_omits_the_placed_entries_and_tables_the_constants(self):
        text = rr.render_rest((BLOCKED, TOP, OPEN, WAIT, SPLIT), frozenset({"fix.doors.Open"}), 3, "fix.doors")
        self.assertNotIn("Open", text)
        self.assertEqual(text, (
            "### `fix.doors.BlockedTeam (door, team)`\n\n" + rr.render_entry(BLOCKED) + "\n"
            "### `fix.doors.Split ()`\n\n" + rr.render_entry(SPLIT) + "\n"
            "| Name | Value | What |\n"
            "|---|---|---|\n"
            "| `TS_AT_TOP` | `0` | A door's toggle state. |\n"
            "| `WAIT` | | How long it waits \\| in seconds. |\n"
        ))

    def test_a_method_is_headed_with_its_receiver(self):
        self.assertTrue(rr.render_rest((HOP,), frozenset(), 2, "ENT").startswith("## `ENT:Hop (p)`\n\n"))

    def test_nothing_left_renders_nothing(self):
        self.assertEqual(rr.render_rest((OPEN,), frozenset({"fix.doors.Open"}), 3, "fix.doors"), "")

    def test_a_run_on_one_line_keeps_the_order_it_is_written_in(self):
        bottom = Contract("fix.doors.TS_AT_BOTTOM", Kind.CONSTANT, "lua/fix/doors.lua", 5, type="number", value="1")
        text = rr.render_rest((TOP, bottom), frozenset(), 3, "fix.doors")
        self.assertLess(text.index("TS_AT_TOP"), text.index("TS_AT_BOTTOM"))

    def test_the_same_input_gives_the_same_text(self):
        contracts = (SPLIT, WAIT, BLOCKED, TOP, OPEN)
        first = rr.render_rest(contracts, frozenset({"fix.doors.Open"}), 3, "fix.doors")
        self.assertEqual(first, rr.render_rest(contracts, frozenset({"fix.doors.Open"}), 3, "fix.doors"))
        self.assertEqual(first, rr.render_rest(contracts[::-1], frozenset({"fix.doors.Open"}), 3, "fix.doors"))


class Lacking(unittest.TestCase):
    """What a `lacks` marker becomes: the members another class has, by name, a method with its receiver."""

    def test_the_members_are_one_sentence_a_method_named_with_its_receiver(self):
        kind = Contract("ENT.Type", Kind.FIELD, "lua/entities/fix/shared.lua", 1, owner="ENT")
        self.assertEqual(rr.render_lacking((HOP, kind)), "`ENT:Hop`, `ENT.Type`.\n")

    def test_one_member_and_none(self):
        self.assertEqual(rr.render_lacking((HOP,)), "`ENT:Hop`.\n")
        self.assertEqual(rr.render_lacking(()), "")


FOLLOW = Contract("loco.FollowPath", Kind.METHOD, "lua/entities/fix/sv_locomotion.lua", 9, description="Follows a path.",
                  owner="LocoMeta", receiver=True, arguments=("goal", "how?"),
                  parameters=(Parameter("goal", "Vector", "Where.", False),))
LAY = Contract("navmesh.LaySprintJump", Kind.FUNCTION, "lua/fix/navmesh.lua", 4, description="Lays one.",
               owner="navmesh", arguments=("jump",), parameters=(Parameter("jump", "table", "The jump.", False),))
LANDING = Contract("CNavArea.GetLandingNear", Kind.METHOD, "lua/fix/nav_area.lua", 7, description="Where to land.",
                   owner="CNavArea", receiver=True, arguments=("point",),
                   parameters=(Parameter("point", "Vector", "Near what.", False),))
ADD = Contract("fix_add", Kind.CONSTANT, "lua/fix/world.lua", 3, description="Adds one.", type="string")
PROBE = Contract("fix.engine.Probe", Kind.FUNCTION, "native/src/binding.rs", 12, description="Probes it.",
                 arguments=("bot", '"OnSound" | "OnWeaponFired"', "{ faction, ... } | nil", "end", "..."))


class Meta(unittest.TestCase):
    """The meta of each kind of section: a module's tables, an entity's in entities.lua, a GMod class or
    library a library extends left GMod's, and the console, which holds no Lua name, left out."""

    def test_a_module_declares_its_tables_in_its_roots_file(self):
        files = rr.render_meta([rr.MetaSection("module", "fix.doors", "", (OPEN,), library="fix")])
        self.assertEqual(list(files), ["fix.lua"])
        self.assertIn("fix = {}\nfix.doors = {}\n", files["fix.lua"])

    def test_an_entitys_methods_are_entities_lua(self):
        files = rr.render_meta([rr.MetaSection("methods", "ENT", "", (HOP,), library="fix")])
        self.assertEqual(list(files), ["entities.lua"])
        self.assertIn("ENT = {}\n", files["entities.lua"])
        self.assertIn("function ENT:Hop (p) end\n", files["entities.lua"])

    def test_a_metatable_extended_is_its_gmod_class_in_its_librarys_file(self):
        files = rr.render_meta([rr.MetaSection("methods", "loco", "", (FOLLOW,), extends="CLuaLocomotion",
                                               library="fix")])
        self.assertEqual(list(files), ["fix.lua"])
        meta = files["fix.lua"]
        self.assertIn("do\n\t---@class CLuaLocomotion\n\tlocal loco = {}\n", meta)
        self.assertIn("\tfunction loco:FollowPath (goal, how) end\n", meta)
        self.assertNotIn("\nloco = {}", meta)
        self.assertNotIn("CLuaLocomotion = {}", meta)

    def test_a_gmod_library_extended_keeps_gmods_table(self):
        files = rr.render_meta([rr.MetaSection("module", "fix.doors", "", (OPEN,), library="fix"),
                                rr.MetaSection("methods", "navmesh", "", (LAY,), library="fix")])
        meta = files["fix.lua"]
        self.assertIn("function navmesh.LaySprintJump (jump) end\n", meta)
        self.assertNotIn("navmesh = {}", meta)
        self.assertIn("fix = {}\n", meta)

    def test_a_gmod_class_extended_by_its_own_name_is_that_class(self):
        meta = rr.render_meta([rr.MetaSection("methods", "CNavArea", "", (LANDING,), extends="CNavArea",
                                              library="fix")])["fix.lua"]
        self.assertIn("\t---@class CNavArea\n\tlocal CNavArea = {}\n", meta)
        self.assertNotIn("\nCNavArea = {}", meta)

    def test_an_argument_written_as_no_lua_name_is_declared_by_its_place_and_described_as_written(self):
        meta = rr.render_meta([rr.MetaSection("rust", "fix.engine", "", (PROBE,), library="fix")])["fix.lua"]
        self.assertIn("---@param bot any\n"
                      '---@param arg2 any "OnSound" | "OnWeaponFired"\n'
                      "---@param arg3 any { faction, ... } | nil\n"
                      "---@param arg4 any end\n"
                      "---@param ... any\n", meta)
        self.assertIn("function fix.engine.Probe (bot, arg2, arg3, arg4, ...) end\n", meta)

    def test_the_console_holds_no_lua_name_and_writes_nothing(self):
        self.assertEqual(rr.render_meta([rr.MetaSection("console", "console", "", (ADD,), library="fix")]), {})


DOOR = Contract("fix.doors.Door", Kind.FUNCTION, "lua/fix/doors.lua", 50, description="A door.",
                arguments=("name", "spec?"),
                parameters=(Parameter("name", "string", "", False), Parameter("spec", "table", "", True)),
                returns=(Return("fix.doors.DoorClass", "door", ""),))
SHUT = Contract("fix.doors.DoorClass.Shut", Kind.METHOD, "lua/fix/doors.lua", 60, description="Shuts it.",
                owner="DoorClass", receiver=True, arguments=("now", "how"),
                parameters=(Parameter("now", "number|nil", "", False), Parameter("how", "any", "", False)),
                returns=(Return("boolean", "", ""),))


class Witness(unittest.TestCase):
    """The calls of the contracted sections as jaycemod's type witness loads them: each parameter's
    and return's tag as the values of Lua's type () it admits."""

    def test_a_tag_admits_the_lua_types_its_alternatives_are(self):
        self.assertEqual(rr.list_lua_types("number|nil"), ("nil", "number"))
        self.assertEqual(rr.list_lua_types("string", optional=True), ("nil", "string"))
        self.assertEqual(rr.list_lua_types("integer"), ("number",))
        self.assertEqual(rr.list_lua_types("Entity|Vector|table"), ("table", "userdata"))
        self.assertEqual(rr.list_lua_types("fix.doors.DoorClass"), ("table", "userdata"))
        self.assertEqual(rr.list_lua_types("fun(self, ent: Entity): table"), ("function",))
        self.assertEqual(rr.list_lua_types("string[]|table<string, number>|{ x: number }"), ("table",))
        self.assertEqual(rr.list_lua_types('"OnSound"|"OnWeaponFired"|true|3'), ("boolean", "number", "string"))
        self.assertEqual(rr.list_lua_types("(string|number)?"), ("nil", "number", "string"))

    def test_any_admits_every_value(self):
        self.assertIsNone(rr.list_lua_types("any"))
        self.assertIsNone(rr.list_lua_types("number|any"))

    def test_a_modules_functions_are_named_by_their_global_path(self):
        text = rr.render_witness([rr.MetaSection("module", "fix.doors", "", (BLOCKED, TOP, OPEN), library="fix")])
        self.assertIn('name = "fix.doors.BlockedTeam", place = "lua/fix/doors.lua:20", receiver = false,', text)
        self.assertIn('{ name = "door", at = 1, types = { "table" } }', text)
        self.assertIn('{ name = "team", at = 2, types = { "nil", "number", "string" } }', text)
        self.assertIn('returns = { { types = { "string" } } }', text)
        self.assertNotIn("TS_AT_TOP", text)

    def test_a_classs_methods_are_under_its_name_and_a_return_naming_it_says_so(self):
        text = rr.render_witness([rr.MetaSection("module", "fix.doors", "", (DOOR,), library="fix"),
                                  rr.MetaSection("class", "fix.doors.DoorClass", "", (SHUT,), library="fix")])
        self.assertIn('returns = { { types = { "table", "userdata" }, class = "fix.doors.DoorClass" } }', text)
        self.assertIn('["fix.doors.DoorClass"] =', text)
        self.assertIn('name = "Shut", place = "lua/fix/doors.lua:60", receiver = true,', text)
        self.assertIn('{ name = "how", at = 2 }', text)

    def test_a_vararg_may_be_left_out(self):
        say = Contract("fix.doors.Say", Kind.FUNCTION, "lua/fix/doors.lua", 70, description="Says it.",
                       arguments=("call", "..."),
                       parameters=(Parameter("call", "string", "", False), Parameter("...", "string", "", False)),
                       returns=(Return("nil", "", ""),))
        text = rr.render_witness([rr.MetaSection("module", "fix.doors", "", (say,), library="fix")])
        self.assertIn('{ name = "...", at = 2, types = { "nil", "string" } }', text)

    def test_the_console_and_values_give_no_call(self):
        text = rr.render_witness([rr.MetaSection("console", "console", "", (ADD,), library="fix")])
        self.assertNotIn("fix_add", text)

    def test_the_witness_parses_under_luajit_and_is_the_same_each_time(self):
        sections = [rr.MetaSection("module", "fix.doors", "", (BLOCKED, DOOR), library="fix"),
                    rr.MetaSection("class", "fix.doors.DoorClass", "", (SHUT,), library="fix")]
        text = rr.render_witness(sections)
        self.assertEqual(text, rr.render_witness(sections))
        luajit = shutil.which("luajit")
        self.assertIsNotNone(luajit, "LuaJIT is not on the path (apt-get install luajit)")
        loaded = subprocess.run(
            [luajit, "-e", "local w = assert (loadstring (io.read ('*a'))) () "
                           "print (#w.functions, #w.classes ['fix.doors.DoorClass'])"],
            input=text, capture_output=True, text=True)
        self.assertEqual(loaded.returncode, 0, loaded.stderr)
        self.assertEqual(loaded.stdout.split(), ["2", "1"])


if __name__ == "__main__":
    unittest.main()
