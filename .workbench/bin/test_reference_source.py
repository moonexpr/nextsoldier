#!/usr/bin/env python3
"""Tests of reference_source.py: each kind of the annotation grammar read into a Contract, each malformed tag refused."""
import tempfile
import unittest
from dataclasses import FrozenInstanceError
from pathlib import Path

import reference_source as rs
from reference_source import Kind, Parameter, Return, Visibility

LUA_DOORS = '''\
-- A fixture module.
local Port = core.port
Stray = 1
module ("fixture.doors")

--- Whether a door's brush is a floor. It reads no entity.
---@param size table The brush's extents, as `{ x, y, z }`.
---@param slack? number How far off flat it may be,
--- in units.
---@return boolean floor True for a brush flat and wide enough to walk on.
-- CBaseDoor::Blocked reads the same extents.
function IsFloor (size, slack)
	return true
end

--- Opens it.
---@param door Entity The door.
---@return nil
function Open (door) end

-- A note of the implementation, which is no contract.
function Legacy (a, ...) end

-------------------------------------------------------------------------------
function Divided () end

--- A door's toggle state, as `CBaseToggle` keeps it.
TS_AT_TOP, TS_AT_BOTTOM = 0, 1
TS_GOING_UP = 2
NAME = "door"

OPEN = true

--- How long a door waits, in seconds.
---@type number
WAIT = 2 * TICK

Bare = { 1, 2 }
_Hidden = 3

--- What a door needs of the mode hosting it.
---@class fixture.doors.HOST
---@field Movement fun(self, ent: Entity, fast?: boolean): table The movement measures of a body.
---@field TeamOf fun(self, ent: Entity): number
HOST = Port.New ("Door host", { "Movement", "TeamOf", "SolidMask" })

METHODS =
{
	"Aim", -- a note
	"Scope"
}
WIDE = Port.New ("Wide port",
	METHODS)

--- A store of charge spent by effort and recovered by rest.
---@class fixture.doors.Battery
---@field capacity number The most it holds.
local Battery = {}

--- The charge it holds now.
---@param now number The time, in seconds.
---@return number level
function Battery:Level (now)
	local t = {}
	function t:Inner () end
	return 1
end

Battery.FULL = 1

--- A new battery.
---@param capacity number The most it holds.
---@return fixture.doors.Battery battery
function NewBattery (capacity) end

--- Stands by a door until it opens. Answers `ShouldHurry` and `OnStuck`.
---@class fixture.doors.WaitForDoor : Action
WaitForDoor = Action.Extend ("WaitForDoor", "Legs")
Plain = Action.Extend ("Plain")

function WaitForDoor:Update (me) end
'''

LUA_ENTITY = '''\
--- A NextBot on the binary's engine.
---@class base_fixture : base_nextbot

ENT.Base = "base_nextbot"

--- The action its behaviour begins with.
ENT.Behavior = "NextBot2"

--- Commands a jump to a point.
---@param p Vector Where it lands.
---@return boolean hopped Whether it left the ground.
function ENT:Hop (p)
end

function ENT:_Private () end
'''

LUA_BOT = '''\
--- Commands a jump to a point.
---@param me Player The bot player.
---@param p Vector Where it lands.
---@return boolean hopped
function BOT:Hop (me, p) end
'''

LUA_CONSOLE = '''\
local PATH_BUDGET = CreateConVar ("nb2_budget_ms", tostring (BUDGET * 1000), FCVAR_ARCHIVE,
	"What the searches may spend together in one tick, in ms (0: no limit)",
	0, 1000)
local LINKS = CreateConVar("nb2_links", "400", { FCVAR_ARCHIVE }, "The most links a search prices", 0)
local SMOOTH = CreateClientConVar("nb2_smooth", "1", true, false,
	"Draw bots moving every frame, " .. "a little behind")
CreateConVar ("nb2_quiet", "0")
concommand.Add ("nb2_reload", function (ply)
	if not Admin (ply) then return end
	Tell (ply, "reloaded (all)")
end, nil, "Read the rules again")
concommand.Add ("nb2_print", function (ply) end)
concommand.Add (name, f)
local COMMANDS = {}

--- Adds a walker to the game.
function COMMANDS.nb2_walker_add (ply, args, tell)
end

COMMANDS.nb2_select = function (self, ply) end
'''

RUST_BINDING = '''\
const OTHER: &[(&CStr, CFunction)] = &[
    (c"Nope", nope),
];

const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"SetupLook", look_config),
    (c"SetManualUpdate", pace),
    (
        c"OverrideComponent",
        crate::nb_player::override_bind::override_component,
    ),
    #[cfg(feature = "probe")]
    (c"Bare", bare),
];

/// engine.SetupLook(bot, config[, now]): where a bot's head turns.
/// It keeps the config until the next call.
/// @param bot NextBot The bot.
/// @param config table The sources and rates,
/// as the look model reads them.
/// @param now? number The time, in seconds.
/// @return boolean ok Whether the bot has a body.
#[inline]
pub(crate) unsafe extern "C-unwind" fn look_config(l: L) -> c_int {
    0
}

/// engine.SetManualUpdate(soldier): its main tree runs when engine.Update says.
pub(crate) unsafe extern "C-unwind" fn pace(l: L) -> c_int {
    0
}

/// engine.Query(bot, name, ...) -> any The first answer from the innermost action out.
unsafe extern "C-unwind" fn query(l: L) -> c_int {
    0
}

/// Reads a config off the stack, which is no Lua call.
fn config_at(l: L) -> Config {
}

unsafe extern "C-unwind" fn bare(l: L) -> c_int {
    0
}

body_value!(
    body_activity,
    BODY_ACTIVITY,
    i32,
    push_int,
    "body:GetActivity() -> number"
);
'''

RUST_OVERRIDE = '''\
/// engine.OverrideComponent(ply, kind) -> table
/// @param ply Player The bot player.
/// @param kind string Which of its components.
pub(crate) unsafe extern "C-unwind" fn override_component(l: L) -> c_int {
    0
}
'''


def read_doors():
    return rs.read_lua_source("lua/fixture/doors.lua", LUA_DOORS)


class ModuleFunctionTest(unittest.TestCase):
    def test_a_function_is_read_with_its_description_parameters_and_returns(self):
        source = read_doors()
        self.assertEqual(source.module, "fixture.doors")
        floor = source.find_contract("IsFloor")
        self.assertEqual(floor.kind, Kind.FUNCTION)
        self.assertEqual(floor.description, "Whether a door's brush is a floor. It reads no entity.")
        self.assertEqual(floor.summary, "Whether a door's brush is a floor.")
        self.assertEqual(floor.signature, "IsFloor (size, slack)")
        self.assertEqual(floor.arguments, ("size", "slack"))
        self.assertEqual(floor.parameters, (
            Parameter("size", "table", "The brush's extents, as `{ x, y, z }`.", False),
            Parameter("slack", "number", "How far off flat it may be, in units.", True),
        ))
        self.assertEqual(floor.returns, (Return("boolean", "floor", "True for a brush flat and wide enough to walk on."),))
        self.assertEqual((floor.file, floor.line), ("lua/fixture/doors.lua", 12))
        self.assertEqual(floor.visibility, Visibility.PUBLIC)

    def test_a_return_of_nil_is_a_return(self):
        self.assertEqual(read_doors().find_contract("Open").returns, (Return("nil", "", ""),))

    def test_a_plain_comment_is_no_contract(self):
        source = read_doors()
        legacy = source.find_contract("Legacy")
        self.assertEqual((legacy.description, legacy.parameters, legacy.returns), ("", (), ()))
        self.assertEqual(legacy.arguments, ("a", "..."))
        self.assertEqual(source.find_contract("Divided").description, "")

    def test_what_precedes_the_module_line_is_no_export(self):
        self.assertIsNone(read_doors().find_contract("Stray"))

    def test_a_contract_is_immutable(self):
        with self.assertRaises(FrozenInstanceError):
            read_doors().find_contract("IsFloor").name = "Other"


class ConstantTest(unittest.TestCase):
    def test_a_run_shares_one_description_and_each_has_its_own_value(self):
        source = read_doors()
        read = [(c.name, c.kind, c.value, c.type, c.description) for c in map(source.find_contract, ("TS_AT_TOP", "TS_AT_BOTTOM", "TS_GOING_UP", "NAME"))]
        shared = "A door's toggle state, as `CBaseToggle` keeps it."
        self.assertEqual(read, [
            ("TS_AT_TOP", Kind.CONSTANT, "0", "number", shared),
            ("TS_AT_BOTTOM", Kind.CONSTANT, "1", "number", shared),
            ("TS_GOING_UP", Kind.CONSTANT, "2", "number", shared),
            ("NAME", Kind.CONSTANT, '"door"', "string", shared),
        ])

    def test_a_run_ends_at_a_blank_line(self):
        opened = read_doors().find_contract("OPEN")
        self.assertEqual((opened.description, opened.value, opened.type), ("", "true", "boolean"))

    def test_an_expression_has_no_value_and_takes_its_type_from_the_tag(self):
        wait = read_doors().find_contract("WAIT")
        self.assertEqual((wait.value, wait.type, wait.description), (None, "number", "How long a door waits, in seconds."))
        bare = read_doors().find_contract("Bare")
        self.assertEqual((bare.value, bare.type), (None, ""))

    def test_an_underscored_name_is_private(self):
        self.assertEqual(read_doors().find_contract("_Hidden").visibility, Visibility.PRIVATE)


class EntityTest(unittest.TestCase):
    def test_methods_and_fields_of_ent_with_self_implied(self):
        source = rs.read_lua_source("lua/entities/base_fixture/shared.lua", LUA_ENTITY)
        self.assertEqual(source.module, "")
        hop = source.find_contract("ENT.Hop")
        self.assertEqual((hop.kind, hop.owner, hop.receiver, hop.signature), (Kind.METHOD, "ENT", True, "ENT:Hop (p)"))
        self.assertEqual(hop.arguments, ("p",))
        self.assertEqual(hop.parameters, (Parameter("p", "Vector", "Where it lands.", False),))
        self.assertEqual(hop.returns, (Return("boolean", "hopped", "Whether it left the ground."),))
        behavior = source.find_contract("ENT.Behavior")
        self.assertEqual((behavior.kind, behavior.owner, behavior.value, behavior.type, behavior.description),
                         (Kind.FIELD, "ENT", '"NextBot2"', "string", "The action its behaviour begins with."))
        self.assertEqual([c.name for c in source.list_members("ENT")], ["ENT.Base", "ENT.Behavior", "ENT.Hop", "ENT._Private"])
        self.assertEqual(source.find_contract("ENT._Private").visibility, Visibility.PRIVATE)

    def test_the_class_is_declared_once_standing_alone(self):
        source = rs.read_lua_source("lua/entities/base_fixture/shared.lua", LUA_ENTITY)
        declared = source.find_class("base_fixture")
        self.assertEqual((declared.kind, declared.parent, declared.table, declared.description, declared.line),
                         (Kind.CLASS, "base_nextbot", "", "A NextBot on the binary's engine.", 2))
        self.assertEqual(source.find_contract("ENT.Base").description, "")


class BotTest(unittest.TestCase):
    def test_a_bot_method_names_me_first(self):
        hop = rs.read_lua_source("lua/nextbots/fixture.lua", LUA_BOT).find_contract("BOT.Hop")
        self.assertEqual((hop.kind, hop.owner, hop.arguments), (Kind.METHOD, "BOT", ("me", "p")))
        self.assertEqual(hop.parameters[0], Parameter("me", "Player", "The bot player.", False))
        self.assertEqual([p.name for p in hop.parameters], ["me", "p"])


class PortTest(unittest.TestCase):
    def test_a_port_has_the_names_its_code_lists_and_a_field_for_each_tag(self):
        source = read_doors()
        port = source.find_class("fixture.doors.HOST")
        self.assertEqual((port.kind, port.table, port.line), (Kind.PORT, "HOST", 45))
        self.assertEqual(port.description, "What a door needs of the mode hosting it.")
        self.assertEqual(port.listed, ("Movement", "TeamOf", "SolidMask"))
        self.assertEqual([field.name for field in port.fields], ["Movement", "TeamOf"])
        movement = port.fields[0]
        self.assertEqual((movement.kind, movement.owner, movement.receiver, movement.line), (Kind.METHOD, "fixture.doors.HOST", True, 43))
        self.assertEqual(movement.arguments, ("ent", "fast"))
        self.assertEqual(movement.parameters, (Parameter("ent", "Entity", "", False), Parameter("fast", "boolean", "", True)))
        self.assertEqual(movement.returns, (Return("table", "", ""),))
        self.assertEqual(movement.description, "The movement measures of a body.")
        self.assertEqual(source.find_contract("HOST").description, "What a door needs of the mode hosting it.")

    def test_a_port_without_a_class_is_still_a_port_and_its_list_may_be_a_table_of_the_file(self):
        port = read_doors().find_class("WIDE")
        self.assertEqual((port.kind, port.description, port.fields, port.listed), (Kind.PORT, "", (), ("Aim", "Scope")))


class ReturnedObjectTest(unittest.TestCase):
    def test_a_class_above_a_table_with_its_methods(self):
        source = read_doors()
        battery = source.find_class("fixture.doors.Battery")
        self.assertEqual((battery.kind, battery.table, battery.listed), (Kind.CLASS, "Battery", None))
        self.assertEqual(battery.description, "A store of charge spent by effort and recovered by rest.")
        capacity = battery.fields[0]
        self.assertEqual((capacity.name, capacity.kind, capacity.type, capacity.description), ("capacity", Kind.FIELD, "number", "The most it holds."))
        self.assertEqual([c.name for c in source.list_members("Battery")], ["Battery.Level", "Battery.FULL"])
        level = source.find_contract("Battery.Level")
        self.assertEqual((level.kind, level.description, level.receiver), (Kind.METHOD, "The charge it holds now.", True))
        self.assertEqual(level.parameters, (Parameter("now", "number", "The time, in seconds.", False),))
        self.assertEqual(level.returns, (Return("number", "level", ""),))

    def test_the_export_returning_it_names_the_class(self):
        self.assertEqual(read_doors().find_contract("NewBattery").returns[0].type, "fixture.doors.Battery")

    def test_a_definition_inside_another_body_is_nested(self):
        inner = read_doors().find_contract("t.Inner")
        self.assertEqual((inner.visibility, inner.owner), (Visibility.NESTED, "t"))


class ActionTest(unittest.TestCase):
    def test_an_action_is_one_class_at_its_extend_line(self):
        source = read_doors()
        action = source.find_class("fixture.doors.WaitForDoor")
        self.assertEqual((action.kind, action.table, action.registered, action.base, action.parent),
                         (Kind.ACTION, "WaitForDoor", "WaitForDoor", "Legs", "Action"))
        self.assertEqual(action.description, "Stands by a door until it opens. Answers `ShouldHurry` and `OnStuck`.")
        self.assertEqual(action.summary, "Stands by a door until it opens.")
        self.assertEqual(source.find_contract("WaitForDoor").description, action.description)

    def test_an_action_without_a_class_is_named_as_it_is_registered(self):
        plain = read_doors().find_class("Plain")
        self.assertEqual((plain.kind, plain.registered, plain.base, plain.description), (Kind.ACTION, "Plain", "", ""))


class RustTest(unittest.TestCase):
    def test_a_function_whose_first_line_is_the_lua_call(self):
        look = rs.read_rust_source("native/src/engine/binding.rs", RUST_BINDING).find_function("look_config")
        self.assertEqual((look.kind, look.name, look.owner, look.receiver), (Kind.FUNCTION, "engine.SetupLook", "engine", False))
        self.assertEqual(look.signature, "engine.SetupLook(bot, config[, now])")
        self.assertEqual(look.arguments, ("bot", "config", "now?"))
        self.assertEqual(look.description, "where a bot's head turns. It keeps the config until the next call.")
        self.assertEqual(look.parameters, (
            Parameter("bot", "NextBot", "The bot.", False),
            Parameter("config", "table", "The sources and rates, as the look model reads them.", False),
            Parameter("now", "number", "The time, in seconds.", True),
        ))
        self.assertEqual(look.returns, (Return("boolean", "ok", "Whether the bot has a body."),))
        self.assertEqual((look.file, look.line), ("native/src/engine/binding.rs", 24))

    def test_a_first_line_may_give_the_return(self):
        query = rs.read_rust_source("b.rs", RUST_BINDING).find_function("query")
        self.assertEqual(query.arguments, ("bot", "name", "..."))
        self.assertEqual(query.returns, (Return("any", "", "The first answer from the innermost action out."),))
        self.assertEqual(query.description, "")

    def test_a_first_line_may_give_the_return_and_then_its_prose(self):
        text = '/// engine.Count(bots[, fn(bot, at)]) -> number: how many it holds.\nfn count(l: L) -> c_int {\n}\n'
        count = rs.read_rust_source("b.rs", text).find_function("count")
        self.assertEqual((count.arguments, count.returns, count.description),
                         (("bots", "fn(bot, at)?"), (Return("number", "", ""),), "how many it holds."))

    def test_a_first_line_gives_each_return_after_a_comma(self):
        text = "/// engine.GroupPush(bot) -> x, y: which way its group pushes it.\nfn push(l: L) -> c_int {\n}\n"
        push = rs.read_rust_source("b.rs", text).find_function("push")
        self.assertEqual((push.returns, push.description),
                         ((Return("x", "", ""), Return("y", "", "")), "which way its group pushes it."))

    def test_a_first_line_whose_last_return_is_said_without_a_colon(self):
        text = "/// clearance:Area(area) -> fits, measured as the hull stands\nfn area(l: L) -> c_int {\n}\n"
        area = rs.read_rust_source("b.rs", text).find_function("area")
        self.assertEqual(area.returns, (Return("fits", "", ""), Return("measured", "", "as the hull stands")))

    def test_a_first_line_whose_brackets_are_open_goes_on_at_the_next(self):
        text = ("/// engine.VInputsReport(ply) -> { following (whether a path is followed), updates (how often\n"
                "/// its follower ran) }: what a dispatched bot did.\n"
                "/// It answers nil for a bot not dispatched.\n"
                "/// @param ply Player The bot player.\n"
                "fn report(l: L) -> c_int {\n}\n")
        report = rs.read_rust_source("b.rs", text).find_function("report")
        self.assertEqual(report.signature, "engine.VInputsReport(ply)")
        self.assertEqual(report.returns, (
            Return("{ following (whether a path is followed), updates (how often its follower ran) }", "", ""),))
        self.assertEqual(report.description, "what a dispatched bot did. It answers nil for a bot not dispatched.")
        self.assertEqual(report.parameters, (Parameter("ply", "Player", "The bot player.", False),))

    def test_a_call_whose_arguments_are_open_goes_on_at_the_next(self):
        text = "/// engine.Trace(from, to [, ignore\n/// [, mask]]) -> number: the fraction.\nfn trace(l: L) -> c_int {\n}\n"
        trace = rs.read_rust_source("b.rs", text).find_function("trace")
        self.assertEqual((trace.arguments, trace.returns), (("from", "to", "ignore?", "mask?"), (Return("number", "", ""),)))

    def test_a_field_whose_function_type_takes_a_function(self):
        text = "---@class fixture.Each\n---@field Each fun(self, visit: fun(item: any): boolean, from?: number): number, boolean Walks it.\n"
        each = rs.read_lua_source("each.lua", text).find_class("fixture.Each").fields[0]
        self.assertEqual(each.parameters, (Parameter("visit", "fun(item: any): boolean", "", False), Parameter("from", "number", "", True)))
        self.assertEqual((each.returns, each.description), ((Return("number", "", ""), Return("boolean", "", "")), "Walks it."))

    def test_a_field_whose_function_type_names_its_returns(self):
        text = "---@class fixture.Host\n---@field Movement fun(self): stepHeight: number, jumpHeight: number|nil How it steps.\n"
        movement = rs.read_lua_source("host.lua", text).find_class("fixture.Host").fields[0]
        self.assertEqual(movement.returns, (Return("number", "stepHeight", ""), Return("number|nil", "jumpHeight", "")))
        self.assertEqual((movement.type, movement.description),
                         ("fun(self): stepHeight: number, jumpHeight: number|nil", "How it steps."))

    def test_a_doc_that_begins_with_no_call_has_no_arguments(self):
        config = rs.read_rust_source("b.rs", RUST_BINDING).find_function("config_at")
        self.assertEqual((config.name, config.arguments, config.description), ("config_at", None, "Reads a config off the stack, which is no Lua call."))

    def test_a_function_without_a_doc_is_absent(self):
        self.assertIsNone(rs.read_rust_source("b.rs", RUST_BINDING).find_function("bare"))

    def test_a_macro_doc_string_is_the_first_line(self):
        activity = rs.read_rust_source("b.rs", RUST_BINDING).find_function("body_activity")
        self.assertEqual((activity.kind, activity.name, activity.owner, activity.receiver), (Kind.METHOD, "body.GetActivity", "body", True))
        self.assertEqual((activity.arguments, activity.returns, activity.line), ((), (Return("number", "", ""),), 46))

    def test_a_doc_block_inside_a_macro_before_its_first_argument_is_its_functions(self):
        text = ("forward!(\n    /// intention:Insert(action[, me])\n    ///\n    /// Runs it.\n    ///\n"
                "    /// @param action table The action.\n    /// @param me any Its hooks' first argument.\n"
                "    /// @return nil\n    intention_insert,\n    engine::insert\n);\nforward!(intention_end, engine::end);\n")
        source = rs.read_rust_source("b.rs", text)
        insert = source.find_function("intention_insert")
        self.assertEqual((insert.name, insert.receiver, insert.arguments, insert.description, insert.line),
                         ("intention.Insert", True, ("action", "me?"), "Runs it.", 1))
        self.assertEqual([p.name for p in insert.parameters], ["action", "me"])
        self.assertIsNone(source.find_function("intention_end"))

    def test_a_table_is_its_registrations_in_order(self):
        registrations = rs.read_rust_registrations("b.rs", RUST_BINDING, "FUNCTIONS")
        self.assertEqual([(r.name, r.symbol, r.line) for r in registrations], [
            ("SetupLook", "look_config", 6), ("SetManualUpdate", "pace", 7), ("OverrideComponent", "crate::nb_player::override_bind::override_component", 9), ("Bare", "bare", 13),
        ])

    def test_a_tables_row_keeps_the_cfg_it_is_registered_under(self):
        text = ('const FUNCTIONS: &[(&CStr, CFunction)] = &[\n    (c"SetupLook", look),\n    #[cfg(feature = "probe")]\n'
                '    (c"Probe", probe),\n    #[cfg(feature = "probe")]\n    (\n        c"ProbeMore",\n'
                '        crate::debug::more,\n    ),\n    (c"After", after),\n];\n')
        registrations = rs.read_rust_registrations("b.rs", text, "FUNCTIONS")
        self.assertEqual([(r.name, r.condition) for r in registrations], [
            ("SetupLook", ""), ("Probe", 'feature = "probe"'), ("ProbeMore", 'feature = "probe"'), ("After", "")])
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        (root / "native/src").mkdir(parents=True)
        (root / "native/src/b.rs").write_text(text)
        (root / "native/src/debug.rs").write_text("fn more() {}\n")
        contracts = rs.read_rust_table(root, "native/src/b.rs", "FUNCTIONS")
        self.assertEqual([c.condition for c in contracts], ["", 'feature = "probe"', 'feature = "probe"', ""])

    def test_a_missing_table_is_refused(self):
        with self.assertRaises(rs.ReferenceFault):
            rs.read_rust_registrations("b.rs", RUST_BINDING, "ABSENT")

    def test_a_table_is_joined_to_its_functions_across_the_crate(self):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        (root / "native/src/engine").mkdir(parents=True)
        (root / "native/src/nb_player").mkdir(parents=True)
        (root / "native/src/engine/binding.rs").write_text(RUST_BINDING)
        (root / "native/src/nb_player/override_bind.rs").write_text(RUST_OVERRIDE)
        contracts = rs.read_rust_table(root, "native/src/engine/binding.rs", "FUNCTIONS")
        self.assertEqual([c.name for c in contracts], ["SetupLook", "SetManualUpdate", "OverrideComponent", "Bare"])
        look, pace, overriding, bare = contracts
        self.assertEqual((look.owner, look.arguments, look.line), ("engine", ("bot", "config", "now?"), 24))
        self.assertEqual(pace.description, "its main tree runs when engine.Update says.")
        self.assertEqual((overriding.file, overriding.line, overriding.returns), ("native/src/nb_player/override_bind.rs", 4, (Return("table", "", ""),)))
        self.assertEqual([p.name for p in overriding.parameters], ["ply", "kind"])
        self.assertEqual((bare.description, bare.arguments, bare.file, bare.line), ("", None, "native/src/engine/binding.rs", 13))

    def make_crate(self, helper):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        (root / "native/src/engine").mkdir(parents=True)
        (root / "native/src/nb_player").mkdir(parents=True)
        (root / "native/src/engine/binding.rs").write_text(RUST_BINDING)
        (root / "native/src/nb_player/override_bind.rs").write_text(RUST_OVERRIDE + helper)
        return root

    def test_a_table_holds_only_the_functions_it_registers_to_the_grammar(self):
        root = self.make_crate("\n/// Reads the kind.\n/// @see override_component\nfn kind_at(l: L) -> Kind {\n}\n")
        contracts = rs.read_rust_table(root, "native/src/engine/binding.rs", "FUNCTIONS")
        self.assertEqual([c.name for c in contracts], ["SetupLook", "SetManualUpdate", "OverrideComponent", "Bare"])
        with self.assertRaises(rs.SourceFault):
            rs.read_rust_source("a.rs", RUST_OVERRIDE + "\n/// @see override_component\nfn kind_at(l: L) -> Kind {\n}\n")

    def test_a_table_refuses_a_malformed_doc_of_a_function_it_registers(self):
        root = self.make_crate("")
        path = root / "native/src/nb_player/override_bind.rs"
        path.write_text(RUST_OVERRIDE.replace("/// @param kind string Which of its components.", "/// @param kind"))
        with self.assertRaises(rs.SourceFault) as caught:
            rs.read_rust_table(root, "native/src/engine/binding.rs", "FUNCTIONS")
        self.assertEqual((caught.exception.file, caught.exception.line), ("native/src/nb_player/override_bind.rs", 3))


class ConsoleTest(unittest.TestCase):
    def read(self):
        return {c.name: c for c in rs.read_console_contracts("lua/fixture/console.lua", LUA_CONSOLE)}

    def test_a_convar_has_its_help_default_and_range(self):
        budget = self.read()["nb2_budget_ms"]
        self.assertEqual(budget.kind, Kind.CONVAR)
        self.assertEqual(budget.description, "What the searches may spend together in one tick, in ms (0: no limit)")
        self.assertEqual((budget.value, budget.bounds, budget.line), ("tostring (BUDGET * 1000)", ("0", "1000"), 1))
        links = self.read()["nb2_links"]
        self.assertEqual((links.value, links.bounds, links.description), ("400", ("0",), "The most links a search prices"))

    def test_a_client_convar_has_its_help_two_arguments_later(self):
        smooth = self.read()["nb2_smooth"]
        self.assertEqual((smooth.kind, smooth.value, smooth.bounds), (Kind.CONVAR, "1", ()))
        self.assertEqual(smooth.description, "Draw bots moving every frame, a little behind")

    def test_a_convar_without_a_help_string_has_no_description(self):
        self.assertEqual(self.read()["nb2_quiet"].description, "")

    def test_a_command_has_the_help_string_given_last(self):
        read = self.read()
        self.assertEqual((read["nb2_reload"].kind, read["nb2_reload"].description, read["nb2_reload"].line), (Kind.COMMAND, "Read the rules again", 8))
        self.assertEqual(read["nb2_print"].description, "")

    def test_a_command_whose_callback_holds_commas_has_its_help_string(self):
        text = (
            'concommand.Add ("nb2_load", function (ply, _, args)\n'
            '\tlocal ok, err = pcall (Load, args [1])\n'
            '\tif not ok then Tell (ply, "refused: " .. err, 1) else Tell (ply, "done") end\n'
            '\tfor i, v in ipairs (args) do print (i, v) end\n'
            'end, nil, "Load the rules, " .. "and say how it went")\n'
        )
        read = rs.read_console_contracts("lua/fixture/console.lua", text)
        self.assertEqual([(c.name, c.description) for c in read], [("nb2_load", "Load the rules, and say how it went")])

    def test_a_commands_key_takes_the_block_above_it(self):
        read = self.read()
        self.assertEqual((read["nb2_walker_add"].kind, read["nb2_walker_add"].description), (Kind.COMMAND, "Adds a walker to the game."))
        self.assertEqual(read["nb2_select"].description, "")

    def test_only_literal_names_in_the_order_written(self):
        self.assertEqual(list(self.read()), ["nb2_budget_ms", "nb2_links", "nb2_smooth", "nb2_quiet", "nb2_reload", "nb2_print",
                                            "nb2_walker_add", "nb2_select"])


class RefusalTest(unittest.TestCase):
    def refuse_lua(self, block, line=2):
        text = "module (\"fixture.bad\")\n%s\nfunction Bad (size) end\n" % block
        with self.assertRaises(rs.SourceFault) as caught:
            rs.read_lua_source("lua/fixture/bad.lua", text)
        self.assertTrue(str(caught.exception).startswith("lua/fixture/bad.lua:%d: " % line), str(caught.exception))
        self.assertEqual((caught.exception.file, caught.exception.line), ("lua/fixture/bad.lua", line))
        self.assertIsInstance(caught.exception, rs.ReferenceFault)
        return str(caught.exception)

    def test_an_unknown_tag(self):
        self.assertIn("@parm", self.refuse_lua("--- Bad.\n---@parm size table The size.", line=3))

    def test_a_param_without_a_type(self):
        self.refuse_lua("---@param size")

    def test_a_param_without_a_name(self):
        self.refuse_lua("---@param")

    def test_a_param_whose_name_is_no_identifier(self):
        self.refuse_lua("---@param 1st table The first.")

    def test_a_return_without_a_type(self):
        self.refuse_lua("---@return")

    def test_a_return_of_two_values_on_one_line(self):
        self.assertIn("comma", self.refuse_lua("---@return number, string both"))

    def test_a_param_whose_type_ends_in_a_comma(self):
        self.assertIn("comma", self.refuse_lua("---@param size number, the size"))

    def test_a_class_without_a_name(self):
        self.refuse_lua("---@class")

    def test_a_class_whose_parent_is_missing(self):
        self.refuse_lua("---@class fixture.Bad :")

    def test_a_field_without_a_type(self):
        self.refuse_lua("---@class fixture.Bad\n---@field Movement", line=3)

    def test_a_type_tag_without_a_type(self):
        self.refuse_lua("---@type")

    def test_a_type_whose_brackets_do_not_close(self):
        self.refuse_lua("---@param size fun(self, ent: Entity The size.")

    def test_a_function_type_whose_parameter_is_no_name(self):
        self.refuse_lua("---@class fixture.Bad\n---@field Movement fun(self, 1st: Entity): table", line=3)

    def test_a_tag_run_into_its_dashes_or_spaced_from_them(self):
        self.refuse_lua("--- @param size table The size.")

    def test_a_malformed_tag_is_refused_wherever_it_is_written(self):
        text = "---@param\nlocal function helper (a) end\n"
        with self.assertRaises(rs.SourceFault):
            rs.read_lua_source("lua/fixture/bad.lua", text)

    def refuse_rust(self, doc, line):
        text = "%s\nunsafe extern \"C-unwind\" fn bad(l: L) -> c_int {\n}\n" % doc
        with self.assertRaises(rs.SourceFault) as caught:
            rs.read_rust_source("native/src/bad.rs", text)
        self.assertTrue(str(caught.exception).startswith("native/src/bad.rs:%d: " % line), str(caught.exception))

    def test_a_rust_param_without_a_type(self):
        self.refuse_rust("/// engine.Bad(bot): bad.\n/// @param bot", 2)

    def test_a_rust_unknown_tag(self):
        self.refuse_rust("/// engine.Bad(bot): bad.\n/// @returns boolean", 2)

    def test_a_rust_tag_that_no_function_takes(self):
        self.refuse_rust("/// engine.Bad(bot): bad.\n/// @field bot NextBot", 2)

    def test_a_rust_first_line_whose_return_has_no_type(self):
        self.refuse_rust("/// engine.Bad(bot) ->", 1)

    def test_a_rust_first_line_with_no_return_after_its_comma(self):
        self.refuse_rust("/// engine.Bad(bot) -> number,", 1)

    def test_a_rust_first_line_whose_brackets_never_close(self):
        self.refuse_rust("/// engine.Bad(bot) -> { following (whether\n/// a path is followed.\n/// @param bot NextBot The bot.", 1)

    def test_a_macro_doc_string_whose_return_has_no_type(self):
        with self.assertRaises(rs.SourceFault) as caught:
            rs.read_rust_source("native/src/bad.rs", "body_value!(\n    bad,\n    \"body:Bad() ->\"\n);\n")
        self.assertTrue(str(caught.exception).startswith("native/src/bad.rs:3: "), str(caught.exception))


class LegacyViewTest(unittest.TestCase):
    def test_a_modules_exports_are_its_public_globals_and_its_members_are_allowed(self):
        exports = rs.read_module_exports("lua/fixture/doors.lua", LUA_DOORS)
        self.assertEqual(exports.module, "fixture.doors")
        self.assertIn("IsFloor", exports.required)
        self.assertNotIn("_Hidden", exports.required | exports.allowed)
        self.assertEqual(exports.allowed, frozenset({"Battery.Level", "Battery.FULL", "t.Inner", "WaitForDoor.Update"}))

    def test_a_prefixes_exports_are_its_members_at_column_zero(self):
        sources = [("lua/entities/fixture/shared.lua", LUA_ENTITY), ("lua/fixture/doors.lua", LUA_DOORS)]
        exports = rs.read_method_exports(sources, "ENT")
        self.assertEqual(exports.required, frozenset({"ENT.Base", "ENT.Behavior", "ENT.Hop"}))

    def test_a_rust_tables_exports_are_its_names(self):
        exports = rs.read_rust_exports("native/src/engine/binding.rs", RUST_BINDING, "FUNCTIONS")
        self.assertEqual(exports.required, frozenset({"SetupLook", "SetManualUpdate", "OverrideComponent", "Bare"}))

    def test_the_console_exports_are_the_literal_names(self):
        self.assertEqual(len(rs.read_console_exports([("lua/fixture/console.lua", LUA_CONSOLE)]).required), 8)

    def refuse_view(self, read, line):
        with self.assertRaises(rs.SourceFault) as caught:
            read()
        self.assertEqual((caught.exception.file, caught.exception.line), ("lua/fixture/bad.lua", line))
        self.assertTrue(str(caught.exception).startswith("lua/fixture/bad.lua:%d: " % line), str(caught.exception))

    def test_a_module_view_refuses_a_tag_by_its_file_and_line(self):
        text = 'module ("fixture.bad")\n--- Bad.\n---@see x\nfunction Bad () end\n'
        self.refuse_view(lambda: rs.read_module_exports("lua/fixture/bad.lua", text), 3)

    def test_a_method_view_refuses_a_tag_by_the_file_of_its_folder_and_its_line(self):
        sources = [("lua/fixture/good.lua", LUA_ENTITY), ("lua/fixture/bad.lua", "---@param\nfunction ENT:Bad (a) end\n")]
        self.refuse_view(lambda: rs.read_method_exports(sources, "ENT"), 1)

    def test_a_console_view_refuses_a_tag_by_its_file_and_line(self):
        sources = [("lua/fixture/bad.lua", "local COMMANDS = {}\n---@return\nfunction COMMANDS.nb2_bad () end\n")]
        self.refuse_view(lambda: rs.read_console_exports(sources), 2)

    def test_a_rust_view_names_its_file_when_the_table_is_missing(self):
        with self.assertRaises(rs.ReferenceFault) as caught:
            rs.read_rust_exports("native/src/engine/binding.rs", RUST_BINDING, "ABSENT")
        self.assertIn("native/src/engine/binding.rs", str(caught.exception))


class CarriedGapTest(unittest.TestCase):
    """The three gaps T-01's reader carried: an unspaced comma in a tag's type, a Rust first line
    whose call never closes, and prose after a legacy first line's arrow read as a type."""

    def refuse(self, block):
        text = "module (\"fixture.bad\")\n%s\nfunction Bad (size) end\n" % block
        with self.assertRaises(rs.SourceFault) as caught:
            rs.read_lua_source("lua/fixture/bad.lua", text)
        self.assertEqual(caught.exception.line, 2)
        return str(caught.exception)

    def test_an_unspaced_comma_in_a_return_type_is_refused_like_a_spaced_one(self):
        self.assertIn("comma", self.refuse("---@return number,string both"))

    def test_an_unspaced_comma_in_a_param_type_is_refused(self):
        self.assertIn("comma", self.refuse("---@param size number,string The size."))

    def test_a_comma_that_a_bracket_holds_or_that_lists_a_function_types_returns_is_kept(self):
        text = ('module ("fixture.ok")\n---@class fixture.ok.Port\n'
                "---@field Each fun(self, visit: fun(item: any): boolean): number,boolean Walks it.\n"
                "--- Reads it.\n---@param map table<string,number> The map.\n---@return nil\nfunction Read (map) end\n")
        source = rs.read_lua_source("lua/fixture/ok.lua", text)
        self.assertEqual(source.find_contract("Read").parameters[0].type, "table<string,number>")
        each = source.find_class("fixture.ok.Port").fields[0]
        self.assertEqual(each.returns, (Return("number", "", ""), Return("boolean", "", "")))

    def test_a_rust_first_line_whose_call_never_closes_before_a_tag_is_refused(self):
        text = "/// engine.Bad(bot,\n/// @param bot NextBot The bot.\nfn bad(l: L) -> c_int {\n}\n"
        with self.assertRaises(rs.SourceFault) as caught:
            rs.read_rust_source("native/src/bad.rs", text)
        self.assertEqual(caught.exception.line, 1)
        self.assertIn("never close", str(caught.exception))

    def test_a_rust_first_line_whose_call_never_closes_is_refused_in_a_table_it_registers(self):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        (root / "native/src").mkdir(parents=True)
        (root / "native/src/b.rs").write_text('const FUNCTIONS: &[(&CStr, CFunction)] = &[\n    (c"Bad", bad),\n];\n'
                                              "/// engine.Bad(bot, [config\nfn bad(l: L) -> c_int {\n}\n")
        with self.assertRaises(rs.SourceFault):
            rs.read_rust_table(root, "native/src/b.rs", "FUNCTIONS")


RUST_REGISTERED = '''\
/// The tactical monitor, which is no Lua call yet.
pub struct Tactical;

impl Act for Tactical {
    const NAME: &'static CStr = c"TacticalMonitor";
}

/// kinds.CreateWalker(model) -> userdata: a walker, registered.
/// @param model table The walker's model.
unsafe extern "C-unwind" fn create_walker(l: L) -> c_int {
    0
}

unsafe extern "C-unwind" fn collect(l: L) -> c_int {
    0
}

pub unsafe fn provide(l: L, table: c_int) {
    set_function(l, c"CreateWalker", create_walker);
    set_function(l, c"__gc", collect);
    let functions: &[(&CStr, CFunction)] = &[(c"New", create_walker)];
    module::push(l, functions, None);
    // why it registered no walker, where it did not
    if let Err(why) = provide_search(l) {
        push_str(l, &why);
        (api.setfield)(l, table, c"CreateWalkerRefused".as_ptr());
    }
    (api.pushboolean)(l, 1);
    l.setfield(-2, c"Direct");
}

const OTHER: &[(&CStr, CFunction)] = &[
    (c"Tabled", create_walker),
];
'''

RUST_BUTTON_LOOP = '''\
/// engine.Press<X>Button(ply[, seconds]): presses one.
unsafe extern "C-unwind" fn press_bound<const I: usize>(l: L) -> c_int {
    0
}

pub unsafe fn open(l: L) {
    set_function(l, c"SetupLook", look);
    let bound = crate::nb_player::input::BOUND_BUTTONS
        .iter()
        .zip(BUTTON_FUNCTIONS);
    for (button, (press, release)) in bound {
        set_function(l, &button.press_name(), press);
        set_function(l, &button.release_name(), release);
    }
}
'''

RUST_BUTTON_TABLE = '''\
pub struct Button {
    pub name: &'static str,
    pub press: usize,
}

const FIRE: Button = button("Fire", 0);
pub const ALT_FIRE: Button = button("AltFire", 2);
const USE: Button = button("Use", 6);

pub const BUTTONS_PRESSED: [Button; 2] = [FIRE, USE];

pub const BOUND_BUTTONS: [Button; 2] = [
    FIRE, ALT_FIRE,
];

const fn button(name: &'static str, press: usize) -> Button {
    Button { name, press }
}

impl Button {
    pub fn press_name(&self) -> CString {
        lua_name("Press", self.name)
    }

    pub fn release_name(&self) -> CString {
        lua_name("Release", self.name)
    }
}

fn lua_name(verb: &str, name: &str) -> CString {
    CString::new(format!("{verb}{name}Button")).unwrap_or_default()
}
'''

RUST_HANDLES = '''\
impl Native for Vision {
    const NAME: &'static CStr = c"CLuaVision";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"__tostring", vision_tostring),
        (c"GetKnown", vision_known),
    ];
}

impl Native for Routes {
    const NAME: &'static CStr = c"NodeRoutes";
    const METHODS: &'static [(&'static CStr, CFunction)] =
        &[(c"Count", routes_count)];
}

/// vision:GetKnown(entity) -> table: what it knows of one.
/// @param entity Entity The one asked of.
unsafe extern "C-unwind" fn vision_known(l: L) -> c_int {
    0
}
'''


class SectionKindReaderTest(unittest.TestCase):
    """The readers of the section kinds of plan section 2.4, point 5."""

    def make_root(self, files):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        root = Path(holder.name)
        for path, text in files.items():
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            (root / path).write_text(text)
        return root

    def test_names_registered_one_by_one_are_read_with_their_docs(self):
        root = self.make_root({"native/src/kinds.rs": RUST_REGISTERED})
        found = {c.name: c for c in rs.read_rust_registered(root, "native/src/kinds.rs")}
        self.assertEqual(list(found), ["TacticalMonitor", "CreateWalker", "__gc", "New", "CreateWalkerRefused", "Direct"])
        self.assertEqual((found["TacticalMonitor"].kind, found["TacticalMonitor"].arguments, found["TacticalMonitor"].line),
                         (Kind.FUNCTION, None, 5))
        self.assertEqual(found["TacticalMonitor"].description, "The tactical monitor, which is no Lua call yet.")
        walker = found["CreateWalker"]
        self.assertEqual((walker.arguments, walker.returns, walker.line), (("model",), (Return("userdata", "", ""),), 10))
        self.assertEqual(found["New"].arguments, ("model",))
        self.assertEqual(found["__gc"].visibility, Visibility.PRIVATE)
        refused = found["CreateWalkerRefused"]
        self.assertEqual((refused.kind, refused.visibility, refused.line), (Kind.FIELD, Visibility.PUBLIC, 26))
        self.assertEqual(refused.description, "why it registered no walker, where it did not")
        self.assertEqual((found["Direct"].kind, found["Direct"].visibility), (Kind.FIELD, Visibility.NESTED))

    def test_names_registered_across_a_folder_are_read_file_by_file(self):
        root = self.make_root({"native/src/a/kinds.rs": RUST_REGISTERED, "native/src/b.rs": 'set_function(l, c"Other", other);\n'})
        names = [c.name for c in rs.read_rust_registered(root, "native/src")]
        self.assertEqual(names[0], "TacticalMonitor")
        self.assertEqual(names[-1], "Other")

    def test_names_registered_in_a_loop_are_read_from_the_table_it_walks(self):
        root = self.make_root({"native/src/engine/binding.rs": RUST_BUTTON_LOOP, "native/src/nb_player/input.rs": RUST_BUTTON_TABLE})
        found = rs.read_rust_registered(root, "native/src/engine/binding.rs")
        self.assertEqual([c.name for c in found], [
            "SetupLook", "PressFireButton", "ReleaseFireButton", "PressAltFireButton", "ReleaseAltFireButton"])
        press = found[1]
        self.assertEqual((press.kind, press.visibility, press.file, press.line), (Kind.FUNCTION, Visibility.PUBLIC,
                                                                                  "native/src/engine/binding.rs", 12))
        self.assertEqual((found[2].line, found[3].line), (13, 12))

    def test_a_loop_over_the_table_itself_is_read_as_one_bound_by_a_let(self):
        direct = RUST_BUTTON_LOOP.replace(
            "    let bound = crate::nb_player::input::BOUND_BUTTONS\n        .iter()\n        .zip(BUTTON_FUNCTIONS);\n"
            "    for (button, (press, release)) in bound {",
            "    for (button, (press, release)) in crate::nb_player::input::BOUND_BUTTONS.iter().zip(BUTTON_FUNCTIONS) {")
        root = self.make_root({"native/src/engine/binding.rs": direct, "native/src/nb_player/input.rs": RUST_BUTTON_TABLE})
        self.assertEqual([c.name for c in rs.read_rust_registered(root, "native/src/engine/binding.rs")][1:3],
                         ["PressFireButton", "ReleaseFireButton"])

    def test_a_loop_name_whose_method_cannot_be_read_is_refused_at_its_line(self):
        unread = RUST_BUTTON_TABLE.replace('lua_name("Press", self.name)', "make(self)")
        root = self.make_root({"native/src/engine/binding.rs": RUST_BUTTON_LOOP, "native/src/nb_player/input.rs": unread})
        with self.assertRaises(rs.SourceFault) as raised:
            rs.read_rust_registered(root, "native/src/engine/binding.rs")
        self.assertEqual((raised.exception.file, raised.exception.line), ("native/src/engine/binding.rs", 12))
        self.assertIn("press_name", str(raised.exception))

    def test_a_loop_name_outside_any_loop_is_refused(self):
        stray = 'pub unsafe fn open(l: L) {\n    set_function(l, &button.press_name(), press);\n}\n'
        root = self.make_root({"native/src/engine/binding.rs": stray})
        with self.assertRaises(rs.SourceFault) as raised:
            rs.read_rust_registered(root, "native/src/engine/binding.rs")
        self.assertEqual(raised.exception.line, 2)

    def test_loop_names_take_the_doc_whose_first_line_names_their_pattern(self):
        root = self.make_root({"native/src/engine/binding.rs": RUST_BUTTON_LOOP, "native/src/nb_player/input.rs": RUST_BUTTON_TABLE})
        found = {c.name: c for c in rs.read_rust_registered(root, "native/src/engine/binding.rs")}
        press = found["PressAltFireButton"]
        self.assertEqual((press.signature, press.arguments, press.description),
                         ("engine.PressAltFireButton(ply[, seconds])", ("ply", "seconds?"), "presses one."))
        self.assertEqual((press.file, press.line), ("native/src/engine/binding.rs", 12))
        self.assertEqual((found["ReleaseFireButton"].description, found["ReleaseFireButton"].arguments), ("", None))

    def test_a_pair_in_a_calls_arguments_is_no_row(self):
        text = 'unsafe fn name(l: L) {\n    let name = string_at(l, -1).map_or(c"Action", intern).as_ptr();\n}\n'
        root = self.make_root({"native/src/a.rs": text})
        self.assertEqual(rs.read_rust_registered(root, "native/src/a.rs"), ())

    def test_a_row_naming_a_constant_is_no_function(self):
        text = ('unsafe fn known(l: L) {\n    let flags: [(&CStr, usize); 2] = [\n        (c"posSeen", KNOWN_POSITION_SEEN),\n'
                '        (c"visible", crate::layout::KNOWN_VISIBLE),\n    ];\n}\n')
        root = self.make_root({"native/src/a.rs": text})
        self.assertEqual(rs.read_rust_registered(root, "native/src/a.rs"), ())

    def test_a_name_set_on_a_global_fetched_just_before_is_that_globals(self):
        text = ('pub unsafe fn open(l: L) {\n    set_function(l, c"Insert", insert);\n'
                '    (api.getfield)(l, GLOBALSINDEX, c"player".as_ptr());\n    set_function(l, c"CreateNextBot2", create);\n'
                '    (api.settop)(l, -2);\n}\n')
        root = self.make_root({"native/src/a.rs": text})
        self.assertEqual([c.name for c in rs.read_rust_registered(root, "native/src/a.rs")], ["Insert"])

    def test_a_handles_methods_are_its_table_joined_to_their_docs(self):
        root = self.make_root({"native/src/actor.rs": RUST_HANDLES})
        vision = rs.read_rust_handle(root, "native/src/actor.rs", "CLuaVision")
        self.assertEqual([c.name for c in vision], ["__tostring", "GetKnown"])
        self.assertEqual(vision[0].visibility, Visibility.PRIVATE)
        self.assertEqual((vision[1].receiver, vision[1].arguments, vision[1].line), (True, ("entity",), 17))
        self.assertEqual([c.name for c in rs.read_rust_handle(root, "native/src/actor.rs", "NodeRoutes")], ["Count"])

    def test_a_handle_the_file_does_not_make_is_refused(self):
        root = self.make_root({"native/src/actor.rs": RUST_HANDLES})
        with self.assertRaises(rs.ReferenceFault):
            rs.read_rust_handle(root, "native/src/actor.rs", "CLuaBody")


class LateAssignmentTest(unittest.TestCase):
    """An alias or a late assignment is an export where a `---` block stands above it."""

    def test_an_alias_through_a_local_is_named_by_what_the_local_holds(self):
        text = ("local engine = nextbot2.engine\n"
                "--- The binary's maker of a bot player of no class.\n---@type function\n"
                "if not engine.CreateBotPlayer then engine.CreateBotPlayer = player.CreateNextBot2 end\n")
        found = rs.read_lua_source("lua/nextbot2/sh_init.lua", text).find_contract("nextbot2.engine.CreateBotPlayer")
        self.assertEqual((found.kind, found.owner, found.type, found.line), (Kind.FIELD, "nextbot2.engine", "function", 4))
        self.assertEqual((found.description, found.visibility), ("The binary's maker of a bot player of no class.", Visibility.PUBLIC))

    def test_a_global_set_inside_a_function_of_a_module_is_its_export(self):
        text = ('module ("fixture.host")\n--- Installs it.\n---@param host table The host.\n---@return table host\n'
                "function Install (host)\n\t--- The installed host.\n\t---@type table\n\tcurrent = host\n\treturn current\nend\n")
        found = rs.read_lua_source("lua/fixture/host.lua", text).find_contract("current")
        self.assertEqual((found.kind, found.owner, found.type, found.visibility), (Kind.CONSTANT, "", "table", Visibility.PUBLIC))

    def test_a_late_assignment_with_no_block_above_is_no_export(self):
        text = 'module ("fixture.host")\nfunction Install (host)\n\tcurrent = host\nend\n'
        self.assertIsNone(rs.read_lua_source("lua/fixture/host.lua", text).find_contract("current"))

    def test_a_local_with_a_block_above_is_no_export(self):
        text = 'module ("fixture.host")\nfunction Install (host)\n\t--- A note.\n\tlocal held = host\nend\n'
        self.assertEqual([c.name for c in rs.read_lua_source("lua/fixture/host.lua", text).contracts], ["Install"])


if __name__ == "__main__":
    unittest.main()
