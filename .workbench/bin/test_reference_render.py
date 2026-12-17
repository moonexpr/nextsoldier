#!/usr/bin/env python3
"""Tests of reference_render.py: an entry rendered from its contract, and a section's rest without its placed entries."""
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


if __name__ == "__main__":
    unittest.main()
