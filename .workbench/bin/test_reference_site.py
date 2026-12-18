#!/usr/bin/env python3
"""Tests of reference_site.py: the realm read for a source file, and how an entry is marked and drawn."""
import tempfile
import unittest
from pathlib import Path

import reference_site as rs
from test_reference_tool import compile_lua

SH_INIT = '''\
if not CLIENT then require ("registry") end
local function Load (path)
	include (path)
end
Load ("fix/host.lua")
if not fix.native then LoadServer ("fix/world.lua") end
LoadClient ("fix/draw.lua")
Load ("fix/doors.lua")
Load ("fix/ported.lua")
'''

DOORS = '''\
module ("fix.doors")

--- How many doors.
LIMIT = 3

--- Whether a door's brush is a floor.
---@param size table The brush's extents.
---@return boolean floor True for a floor.
function IsFloor (size) end

--- Opens it.
---@param door Entity The door.
---@return nil
function Open (door) end
'''

PORTED = '''\
local Port = core.port
module ("fix.ported")

--- What a door needs of its mode.
---@class fix.ported.HOST
---@field Movement fun(self, ent: Entity): table The movement measures of a body.
HOST = Port.New ("Door host", { "Movement" })

--- A store of charge.
---@class fix.ported.Battery
local Battery = {}

--- The charge it holds now.
---@param now number The time, in seconds.
---@return number level
function Battery:Level (now) end
'''

KINDS = '''\
/// kinds.CreateWalker(model) -> userdata: a walker, registered.
/// @param model table The walker's model.
unsafe extern "C-unwind" fn create_walker(l: L) -> c_int {
    0
}

pub unsafe fn provide(l: L, table: c_int) {
    set_function(l, c"CreateWalker", create_walker);
    // Whether the walkers are priced in the binary.
    (api.pushboolean)(l, 1);
    (api.setfield)(l, -2, c"Native".as_ptr());
}
'''

ROUTES = '''\
impl Native for Routes {
    const NAME: &'static CStr = c"NodeRoutes";
    const METHODS: &'static [(&'static CStr, CFunction)] = &[
        (c"Count", routes_count),
    ];
}

/// routes:Count() -> number: how many routes it holds.
/// @return number count The routes.
unsafe extern "C-unwind" fn routes_count(l: L) -> c_int {
    0
}
'''

BINDING = '''\
const FUNCTIONS: &[(&CStr, CFunction)] = &[
    (c"SetManualUpdate", pace),
    (c"Probe", probe),
];

/// engine.SetManualUpdate(bot): sets the bot's pace.
/// @param bot Entity The bot.
unsafe extern "C-unwind" fn pace(l: L) -> c_int {
    0
}

/// engine.Probe(bot, "OnSound" | "OnWeaponFired", { faction, ... }): sends one.
unsafe extern "C-unwind" fn probe(l: L) -> c_int {
    0
}
'''

FILES = {
    "lua/fix/sh_init.lua": SH_INIT,
    "lua/fix/host.lua": 'module ("fix.host")\nLIMIT = 3\nfunction Install (host, name) end\n',
    "lua/fix/world.lua": 'module ("fix.world")\nfunction New () end\nconcommand.Add ("fix_add", New)\n',
    "lua/fix/draw.lua": 'CreateClientConVar ("fix_draw", "1")\n',
    "lua/fix/lost.lua": 'module ("fix.lost")\n',
    "lua/fix/doors.lua": DOORS,
    "lua/fix/ported.lua": PORTED,
    "native/src/kinds.rs": KINDS,
    "native/src/routes.rs": ROUTES,
    "native/src/binding.rs": BINDING,
    "lua/includes/modules/registry.lua": 'module ("registry")\n',
    "lua/includes/modules/rules.lua": 'module ("rules")\n',
    "lua/autorun/server/rules.lua": 'require ("rules")\n',
    "lua/entities/fix_bot/shared.lua": "function ENT:Both () end\n",
    "lua/entities/fix_bot/init.lua": "function ENT:Think () end\n",
    "lua/entities/fix_bot/cl_init.lua": "function ENT:Draw () end\nfunction ENT:Think () end\n",
    "lua/entities/fix_bot/body/sv_body.lua": "function ENT:Walk () end\n",
    "lua/entities/fix_point.lua": 'ENT.Type = "point"\nfunction ENT:Drop () end\n',
    "lua/entities/fix_anim.lua": 'ENT.Type = "anim"\nfunction ENT:Spin () end\n',
    "lua/nextbots/fix_walker/init.lua": "function BOT:Go () end\nfunction BOT:Think () end\n",
    "lua/fix/globals.lua": ("if SERVER then\n\t--- Makes a walker.\n\t---@param name string Its name.\n\t---@return nil\n"
                            "\tfunction player.MakeWalker (name) end\nend\n"),
}


class Fixture(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        for path, text in FILES.items():
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            (root / path).write_text(text, encoding="utf-8")
        self.root = root
        self.realms = rs.Realms.read(root)


class FileRealms(Fixture):
    def test_a_module_has_the_realm_its_index_loads_it_in(self):
        self.assertEqual(self.realms.of_file("lua/fix/host.lua"), "shared")
        self.assertEqual(self.realms.of_file("lua/fix/world.lua"), "server")
        self.assertEqual(self.realms.of_file("lua/fix/draw.lua"), "client")

    def test_a_required_module_has_the_realm_of_what_requires_it(self):
        self.assertEqual(self.realms.of_file("lua/includes/modules/registry.lua"), "server")
        self.assertEqual(self.realms.of_file("lua/includes/modules/rules.lua"), "server")

    def test_a_file_entity_on_the_server_alone_is_a_point_or_a_brush(self):
        self.assertEqual(self.realms.of_file("lua/entities/fix_point.lua"), "server")
        self.assertEqual(self.realms.of_file("lua/entities/fix_anim.lua"), "shared")

    def test_a_file_nothing_loads_is_refused(self):
        with self.assertRaises(rs.ReferenceFault):
            self.realms.of_file("lua/fix/lost.lua")


class EntryRealms(Fixture):
    def test_a_method_has_the_realm_of_the_files_that_define_it(self):
        found = self.realms.of_section("methods", ("ENT", "lua/entities/fix_bot"))
        self.assertEqual(found["ENT.Both"], "shared")
        self.assertEqual(found["ENT.Walk"], "server")
        self.assertEqual(found["ENT.Draw"], "client")
        self.assertEqual(found["ENT.Think"], "shared")

    def test_a_bot_class_is_the_servers(self):
        self.assertEqual(self.realms.of_section("methods", ("BOT", "lua/nextbots/fix_walker"))["BOT.Go"], "server")

    def test_a_command_has_the_realm_of_the_file_that_makes_it(self):
        found = self.realms.of_section("console", ("lua",))
        self.assertEqual((found["fix_add"], found["fix_draw"]), ("server", "client"))

    def test_a_binarys_members_are_the_servers_and_a_ports_or_classs_its_files(self):
        self.assertEqual(self.realms.of_section("rust-fn", ("kinds", "native/src/kinds.rs"))["CreateWalker"], "server")
        self.assertEqual(self.realms.of_section("handle", ("NodeRoutes", "native/src/routes.rs"))["Count"], "server")
        self.assertEqual(self.realms.of_section("port", ("fix.ported.HOST", "lua/fix/ported.lua"))["Movement"], "shared")
        self.assertEqual(self.realms.of_section("class", ("fix.ported.Battery", "lua/fix/ported.lua"))["Level"], "shared")


class Marking(Fixture):
    def mark(self, text):
        return rs.mark_page("page.md", text, self.realms)

    def test_a_heading_carries_its_realm_and_its_parameters_types(self):
        text = self.mark(
            "<!-- reference: module fix.host lua/fix/host.lua -->\n"
            "### `fix.host.Install (host, name)`\n\n"
            "| Parameter | Type | |\n|---|---|---|\n| `host` | table | x |\n| `name` | string or `nil` | y |\n")
        self.assertIn('### `fix.host.Install (host, name)`{ .sig realm="shared" types="host=table;name=string or nil" }', text)

    def test_another_headings_parameters_are_not_its_own(self):
        text = self.mark(
            "<!-- reference: module fix.host lua/fix/host.lua -->\n"
            "### `fix.host.LIMIT`\n### `fix.host.Install (host)`\n"
            "| Parameter | Type |\n|---|---|\n| `host` | table |\n")
        self.assertIn('`fix.host.LIMIT`{ .sig realm="shared" }', text)

    def test_a_row_is_named_in_full_and_can_be_linked_to(self):
        text = self.mark(
            "<!-- reference: module fix.world lua/fix/world.lua -->\n| Name | What |\n|---|---|\n| `New ()` | Makes `one` |\n")
        self.assertIn('| `New ()`{ .sig realm="server" owner="fix.world." id="fix.world.New" } | Makes `one` |', text)

    def test_a_made_objects_methods_have_their_modules_realm(self):
        text = self.mark(
            "<!-- reference: module fix.world lua/fix/world.lua -->\n"
            "| Method of a world | What |\n|---|---|\n| `world:Close ()` | x |\n")
        self.assertIn('`world:Close ()`{ .sig realm="server" id="fix.world.world.Close" }', text)

    def test_a_members_row_is_linked_by_its_sections_name(self):
        text = self.mark(
            "<!-- reference: handle NodeRoutes native/src/routes.rs -->\n| Name | What |\n|---|---|\n| `Count ()` | x |\n"
            "<!-- reference: class fix.ported.Battery lua/fix/ported.lua -->\n| Name | What |\n|---|---|\n"
            "| `Battery:Level (now)` | y |\n")
        self.assertIn('| `Count ()`{ .sig realm="server" id="NodeRoutes.Count" } | x |', text)
        self.assertIn('| `Battery:Level (now)`{ .sig realm="shared" id="fix.ported.Battery.Level" } | y |', text)

    def test_a_table_of_parameters_and_a_quoted_heading_are_left_alone(self):
        text = ("<!-- reference: module fix.host lua/fix/host.lua -->\n"
                "| Parameter | Type |\n|---|---|\n| `host` | table |\n```lua\n### `x`\n```\n")
        self.assertEqual(self.mark(text), text)

    def test_a_name_held_to_no_source_takes_its_pages_realm(self):
        text = self.mark("# fix.engine\n\n**Realm:** server\n\n## `fix.engine.LIMIT`\n\n| Function | What |\n|---|---|\n"
                         "| `fix.engine.New (me)` | x |\n| `other.New ()` | y |\n")
        self.assertIn('## `fix.engine.LIMIT`{ .sig realm="server" }', text)
        self.assertIn('| `fix.engine.New (me)`{ .sig realm="server" id="fix.engine.New" }', text)
        self.assertIn("| `other.New ()` | y |", text)

    def test_the_pages_realm_line_gets_its_block(self):
        self.assertIn('**Realm:** <span class="realm realm-server"', self.mark("**Realm:** server · **Source:** x\n"))


CONTRACTED = """\
## fix.doors

<!-- reference: module fix.doors lua/fix/doors.lua -->

### `fix.doors.IsFloor (size)`
<!-- reference: entry fix.doors.IsFloor -->
Notes by hand.

<!-- reference: rest fix.doors -->
"""


class Filling(Fixture):
    def fill(self, text):
        return rs.fill_page("page.md", text, rs.SourceTree(self.root))

    def test_a_filled_page_still_draws_its_realms(self):
        text = rs.mark_page("page.md", self.fill(CONTRACTED), self.realms)
        self.assertNotIn("<!-- reference: entry", text)
        self.assertNotIn("<!-- reference: rest", text)
        self.assertIn('### `fix.doors.IsFloor (size)`{ .sig realm="shared" types="size=table" }\n'
                      "Whether a door's brush is a floor.\n", text)
        self.assertIn("**Returns** `floor`, boolean: True for a floor.\n\nNotes by hand.", text)
        self.assertIn('### `fix.doors.Open (door)`{ .sig realm="shared" types="door=Entity" }', text)
        self.assertIn('| `LIMIT`{ .sig realm="shared" owner="fix.doors." id="fix.doors.LIMIT" } | `3` | How many doors. |', text)
        self.assertEqual(text.count("IsFloor"), 1)

    def test_a_methods_section_fills_from_its_members(self):
        text = self.fill("## ENT\n\n<!-- reference: methods ENT lua/entities/fix_bot -->\n\n<!-- reference: rest ENT -->\n")
        self.assertIn("### `ENT:Walk ()`", rs.mark_page("page.md", text, self.realms))
        self.assertEqual(text.count("ENT:Think"), 1)

    def test_a_methods_sections_rest_names_its_values_in_full_as_its_entries_are_named(self):
        (self.root / "lua/nextbots/fix_runner").mkdir(parents=True)
        (self.root / "lua/nextbots/fix_runner/init.lua").write_text(
            '--- What a run under way answers.\n---@type string\nBOT.MOVING = "moving"\nfunction BOT:Go () end\n',
            encoding="utf-8")
        text = self.fill("<!-- reference: methods BOT lua/nextbots/fix_runner -->\n\n<!-- reference: rest BOT -->\n")
        self.assertIn('| `BOT.MOVING` | `"moving"` | What a run under way answers. |', text)
        self.assertIn('| `BOT.MOVING`{ .sig realm="server"', rs.mark_page("page.md", text, rs.Realms.read(self.root)))

    def test_the_member_sections_fill_and_draw_as_the_check_reads_them(self):
        page = ("## fix.ported\n\n"
                "<!-- reference: rust-fn kinds native/src/kinds.rs -->\n\n<!-- reference: rest kinds -->\n\n"
                "<!-- reference: handle NodeRoutes native/src/routes.rs -->\n\n<!-- reference: rest NodeRoutes -->\n\n"
                "<!-- reference: port fix.ported.HOST lua/fix/ported.lua -->\n\n<!-- reference: rest fix.ported.HOST -->\n\n"
                "<!-- reference: class fix.ported.Battery lua/fix/ported.lua -->\n\n"
                "### `fix.ported.Battery:Level (now)`\n<!-- reference: entry fix.ported.Battery.Level -->\n")
        text = rs.mark_page("page.md", self.fill(page), self.realms)
        self.assertIn('### `kinds.CreateWalker (model)`{ .sig realm="server" types="model=table" }', text)
        self.assertIn('### `NodeRoutes:Count ()`{ .sig realm="server" }', text)
        self.assertIn('### `fix.ported.HOST:Movement (ent)`{ .sig realm="shared" types="ent=Entity" }', text)
        self.assertIn('### `fix.ported.Battery:Level (now)`{ .sig realm="shared" types="now=number" }\n'
                      "The charge it holds now.\n", text)

    def test_an_entry_fills_a_field_the_check_lets_a_page_name_and_a_rest_leaves_it_out(self):
        section = "<!-- reference: rust-fn kinds native/src/kinds.rs -->\n\n"
        named = self.fill(section + "### `kinds.Native`\n<!-- reference: entry kinds.Native -->\n")
        self.assertIn("### `kinds.Native`\nWhether the walkers are priced in the binary.\n", named)
        self.assertNotIn("Native", self.fill(section + "<!-- reference: rest kinds -->\n"))

    def test_an_entry_fills_a_member_a_block_holds_which_the_check_lets_a_page_name_and_a_rest_leaves_it_out(self):
        section = "<!-- reference: methods player lua/fix/globals.lua -->\n\n"
        named = self.fill(section + "### `player.MakeWalker (name)`\n<!-- reference: entry player.MakeWalker -->\n")
        self.assertIn("### `player.MakeWalker (name)`\nMakes a walker.\n", named)
        self.assertNotIn("MakeWalker", self.fill(section + "<!-- reference: rest player -->\n"))

    def test_a_lacks_marker_lists_the_other_classs_members_the_section_does_not_define(self):
        page = ("<!-- reference: methods BOT lua/nextbots/fix_walker -->\n\n"
                "What it lacks:\n\n<!-- reference: lacks ENT lua/entities/fix_bot -->\n")
        text = self.fill(page)
        self.assertIn("What it lacks:\n\n`ENT:Both`, `ENT:Walk`.\n", text)
        self.assertNotIn("<!-- reference: lacks", text)
        self.assertNotIn("<!-- reference: lacks", rs.mark_page("page.md", text, self.realms))

    def test_a_lacks_marker_outside_a_methods_section_is_refused(self):
        with self.assertRaisesRegex(rs.ReferenceFault, "page.md:2: "):
            self.fill("<!-- reference: module fix.doors lua/fix/doors.lua -->\n<!-- reference: lacks ENT lua/entities/fix_bot -->\n")

    def test_a_member_entry_naming_no_member_is_refused(self):
        with self.assertRaisesRegex(rs.ReferenceFault, "page.md:2: .*fix.ported.Battery.Spend"):
            self.fill("<!-- reference: class fix.ported.Battery lua/fix/ported.lua -->\n"
                      "<!-- reference: entry fix.ported.Battery.Spend -->\n")

    def test_a_page_with_no_fill_marker_is_unchanged(self):
        text = "<!-- reference: module fix.doors lua/fix/doors.lua -->\n### `fix.doors.Open (door)`\n"
        self.assertEqual(self.fill(text), text)

    def test_a_marker_in_a_code_block_is_left_alone(self):
        text = "<!-- reference: module fix.doors lua/fix/doors.lua -->\n```md\n<!-- reference: rest fix.doors -->\n```\n"
        self.assertEqual(self.fill(text), text)

    def test_an_entry_naming_no_export_is_refused(self):
        with self.assertRaisesRegex(rs.ReferenceFault, "page.md:2: .*fix.doors.Shut"):
            self.fill("<!-- reference: module fix.doors lua/fix/doors.lua -->\n<!-- reference: entry fix.doors.Shut -->\n")

    def test_a_fill_marker_outside_a_section_is_refused(self):
        with self.assertRaisesRegex(rs.ReferenceFault, "page.md:1: "):
            self.fill("<!-- reference: rest fix.doors -->\n")

    def test_a_rest_naming_another_section_is_refused(self):
        with self.assertRaisesRegex(rs.ReferenceFault, "page.md:2: "):
            self.fill("<!-- reference: module fix.doors lua/fix/doors.lua -->\n<!-- reference: rest fix.host -->\n")


class Building(Fixture):
    """What MkDocs calls once the site is built: the meta of the contracted sections in site/meta/."""

    def build(self):
        config = {"config_file_path": str(self.root / "mkdocs.yml"), "site_dir": str(self.root / "site")}
        rs.on_config(config)
        rs.on_post_build(config)
        return self.root / "site/meta"

    def test_the_build_writes_the_meta_of_the_contracted_sections(self):
        (self.root / "docs/reference").mkdir(parents=True)
        (self.root / "docs/reference/doors.md").write_text(
            "# fix.doors\n\n<!-- reference: module fix.doors lua/fix/doors.lua -->\n\n"
            "<!-- reference: rest fix.doors -->\n", encoding="utf-8")
        meta = (self.build() / "fix.lua").read_text(encoding="utf-8")
        self.assertIn("---@param door Entity The door.\n---@return nil\nfunction fix.doors.Open (door) end\n", meta)

    def test_an_extension_is_written_to_its_pages_library_as_gmods_class_or_table(self):
        (self.root / "lua/fix/nav_area.lua").write_text(
            'local Area = FindMetaTable ("CNavArea")\n--- Where to land.\n---@param point Vector Near what.\n'
            "function Area:GetLandingNear (point) end\n", encoding="utf-8")
        (self.root / "lua/fix/navmesh.lua").write_text(
            "--- Lays one.\n---@param jump table The jump.\nfunction navmesh.LaySprintJump (jump) end\n", encoding="utf-8")
        (self.root / "docs/reference/fix").mkdir(parents=True)
        (self.root / "docs/reference/fix/extensions.md").write_text(
            "# Extensions\n\n<!-- reference: methods Area=area lua/fix/nav_area.lua -->\n\n<!-- reference: rest area -->\n\n"
            "<!-- reference: methods navmesh lua/fix/navmesh.lua -->\n\n<!-- reference: rest navmesh -->\n\n"
            "<!-- reference: console lua -->\n\n<!-- reference: rest console -->\n", encoding="utf-8")
        folder = self.build()
        self.assertEqual(sorted(path.name for path in folder.iterdir()), ["fix.lua"])
        meta = (folder / "fix.lua").read_text(encoding="utf-8")
        self.assertIn("\t---@class CNavArea\n\tlocal area = {}\n", meta)
        self.assertIn("function area:GetLandingNear (point) end\n", meta)
        self.assertIn("function navmesh.LaySprintJump (jump) end\n", meta)
        self.assertNotIn("navmesh = {}", meta)
        self.assertNotIn("fix_add", meta)

    def test_a_binarys_table_is_its_pages_library_and_never_a_global_of_its_own(self):
        (self.root / "docs/reference/fix").mkdir(parents=True)
        (self.root / "docs/reference/fix/engine.md").write_text(
            "# fix.engine\n\n<!-- reference: rust engine FUNCTIONS native/src/binding.rs -->\n\n"
            "<!-- reference: rest engine -->\n", encoding="utf-8")
        folder = self.build()
        self.assertEqual(sorted(path.name for path in folder.iterdir()), ["fix.lua"])
        meta = (folder / "fix.lua").read_text(encoding="utf-8")
        self.assertIn("fix = {}\nfix.engine = {}\n", meta)
        self.assertIn("---@param bot Entity The bot.\n---@return any\nfunction fix.engine.SetManualUpdate (bot) end\n", meta)
        self.assertIn("function fix.engine.Probe (bot, arg2, arg3) end\n", meta)
        self.assertNotIn("\nengine = {}", meta)
        compile_lua(self, folder / "fix.lua")

    def test_a_binarys_table_on_a_page_in_no_library_is_refused(self):
        (self.root / "docs/reference").mkdir(parents=True)
        (self.root / "docs/reference/engine.md").write_text(
            "# engine\n\n<!-- reference: rust engine FUNCTIONS native/src/binding.rs -->\n\n"
            "<!-- reference: rest engine -->\n", encoding="utf-8")
        with self.assertRaisesRegex(rs.ReferenceFault, "engine.md: rust engine .*no library's folder"):
            rs.read_meta_sections(rs.SourceTree(self.root), self.root / "docs/reference")

    def test_a_tree_with_no_contracted_section_writes_an_empty_folder(self):
        (self.root / "docs/reference").mkdir(parents=True)
        (self.root / "docs/reference/doors.md").write_text(
            "<!-- reference: module fix.doors lua/fix/doors.lua -->\n", encoding="utf-8")
        self.assertEqual(list(self.build().iterdir()), [])


class Drawing(unittest.TestCase):
    def test_a_signature_is_drawn_with_its_block_types_and_name(self):
        html, entries = rs.draw_page(
            '<h3 id="a"><code class="sig" realm="client" types="host=table">fix.host.Install (host)</code></h3>')
        self.assertIn('<span class="realm realm-client" title="Client" role="img" aria-label="Client"></span>', html)
        self.assertIn('<span class="sig-owner">fix.host.</span><span class="sig-name">Install</span>', html)
        self.assertIn('<span class="sig-type">table</span> host', html)
        self.assertNotIn("types=", html)
        self.assertEqual([(e.heading, e.name, e.realm, e.is_function) for e in entries], [("a", "Install", "client", True)])

    def test_a_row_belongs_to_the_heading_above_it(self):
        html, entries = rs.draw_page(
            '<h2 id="top">Top</h2><table><tbody><tr><td><code class="sig" id="fix.New" owner="fix." realm="server">New ()</code>'
            "</td><td>x</td></tr></tbody></table>")
        self.assertEqual((entries[0].heading, entries[0].anchor, entries[0].name), ("top", "fix.New", "New"))
        self.assertIn('<table class="methods">', html)
        self.assertIn('id="fix.New"', html)
        self.assertIn('<span class="sig-owner">fix.</span>', html)

    def test_a_table_with_more_columns_stays_a_table(self):
        html, _ = rs.draw_page(
            '<table><tbody><tr><td><code class="sig" id="a" realm="server">A</code></td><td>1</td><td>x</td></tr></tbody></table>')
        self.assertNotIn('class="methods"', html)


if __name__ == "__main__":
    unittest.main()
