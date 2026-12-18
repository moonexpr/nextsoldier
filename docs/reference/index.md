# NextBot2 and NextSoldier Lua API

**NextBot2** is a NextBot base for Garry's Mod: an entity base (`base_nextbot2`), a way to run
a bot *player* from a Lua class (`nextbot2.player`), and the libraries both stand on. Its
behaviours are actions the engine's own NextBot statechart runs, written in Lua.

**NextSoldier** is a soldier AI built on NextBot2: an entity base (`base_nextsoldier`) with
weapons, aim, factions and speech, and the squad behaviours above it.

This reference is for addon and gamemode developers who know GLua and GMod's stock NextBot
(`base_nextbot`) and want to build an actor on NextBot2 or use NextSoldier.

## Where to start

| If you want to | Read |
|---|---|
| Understand the pieces and their names | [What NextBot2 and NextSoldier are](getting-started/overview.md) |
| Know what loads where, and what the binary modules add | [How they load](getting-started/loading.md) |
| Run actors on your own gamemode | [The host a gamemode installs](getting-started/host.md) |
| Write an NPC | [A first NPC on base_nextbot2](getting-started/first-nextbot.md) |
| Write a bot player | [A first bot player](getting-started/first-bot-player.md) |
| Follow a complete worked example of a bot player | [Creating a bot player: a simple TTT bot](guides/ttt-bot.md) |
| Follow a complete worked example of an NPC, with latency handled | [Creating an NPC: a haunted doll](guides/haunted-doll.md) |
| Change where actors walk: by class, or on the map for a while | [Shaping routes: the cost calculator and nav annotations](guides/route-costs.md) |
| Inspect and debug an actor, or isolate one of its components | [Developer tools](getting-started/developer-tools.md) |
| Understand why bot player input is built as it is | [The input controller](architecture/input-controller.md) |
| Understand how the nav mesh is queried and searched | [Spatial operations on the nav mesh](architecture/spatial-mesh-operations.md) |
| Write a behaviour | [nextbot2.behavior.action](nextbot2/action.md) and [action_registry](nextbot2/action-registry.md) |

## How to read a page

Every function is written the way you call it, with the repository's Lua layout (a space
between a callee and its parentheses):

```lua
local bot = player.CreateNextBot2 ("Walker 1")
```

The block before a name is its **realm**, where it can be called, in the colours of Garry's
Mod's own wiki:

- <span class="realm realm-server"></span>**Server**: the server alone.
- <span class="realm realm-client"></span>**Client**: clients alone.
- <span class="realm realm-shared"></span>**Shared**: both.

The block is read from how the source loads the file that defines the name. Most of NextBot2 is
server only: clients never simulate an actor, so almost nothing is sent to them.

The sidebar has three collections of guides, with a glyph each: :fontawesome-solid-rocket: [Getting Started](getting-started/index.md), :fontawesome-solid-diagram-project: [Theory & Architecture](architecture/index.md) and :fontawesome-solid-flask: [Complete Examples](guides/index.md). Beside them are the **libraries** (tables of functions you call) and the
**entities** (classes you spawn or derive from, bot player classes among them) apart. An open
page lists its functions under it.

An entry's contract (its description, parameters and returns) is written in the source beside
the code, and the build fills it in under the entry. [Status](status.md) says what has been
checked on a running server, and lists each page with the sections and examples the build counts
on it.

A script in the repository (`.workbench/bin/reference_check.py`) holds every page to the source:
a name the source exports with no entry here, or an entry whose name is gone from the source,
fails it. It holds the examples too: every `lua` block compiles under LuaJIT, and every
`nextbot2`, `nextsoldier`, `ENT` and `BOT` name in it is a current export, called with as many
arguments as it takes.
