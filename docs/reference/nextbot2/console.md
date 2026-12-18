# Console commands and convars

Every console command and convar the addon's Lua makes. Unless noted, commands are for
superadmins and the server console.

!!! warning "Stub"
    This page lists every command and convar with a one-line description from the source.
    Each command's arguments are shown as the source's own usage line gives them; worked
    examples are not written yet.

<!-- reference: console lua -->

## Convars

| Name | Default | Realm | What |
|---|---|---|---|
| `nextbot2_path_budget_ms` | `nextbot2.extensions.pursuit.PATH_BUDGET` × 1000 | server, archived | What NextBot2 bots' path searches may spend together in one tick, in milliseconds; the rest wait a tick. 0 is no limit |
| `nextbot2_clearance_ms` | `2` | server, archived | What measuring bots' hulls against the nav mesh may take of one tick, in milliseconds ([nextbot2.locomotion.clearance](locomotion.md#nextbot2locomotionclearance)) |
| `nextbot2_path_links` | `SEARCH_LINKS` of pursuit | server, archived | The most links one NextBot2 path search prices before it gives up. 0 is no limit |
| `nextbot2_vision_pvs` | `1` | server, archived | Whether bots skip tracing toward what their PVS leaves out. 0 traces for all |
| `nextbot2_smooth` | `1` | client, archived | Draw NextBot2 bots moving every frame, a little behind, instead of in the engine's steps |
| `responserules_debug` | `0` | server, archived | 1 prints each line a speaker says by the response rules, and the rule that chose it |

## Bot players

| Name | What |
|---|---|
| `nb2_walker_add [name]` | Puts a [`nextbot_walker`](nextbot-walker.md) in the game, or says why none was made (no binary module, no free slot) |
| `nb2_walker_goto [x y z]` | Sends every walker to the point, or with no arguments to where the caller looks |

## The debug overlays

Each superadmin has their own subscription: what they draw is sent to them alone.

| Name | What |
|---|---|
| `nb2_debug_select [index]` | Selects the bot named, else the one under the crosshair |
| `nb2_debug [LAYER...\|ALL\|OFF\|HELP]` | Toggles overlay layers: `PATH`, `COST`, `BEHAVIOR`, `LOOK_AT`, `VISION`, `NAV`, `NOTES`, the custom slots `GAME1` and `ADDON1` to `ADDON3`, and `MARKS` (`COST`, `NAV`, `NOTES` and `MARKS` draw the selected bot alone). A custom slot draws what the library that claimed it draws, and nothing while it is vacant; `HELP` lists each claimed slot with its label and toggles nothing. The engine keeps a command's help from its first registration, so `help nb2_debug` names no claim. A prefix of a layer's name is enough; no argument turns all off |
| `nb2_debug_filter [token...]` | Limits the overlays to bots by class or entity index; no argument clears the filter |
| `nb2_behavior_print [index]` | Prints a bot's action stack to your console |
| `nb2_dump` | Writes the selected bot's last path search as JSON |

## Step tracing

| Name | What |
|---|---|
| `nb2_select [INDEX \| CLASS \| all]` | Selects the bot under your crosshair, else those named |
| `nb2_track start [COMPONENT...] \| stop \| clear` | Starts or stops recording the selected bots' steps, for all components or those named (`behavior`, `vision`, `locomotion`, `body`) |
| `nb2_watch add COMPONENT KIND [PATTERN] \| state PATH \| list \| clear [ID]` | Watches for a kind of step, or a value in a bot's state |
| `nb2_report [print \| file] [SECONDS] [json]` | Reports what was recorded, to the console or a file |
| `nb2_probe X Y Z X Y Z [X Y Z...] \| path` | Has a path follower walk the points, or each selected bot's path, and report its findings as steps |
| `nb2_routes record \| stop \| dump` | Records the selected bots' path searches and writes them to `data/` |

## Response rules and the path bench

| Name | What |
|---|---|
| `responserules_reload` | Reads the response rules (`scripts/responserules/`) again |
| `responserules_print` | Prints the response rules as loaded. Its exact output was not determined |
| `ns_pathfollower_send fromX fromY fromZ toX toY toZ [seconds]` | Sends an [`npc_pathfollower`](npc-pathfollower.md) from one point to another; it reports its route when it arrives or its time is out |

## The engine's own

The engine's `nb_command <text>` reaches a bot's actions as the `OnCommandString` event,
and a bot player's class as
[`BOT:RunCommand`](base-nextbot-player.md#console-commands).
