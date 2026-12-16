# How they load

## The order

The addon's autorun file, `lua/autorun/nextsoldier.lua`, runs on both realms before any
gamemode or entity file:

```lua
include ("foundation/sh_init.lua")   -- the base library
include ("nextbot2/sh_init.lua")     -- NextBot2
include ("nextsoldier/sh_init.lua")  -- NextSoldier
nextsoldier.host.Install (nextsoldier.host.DEFAULT)
```

1. **foundation** loads (its globals such as `core.port` and `generator.state_chart`).
2. **NextBot2** loads. On a server with the binary module installed it first runs
   `require ("nextbot2")`, which publishes `nextbot2.engine`. Then it loads
   `action_registry` and its own collections, one file at a time.
3. **NextSoldier** loads. On a server with its binary module installed it first runs
   `require ("nextsoldier")`, which publishes `nextsoldier.engine`.
4. A **default host** is installed, so a bot works on any gamemode. A gamemode with its own
   answers installs its host later, as it loads. See
   [The host a gamemode installs](host.md).
5. On the server, once the gamemode is up (the `Initialize` hook), NextBot2 loads the
   **bot player classes** from every `nextbots/` folder and adds the `nb2_walker_*` console
   commands.

Because all of this happens in autorun, your entity files and gamemode files can read
`nextbot2` and `nextsoldier` as they load.

## What runs where

| Realm | What loads |
|---|---|
| Server | Everything |
| Client | `nextbot2.host`, `nextbot2.body.gaze`, `nextbot2.body.noise`, `nextbot2.behavior` (the event and query names only), `nextbot2.debug.model` and the debug layer's wire and view, `nextsoldier.host`, and the client files of the entities |

Clients never simulate a bot, so nothing else is sent to them. A reference page says
"Server" or "Shared" at its top; calling a server module on a client is a `nil` index.

## The binary modules

Both are optional to *load*, but parts of the API need them.

| Module | Publishes | Without it |
|---|---|---|
| `gmsv_nextbot2` | [`nextbot2.engine`](../nextbot2/engine.md), `player.CreateNextBot2`, a native `nextbot2.body.attention`, `nextbot2.locomotion.path_cost` | `base_nextbot2` entities refuse to spawn, and no bot player is made |
| `gmsv_nextsoldier` | [`nextsoldier.engine`](../nextsoldier/engine.md) | Its native action kinds and path walkers are absent |

`require` only runs where `util.IsBinaryModuleInstalled` says the module is there, so a
server without them loads without error. They bind on win64 and linux64 (GMod's x86-64
branch) servers; on any other, `nextbot2.engine` is refused.

### Checking whether the engine is bound

The binary checks the running game's layout as it opens. When something does not match, it
leaves the game untouched and publishes a table that says why:

```lua
local engine = nextbot2.engine

if not engine then
	print ("gmsv_nextbot2 is not installed")
elseif engine.refused then
	print ("nextbot2.engine did not bind: " .. engine.refused)
else
	print ("nextbot2.engine is bound")
end
```

`base_nextbot2` does this check itself in `ENT:Initialize` and removes a bot it cannot run,
printing the reason. For bot players, [`nextbot2.player.Refused
()`](../nextbot2/player.md#nextbot2playerrefused) gives the reason, or `nil` where they can be
made; `nextbot2.player.Create` returns `nil` and the same reason. A bot player's class need
not check: no bot is made of it where the engine cannot run one.

## Load order inside your own addon

- **An entity** on `base_nextbot2`: nothing to do. Set `ENT.Base = "base_nextbot2"`.
- **A bot player class**: put its file in `lua/nextbots/` (an addon) or
  `<gamemode>/entities/nextbots/` (a gamemode). NextBot2 finds and loads it. See
  [A first bot player](first-bot-player.md).
- **An action** registered with `action_registry`: register it from a server file that runs
  at load (an entity's `init.lua`, a bot class's file, or your own autorun server file).
  Classes need not be registered in order: one whose base is not registered yet waits
  for it.
- **A host**: install it as your gamemode loads, before any bot is made.
