# nextbot2.player

**Realm:** server · **Source:** `lua/nextbot2/player.lua`

Bot players run by a Lua class. This module registers the classes, loads them from the
`nextbots/` folders, makes bot players of them, and connects the game's hooks to each bot player.

A bot player's class is a table, registered by name, deriving from another by its `Base` field.
The root of them all is [`base_nextbot_player`](base-nextbot-player.md). Each bot player has one
instance of its class, its **input controller**, and every method of an input controller is
called `(inputController, me, ...)` where `me` is the player. Nothing is stored on the
player entity.

For a walkthrough, see [A first bot player](../getting-started/first-bot-player.md), and for
a complete example, [Creating a bot player: a simple TTT bot](../guides/ttt-bot.md).

!!! note "Bot players need the binary module"
    A bot player's actions, keys and walks are run by the engine through `gmsv_nextbot2`.
    On a server where the module is missing, did not bind, or cannot follow a path, no bot player
    player is made: [`Create`](#nextbot2playercreate-name-botname) returns `nil` and why, and
    [`Refused`](#nextbot2playerrefused) gives the reason beforehand.

A bot player's walk is the engine's: its path is searched for by NextBot2's native search and
followed by the engine's own `PathFollower`, which climbs ledges, vaults what the bot player can jump
and makes laid sprint jumps. The follower never asks the bot player to climb a ladder, so its
dispatched VInputs climb the ladders on its path themselves, up and down. A path the bot player is stuck on for 3 s is
given up, and [`engine.PathOutcome`](engine.md#bot-players) says how each path ended.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## GMod's player library

NextBot2 adds two functions to GMod's `player` library on the server, beside its own
`player.CreateNextBot` and `player.GetBots`.

<!-- reference: methods player lua/nextbot2/sh_init.lua -->

### player.CreateNextBot2 (botName, class)

<!-- reference: entry player.CreateNextBot2 -->

```lua
local alice = player.CreateNextBot2 ("Alice")
local bob   = player.CreateNextBot2 ("Bob", "my_bot_class")
```

### player.GetNextBots (bIncludeRegularNextBots)

<!-- reference: entry player.GetNextBots -->

Nothing in GMod's own Lua tells a NextBot player from an engine bot player, so only the binary's
[`engine.IsNextBotPlayer`](engine.md#bot-players) can list GMod's own, reading it from the
player's class.

```lua
for _, bot in ipairs (player.GetNextBots ()) do bot:Kill () end
```

<!-- reference: module nextbot2.player lua/nextbot2/player.lua -->

## Making bot players

### `nextbot2.player.Create (name, botName)`

<!-- reference: entry nextbot2.player.Create -->

```lua
local bot, why = nextbot2.player.Create ("nextbot_walker", "Alice")
if not bot then print ("no bot: " .. why) end
```

### `nextbot2.player.Refused ()`

<!-- reference: entry nextbot2.player.Refused -->

```lua
local why = nextbot2.player.Refused ()
if why then print ("this server runs no bot players: " .. why) end
```

### `nextbot2.player.Attach (ply, name)`

<!-- reference: entry nextbot2.player.Attach -->

```lua
if nextbot2.player.Refused () then return end
local ply = nextbot2.engine.CreateBotPlayer ("Bob")
if IsValid (ply) then nextbot2.player.Attach (ply, "nextbot_walker") end
```

### `nextbot2.player.InputController (ply)`

<!-- reference: entry nextbot2.player.InputController -->

```lua
local controller = nextbot2.player.InputController (me)
if controller and controller:IsAlive (me) then controller:RunCommand (me, "+duck") end
```

### `nextbot2.player.Of (ply)`

<!-- reference: entry nextbot2.player.Of -->

```lua
if nextbot2.player.Of (ply) == "nextbot_walker" then print (ply:Nick () .. " is a walker") end
```

### `nextbot2.player.Driven ()`

<!-- reference: entry nextbot2.player.Driven -->

Copy the array before a loop that removes bot players.

```lua
for _, bot in ipairs (nextbot2.player.Driven ()) do print (bot:Nick ()) end
```

### `nextbot2.player.Iterator ()`

<!-- reference: entry nextbot2.player.Iterator -->

Do not start or stop driving a bot player inside a loop over it. The live NPCs are walked by
[`nextbot2.npc.Iterator ()`](npc.md#nextbot2npciterator), and both kinds by
[`nextbot2.Iterator ()`](npc.md#nextbot2iterator).

```lua
for _, bot in nextbot2.player.Iterator () do print (bot:Nick ()) end
```

## Classes

### `nextbot2.player.Register (name, class)`

<!-- reference: entry nextbot2.player.Register -->

!!! warning "Set `Base` yourself"
    A class with no `Base` field derives from nothing. Set `BOT.Base = nextbot2.player.ROOT_CLASS`
    (or another class's name) in every class.

### `nextbot2.player.IsRegistered (name)`

<!-- reference: entry nextbot2.player.IsRegistered -->

```lua
local previous = nextbot2.player.IsRegistered ("nextbot_jumper") and nextbot2.player.Get ("nextbot_jumper")
```

### `nextbot2.player.Get (name)`

<!-- reference: entry nextbot2.player.Get -->

```lua
local Base = nextbot2.player.Get (nextbot2.player.ROOT_CLASS)

function BOT:OnSpawn (me)
	Base.OnSpawn (self, me)
	me:Give ("weapon_crowbar")
end
```

### `nextbot2.player.LoadClass (loader, root, name)`

<!-- reference: entry nextbot2.player.LoadClass -->

A class is reloaded while the server runs by loading it again:

```lua
nextbot2.player.LoadClass (
	{
		Find = function (dir) return file.Find (dir .. "*", "LUA") end,
		Include = include
	},
	"nextbots/",
	"nextbot_jumper"
)
```

## Services

### `nextbot2.player.SERVICES`

<!-- reference: entry nextbot2.player.SERVICES -->

Its services are listed under [The services](#the-services).

### `nextbot2.player.LOADER`

<!-- reference: entry nextbot2.player.LOADER -->

Its functions are listed under [The loader](#the-loader).

### The rest of the module

<!-- reference: rest nextbot2.player -->

### The services

<!-- reference: port nextbot2.player.SERVICES lua/nextbot2/player.lua -->

Each is a plain function, called with no receiver.

<!-- reference: rest nextbot2.player.SERVICES -->

### The loader

<!-- reference: port nextbot2.player.LOADER lua/nextbot2/player.lua -->

<!-- reference: rest nextbot2.player.LOADER -->

<!-- reference: none -->

## Notes

- A class file runs on the server only. A class that draws something on clients sends its
  own client files from its `init.lua`, as any addon does.
- A bot player removed from the game is forgotten on `EntityRemoved`, and its controller's
  `OnRemove (ent)` runs then.

## Components

<!-- reference: methods Player=nextbot2.player lua/nextbot2/player/components.lua -->

A bot player's locomotion, body and vision components are the engine's plain ones, which
answer nothing of their own. NextBot2 gives each a Lua table that answers for it, through
[`engine.OverrideComponent`](engine.md#bot-players). When the engine asks the component
something (a path follower's `Approach`, an action's `AimHeadTowards`), the table turns it
into what the bot player means to do, kept on its input controller's `state`, from which its user
command is made each tick.

Each bot player has its own table of each kind, reading through to its class's: its
`inputController` field is the bot player's input controller, and
[`BOT:GetComponent (me, kind)`](base-nextbot-player.md#components) returns it. A method is
called `(component, ply, ...)` with what the engine passed. Answering `nil` leaves the call
to the engine's own component.

A class with tables of its own returns them from
[`BOT:GetComponentClass (me, kind)`](base-nextbot-player.md#components), extending these:

```lua
local Body = setmetatable ({}, { __index = nextbot2.player.Body })

function BOT:GetComponentClass (me, kind)
	if kind == "body" then return Body end
	return nextbot2.player.COMPONENTS [kind]
end
```

### `nextbot2.player.Locomotion`

<!-- reference: entry nextbot2.player.Locomotion -->

### `nextbot2.player.Body`

<!-- reference: entry nextbot2.player.Body -->

Its posture and arousal are NextBot's numbers: `Body.STAND`, `Body.CROUCH`, `Body.SIT`,
`Body.CRAWL` and `Body.LIE`, and `Body.NEUTRAL`, `Body.ALERT` and `Body.INTENSE`.

### `nextbot2.player.Vision`

<!-- reference: entry nextbot2.player.Vision -->

### `nextbot2.player.COMPONENTS`

<!-- reference: entry nextbot2.player.COMPONENTS -->
