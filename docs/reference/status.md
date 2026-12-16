# Status

This reference is begun, not finished. Every public module, entity and bot player class has
a page that lists every name it exports. The pages a newcomer needs first are written in
full; the rest are stubs.

- **Full**: each entry has a description, its parameters and returns, and an example.
- **Stub**: each entry has its signature and a one-line description taken from the source.

## Full pages (14)

| Page | |
|---|---|
| [What NextBot2 and NextSoldier are](getting-started/overview.md) | Getting started |
| [How they load](getting-started/loading.md) | Getting started |
| [The host a gamemode installs](getting-started/host.md) | Getting started |
| [A first bot on base_nextbot2](getting-started/first-nextbot.md) | Getting started |
| [A first bot player](getting-started/first-bot-player.md) | Getting started |
| [nextbot2.host](nextbot2/host.md) | NextBot2 |
| [nextbot2.bots](nextbot2/bots.md) | NextBot2 |
| [nextbot2.player](nextbot2/player.md) | NextBot2 |
| [base_nextbot_player](nextbot2/base-nextbot-player.md) | NextBot2 |
| [nextbot2.player.usercmd and commands](nextbot2/usercmd.md) | NextBot2 |
| [nextbot2.behavior.action](nextbot2/action.md) | NextBot2 |
| [action_registry](nextbot2/action-registry.md) | NextBot2 |
| [base_nextbot2](nextbot2/base-nextbot2.md) | NextBot2 |
| [nextsoldier.host](nextsoldier/host.md) | NextSoldier |

On `base_nextbot2` and `base_nextbot_player`, the methods a class is most likely to call or
override have a section each; the remaining methods are in tables with a full sentence
each, not a section of their own.

## Guides (2)

Each is built round a complete example addon in the repository's `examples/` folder, and
quotes its files; the check fails when a quoted listing no longer matches its file.

| Page | Example | Tested |
|---|---|---|
| [Creating a player bot: a simple TTT bot](guides/ttt-bot.md) | `examples/nextbot2_ttt_bot/` | Its choice of whom to fight, under LuaJIT (11 tests). **Not yet run in game** |
| [Creating an NPC: a haunted doll](guides/haunted-doll.md) | `examples/nextbot2_haunted_doll/` | Its rules, under LuaJIT (32 tests). **Not yet run in game**; its latency handling needs `net_fakelag` and two clients |

## Stub pages (20)

| Page | |
|---|---|
| [nextbot2.world](nextbot2/world.md) | NextBot2 |
| [nextbot2.body](nextbot2/body.md) | NextBot2 |
| [nextbot2.locomotion](nextbot2/locomotion.md) | NextBot2. The section on the engine's follower is written out |
| [Extensions to navmesh and Path](nextbot2/extensions.md) | NextBot2 |
| [nextbot2.senses](nextbot2/senses.md) | NextBot2 |
| [nextbot2.behavior](nextbot2/behavior.md) | NextBot2 |
| [nextbot2.components](nextbot2/components.md) | NextBot2 |
| [nextbot2.player.actors](nextbot2/player-actors.md) | NextBot2 |
| [nextbot_walker](nextbot2/nextbot-walker.md) | NextBot2 |
| [nextbot2.engine](nextbot2/engine.md) | NextBot2 |
| [nextbot_cscanner](nextbot2/nextbot-cscanner.md) | NextBot2 |
| [Other entities](nextbot2/other-entities.md) | NextBot2 |
| [Console commands and convars](nextbot2/console.md) | NextBot2 |
| [nextbot2.debug](nextbot2/debug.md) | NextBot2 |
| [base_nextsoldier](nextsoldier/base-nextsoldier.md) | NextSoldier |
| [nextsoldier.body](nextsoldier/body.md) | NextSoldier |
| [nextsoldier.locomotion](nextsoldier/locomotion.md) | NextSoldier |
| [nextsoldier.behavior](nextsoldier/behavior.md) | NextSoldier |
| [nextsoldier.squad](nextsoldier/squad.md) | NextSoldier |
| [nextsoldier.engine](nextsoldier/engine.md) | NextSoldier |

## What to know before relying on a page

- **Examples have not been run in the game.** They are written against the source. Treat
  one as a sketch to check, and report one that does not work.
- **Being removed.** `nextbot2.locomotion.path_delegate`, `nextbot2.locomotion.nav_route`,
  the convars `nb2_walker_follow_engine` and `ns_bots_follow_engine`, and the Lua-only
  fallback for bot players on a server without the binary module are being retired. They
  are listed and marked where the source still has them, and not documented in depth.
- **"Not determined".** Where a page says something was not determined from the source, it
  was left unsaid instead of guessed. Where a stub says a description was "read from its
  name", the source has no comment on that export.
- **Methods of returned objects.** Stub pages list each module's exports. The methods of
  the objects those exports return (a vision, an order, a battery) are listed only where
  the module's own header describes them.

## How the reference is kept honest

`.workbench/bin/reference_check.py` reads the exported names from the source and compares
them with these pages:

- for a Lua module, every global it defines after its `module (...)` line;
- for an entity or a bot player class, every `ENT` or `BOT` method and field defined at
  the top level of its files;
- for `nextbot2.engine`, every name in the Rust table that registers its functions;
- for the console, every command and convar made with a literal name, and the keys of the
  command tables.

It also holds every listing a guide quotes to the example file it is quoted from.

It fails, listing each, when the source exports a name with no entry here, when an entry's
name is no longer in the source, and when a module, entity or class has no page at all.
The workflow that builds this site runs it first.

Not covered by the check: `nextsoldier.engine` (its functions are registered one by one in
Rust), the few `nextbot2.engine` functions registered outside its table, the binary's
`nextbot2.locomotion.path_cost`, and the port methods and object methods shown in tables
that are not headed "Name".
