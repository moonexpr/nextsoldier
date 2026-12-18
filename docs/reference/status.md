# Status

This reference is begun, not finished. Every public module, entity and bot player class has
a page that lists every name it exports. The pages a newcomer needs first are written in
full; the rest are stubs.

- **Full**: each entry has a description, its parameters and returns, and an example.
- **Stub**: each entry has its signature and a one-line description taken from the source.

## Full pages (31)

| Page | |
|---|---|
| [What NextBot2 and NextSoldier are](getting-started/overview.md) | Getting started |
| [How they load](getting-started/loading.md) | Getting started |
| [The host a gamemode installs](getting-started/host.md) | Getting started |
| [A first bot on base_nextbot2](getting-started/first-nextbot.md) | Getting started |
| [A first bot player](getting-started/first-bot-player.md) | Getting started |
| [nextbot2.host](nextbot2/host.md) | NextBot2 |
| [nextbot2.locomotion](nextbot2/locomotion.md) | NextBot2 |
| [nextbot2.world](nextbot2/world.md) | NextBot2 |
| [nextbot2.behavior](nextbot2/behavior.md) | NextBot2 |
| [nextbot2.body](nextbot2/body.md) | NextBot2 |
| [nextbot2.components](nextbot2/components.md) | NextBot2 |
| [nextbot2.npc](nextbot2/npc.md) | NextBot2 |
| [nextbot2.debug](nextbot2/debug.md) | NextBot2 |
| [Console commands and convars](nextbot2/console.md) | NextBot2 |
| [nextbot2.player](nextbot2/player.md) | NextBot2 |
| [nextbot2.engine](nextbot2/engine.md) | NextBot2 |
| [base_nextbot_player](nextbot2/base-nextbot-player.md) | NextBot2 |
| [nextbot2.player.usercmd and commands](nextbot2/usercmd.md) | NextBot2 |
| [nextbot2.behavior.action](nextbot2/action.md) | NextBot2 |
| [action_registry](nextbot2/action-registry.md) | NextBot2 |
| [nextbot_cscanner](nextbot2/nextbot-cscanner.md) | NextBot2 |
| [npc_pathfollower](nextbot2/npc-pathfollower.md) | NextBot2 |
| [base_nextbot2](nextbot2/base-nextbot2.md) | NextBot2 |
| [nextsoldier.host](nextsoldier/host.md) | NextSoldier |
| [nextsoldier.engine](nextsoldier/engine.md) | NextSoldier |
| [nextsoldier.locomotion](nextsoldier/locomotion.md) | NextSoldier |
| [nextsoldier.behavior](nextsoldier/behavior.md) | NextSoldier |
| [nextsoldier.squad](nextsoldier/squad.md) | NextSoldier |
| [nextsoldier.body](nextsoldier/body.md) | NextSoldier |
| [base_nextsoldier](nextsoldier/base-nextsoldier.md) | NextSoldier |
| [nextsoldier_bot](nextsoldier/nextsoldier-bot.md) | NextSoldier |

On `base_nextbot2` and `base_nextbot_player`, the methods a class is most likely to call or
override have a section each; the remaining methods are in tables with a full sentence
each, not a section of their own.

## Guides (2)

Each is built round a complete example addon in the repository's `examples/` folder, and
quotes its files; the check fails when a quoted listing no longer matches its file.

| Page | Example | Tested |
|---|---|---|
| [Creating a player bot: a simple TTT bot](guides/ttt-bot.md) | `examples/nextbot2_ttt_bot/` | Its listings against its files |
| [Creating an NPC: a haunted doll](guides/haunted-doll.md) | `examples/nextbot2_haunted_doll/` | Its listings against its files |
| [Shaping routes: the cost calculator and nav annotations](guides/route-costs.md) | `examples/nextbot2_route_courier/` | Its listings against its files |

## Stub pages (5)

| Page | |
|---|---|
| [Extensions to navmesh and Path](nextbot2/extensions.md) | NextBot2 |
| [nextbot2.vision](nextbot2/vision.md) | NextBot2 |
| [nextbot_walker](nextbot2/nextbot-walker.md) | NextBot2 |
| [info_annotator](nextbot2/info-annotator.md) | NextBot2 |
| [func_nav_prerequisite](nextbot2/func-nav-prerequisite.md) | NextBot2 |

## What to know before relying on a page

- **Bot players need the binary module.** None is made without it
  ([`nextbot2.player.Refused`](nextbot2/player.md#nextbot2playerrefused)). On a linux64
  server, walking them along paths has been checked live on one map only, `ctf_2fort`.
- **"Not determined".** Where a page says something was not determined from the source, it
  was left unsaid instead of guessed. Where a stub says a description was "read from its
  name", the source has no comment on that export.
- **Methods of returned objects.** Stub pages list each module's exports. The methods of
  the objects those exports return (a vision) are listed only where
  the module's own header describes them.

## How the reference is kept honest

`.workbench/bin/reference_check.py` reads the exported names from the source and compares
them with these pages:

- for a Lua module, every global it defines after its `module (...)` line;
- for an entity or a bot player class, every `ENT` or `BOT` method and field defined at
  the top level of its files;
- for `nextbot2.engine`, every name in the Rust table that registers its functions, every
  function and refusal field registered one by one beside it, and the methods of the handles
  its functions give;
- for `nextsoldier.engine` and `nextbot2.locomotion.path_cost`, every function and refusal
  field its Rust source registers one by one;
- for a handle of the binary's (a body's clearance), every method of its Rust table;
- for the console, every command and convar made with a literal name, and the keys of the
  command tables.

It also holds every listing a guide quotes to the example file it is quoted from.

On a contracted page (so far `nextbot2.world`, `nextbot2.behavior`, `nextbot2.host`,
`nextbot2.engine` and `nextsoldier.engine`), the source owns each export's contract: its description, parameters and
returns are annotations beside its code, the check fails where one lacks any of them, and the
site fills them into the page as it is built. The methods of the objects and ports those pages name are held the same way.

It fails, listing each, when the source exports a name with no entry here, when an entry's
name is no longer in the source, and when a module, entity or class has no page at all.
The workflow that builds this site runs it first.

Not covered by the check: the four `nextbot2.engine` functions of a hull's clearance
(`HullClearance`, `ReadNavAreas`, `MeasureClearances`, `ForgetClearances`), and, on the pages not
yet contracted, the port
methods and object methods shown in tables that are not headed "Name".
