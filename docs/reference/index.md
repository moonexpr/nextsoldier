# NextBot2 and NextSoldier Lua API

**NextBot2** is a NextBot base for Garry's Mod: an entity base (`base_nextbot2`), a way to run
a bot *player* from a Lua class (`nextbot2.player`), and the libraries both stand on. Its
behaviours are actions the engine's own NextBot statechart runs, written in Lua.

**NextSoldier** is a soldier AI built on NextBot2: an entity base (`base_nextsoldier`) with
weapons, aim, factions and speech, and the squad behaviours above it.

This reference is for addon and gamemode developers who know GLua and GMod's stock NextBot
(`base_nextbot`) and want to build a bot on NextBot2 or use NextSoldier.

## Where to start

| If you want to | Read |
|---|---|
| Understand the pieces and their names | [What NextBot2 and NextSoldier are](getting-started/overview.md) |
| Know what loads where, and what the binary modules add | [How they load](getting-started/loading.md) |
| Run bots on your own gamemode | [The host a gamemode installs](getting-started/host.md) |
| Write an NPC | [A first bot on base_nextbot2](getting-started/first-nextbot.md) |
| Write a bot that is a player | [A first bot player](getting-started/first-bot-player.md) |
| Follow a complete worked example of a bot player | [Creating a player bot: a simple TTT bot](guides/ttt-bot.md) |
| Follow a complete worked example of an NPC, with latency handled | [Creating an NPC: a haunted doll](guides/haunted-doll.md) |
| Write a behaviour | [nextbot2.behavior.action](nextbot2/action.md) and [action_registry](nextbot2/action-registry.md) |

## How to read a page

Every function is written the way you call it, with the repository's Lua layout (a space
between a callee and its parentheses):

```lua
local bot = nextbot2.player.Create ("nextbot_walker", "Walker 1")
```

Each page says which **realm** its module runs in. Most of NextBot2 is server only: clients
never simulate a bot, so almost nothing is sent to them.

Pages come in two states, and each says which it is at its top:

- **Full**: every entry has a description, parameters, returns and an example.
- **Stub**: every exported name is listed with its signature and a one-line description
  from the source, and nothing more yet.

[Status](status.md) lists which pages are which. A script in the repository
(`.workbench/bin/reference_check.py`) holds every page to the source: a name the source
exports with no entry here, or an entry whose name is gone from the source, fails it.
