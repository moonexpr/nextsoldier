# Console commands and convars

Every console command and convar the addon's Lua makes. Unless noted, commands are for
superadmins and the server console.

The contract of each command and convar (its help, and a convar's default and range) is
written in the source beside the code, and the site fills it in under each section. On GitHub,
where nothing is filled in, the page shows only the overview and the examples.

<!-- reference: console lua -->

## Convars

Each is archived. All are the server's but `nextbot2_smooth`, which each client sets for
itself. `nextbot2_clearance_ms` is what
[nextbot2.locomotion.clearance](locomotion.md#nextbot2locomotionclearance) may spend. Three
defaults are computed, and the table shows the code that computes each. Today
`nextbot2_path_budget_ms` is `2`, pursuit's `PATH_BUDGET` in milliseconds, and
`nextbot2_path_links` is `3000`, pursuit's `SEARCH_LINKS`, which `Path` carries as it carries the
rest of [nextbot2.extensions.pursuit](extensions.md#nextbot2extensionspursuit).
`nextbot2_clearance_ms` is `2`.

<!-- reference: rest console -->

## Bot players

The two commands of [`player_walker`](player-walker.md), which any gamemode can put in the
game:

```
nb2_walker_add Alice
nb2_walker_goto 120 -340 64
```

### `nb2_walker_add [NAME]`

<!-- reference: entry nb2_walker_add -->

### `nb2_walker_goto [X Y Z]`

<!-- reference: entry nb2_walker_goto -->

## The debug overlays

These five are for superadmins alone, and the server console is refused. Each superadmin has
their own subscription: what they draw is sent to them alone. Select an actor first, then turn on
the layers to draw:

```
nb2_debug_select
nb2_debug PATH VISION BEH
```

`COST`, `NAV`, `NOTES` and `MARKS` draw the selected actor alone. A custom slot (`GAME1`,
`ADDON1` to `ADDON3`) draws what the library that claimed it draws, and nothing while it is
vacant ([nextbot2.debug](debug.md#the-custom-slots)). The engine keeps a command's help from
its first registration, so `help nb2_debug` names no claim; `nb2_debug HELP` lists them as they
are now.

### `nb2_debug_select [INDEX | NAME]`

<!-- reference: entry nb2_debug_select -->

### `nb2_debug [LAYER... | ALL | OFF | HELP]`

<!-- reference: entry nb2_debug -->

### `nb2_debug_filter [TOKEN...]`

<!-- reference: entry nb2_debug_filter -->

### `nb2_behavior_print [INDEX]`

<!-- reference: entry nb2_behavior_print -->

### `nb2_dump`

<!-- reference: entry nb2_dump -->

## Step tracing

The steps a selected actor takes are recorded while tracked, and a watch raises an alert when a
step matches it. Their rules are [nextbot2.debug.trace](debug.md#nextbot2debugtrace).

```
nb2_select npc_pathfollower
nb2_track start loco
nb2_watch add locomotion stuck
nb2_report print 30
```

### `nb2_select [INDEX | CLASS | all]`

<!-- reference: entry nb2_select -->

### `nb2_track start [COMPONENT...] | stop | clear`

<!-- reference: entry nb2_track -->

### `nb2_watch add COMPONENT KIND [PATTERN] | state PATH | list | clear [ID]`

<!-- reference: entry nb2_watch -->

### `nb2_report [print | file] [SECONDS] [json]`

<!-- reference: entry nb2_report -->

### `nb2_probe X Y Z X Y Z [X Y Z...] | path`

<!-- reference: entry nb2_probe -->

### `nb2_routes record | stop | dump`

<!-- reference: entry nb2_routes -->

## Response rules and the path bench

`responserules_print` is for anyone. The other two are for superadmins and the server console.

### `responserules_reload`

<!-- reference: entry responserules_reload -->

### `responserules_print`

<!-- reference: entry responserules_print -->

### `ns_pathfollower_send fromX fromY fromZ toX toY toZ [seconds]`

<!-- reference: entry ns_pathfollower_send -->

The bench is [`npc_pathfollower`](npc-pathfollower.md).

## The engine's own

The engine's `nb_command <text>` reaches an actor's actions as the `OnCommandString` event,
and a bot player's class as
[`BOT:RunCommand`](base-nextbot-player.md#console-commands).
