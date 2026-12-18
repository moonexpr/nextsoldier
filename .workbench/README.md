# .workbench

<!-- Written by `dt devtools/index`: edit the tools' first lines, not this file. -->

## Tools (21)

| Tool | What |
|---|---|
| `bin/comment_only.py` | Whether a range of commits changes only comments in Lua: each Lua file it touches, comments stripped, is the same on both sides. |
| `bin/draw_action_layout.py` | Draws docs/img/action-layout.svg: Action<CLuaNextBot> and our LuaAction as a |
| `bin/fetch_server_dll.sh` | Fetches GMod's Windows dedicated server (app 4020, about 7 GB) with SteamCMD in Docker, and |
| `bin/reference_check.py` | Holds docs/reference to the source: every exported name has an entry, and every entry a name. |
| `bin/reference_prose.py` | Lints the reference's prose, the source's descriptions and docs/reference's own text, for the writing profile's mechanics. |
| `bin/reference_render.py` | Renders contracts as the reference's Markdown (an entry's description, parameters and returns, and a section's rest) and as lua-language-server's meta. |
| `bin/reference_site.py` | MkDocs hook that draws docs/reference as GMod's wiki does: each entry with its realm's block. |
| `bin/reference_source.py` | Reads the source, Lua and Rust, into immutable contracts: the one reader the reference's tools stand on. |
| `bin/reference_tool.py` | The reference's command line: the annotation block to paste, the file-to-page table, a page as the build fills it, the names a Rust file registers, lua-language-server's meta, the type witness's calls. |
| `bin/run_cscanner_smoke.sh` | A live smoke run of nextbot_cscanner on GMod's win64 dedicated server, under Wine (in Docker |
| `bin/run_srcds_smoke.sh` | A live smoke run of gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll on GMod's win64 |
| `bin/run_srcds_smoke_linux.sh` | A live smoke run of gmsv_nextbot2_linux64.dll and gmsv_nextsoldier_linux64.dll on GMod's own |
| `bin/srcds-wine.Dockerfile` | GMod's win64 dedicated server under Wine, for a live run of gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll. |
| `bin/srcds_smoke/components_smoke.lua` | A bot player's components answered from Rust through NextBot2Components001, as another binary |
| `bin/srcds_smoke/cscanner_smoke.lua` | A live smoke run of nextbot_cscanner on a bare server (no Wetsands): installed as an addon's |
| `bin/srcds_smoke/ns_smoke.lua` | A live smoke run of gmsv_nextbot2_win64.dll's and gmsv_nextsoldier_win64.dll's native acts on a bare server: installed by |
| `bin/srcds_smoke/player_components_smoke.lua` | A bot player's components answering the engine from Lua (nextbot2.player.Locomotion, Body, |
| `bin/srcds_smoke/precise_stand_smoke.lua` | How near the engine's follower stands a bot player to its goal (base_nextbot_player's kept move: |
| `bin/srcds_smoke/query_smoke.lua` | ShouldAttack and ShouldPickUp asked of a Lua action by the engine, through their slots in |
| `bin/srcds_smoke/scripted_moves_smoke.lua` | What the engine's PathFollower does with a bot player (nextbot_walker, made by the binary's |
| `bin/srcds_smoke/slots_smoke.lua` | nb2_debug's custom slots on a live server (B14): NextSoldier has claimed the first vacant addon |

## Experiments (9)

Each folder holds its scripts, a README and its results (`results/`, ignored by git).

| Experiment | Question | Status |
|---|---|---|
| `experiments/a13-bot-class-census/` | Which names does WetSands' `ws_bot_soldier` folder define, and how many callers does each have across sandcastle, this addon, wartactics and jaycemod's tests, before A-13 lifts its generic half into `lua/nextbots/nextsoldier_bot/`? | answered on indev (2026-12-17), before the lift: 97 names in the folder's five files |
| `experiments/api-docs-drift/` | How much of `docs/reference` repeats text the source already holds, what can drift between the pages, the source and the other descriptions of the API (README, CLAUDE.md, ARCHITECTURE.md, jaycemod's CLAUDE.md index) without `reference_check.py` noticing, and how much is left to write? | answered on indev at b205916 (2026-12-17) |
| `experiments/api-tables/` | Which tables in `lua/` that carry methods and are no export are public (a public function returns them, a port names them, a page of `docs/reference` reaches them) and which are private, and how many methods does each side hold (T-09 of `docs/api-authoring-plan.md`)? | answered at e333ef6 (2026-12-17) |
| `experiments/bot-player-scripted-moves/` | What does the engine's PathFollower do with a bot player (nextbot_walker, the binary's CreateBotPlayer) on a path segment that climbs a ladder, hops up a ledge, vaults an obstacle, or crosses a laid sprint jump? | answered (2026-12-17, engine build 27328237, linux64, gm_construct, 2271 areas) |
| `experiments/gmod-nextbot-players/` | In Lua on the server, how is a player made by GMod's own `player.CreateNextBot (name)` told apart from an engine bot (`player.CreateBot`, or the `bot` console command) and from a bot player NextBot2 drives (`player.CreateNextBot2`, which `nextbot2.player.Of (ply)` knows)? | answered (2026-12-17, engine build 27328237, linux64, gm_construct; the reader 2026-12-18) |
| `experiments/linux64-compute-live/` | On a live linux64 server, is GMod's path cost slot put back when the module closes, does `engine.ComputePath` price every kind of spec as `Path:Compute` with the native cost does, and is it faster? | answered (2026-12-13, build 27328237, gm_construct, 2271 areas) |
| `experiments/linux64-layout/` | Where does GMod's linux64 `server.so` put what the engine binding reads (vtable slots, entity fields, the Lua methods' functions), and how does GCC's code for them differ from MSVC's? | ? |
| `experiments/luals-examples/` | Does lua-language-server, given the meta the reference tool writes, check the pages' examples well enough to join CI, and at what cost? | answered (2026-12-17, at the commit that adds this folder): not yet |
| `experiments/unbound-engine-table/` | Does the unbound build of `gmsv_nextbot2`, opened under jaycemod's harness with no `server.so` to bind, publish the whole `nextbot2.engine` table, so that a native-pass Lua test could compare its names with the reference reader's (T-10 of `docs/api-authoring-plan.md`)? | answered (2026-12-17): no |
