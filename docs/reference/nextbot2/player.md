# nextbot2.player

**Realm:** server · **Source:** `lua/nextbot2/player.lua`

Bot players run by a Lua class. This module registers the classes, loads them from the
`nextbots/` folders, makes bots of them, and connects the game's hooks to each bot.

A bot's class is a table, registered by name, deriving from another by its `Base` field.
The root of them all is [`base_nextbot_player`](base-nextbot-player.md). Each bot has one
instance of its class, its **input controller**, and every method of an input controller is
called `(inputController, me, ...)` where `me` is the player. Nothing is stored on the
player entity.

For a walkthrough, see [A first bot player](../getting-started/first-bot-player.md), and for
a complete example, [Creating a player bot: a simple TTT bot](../guides/ttt-bot.md).

!!! note "Bot players need the binary module"
    A bot player's actions, keys and walks are run by the engine through `gmsv_nextbot2`.
    On a server where the module is missing, did not bind, or cannot follow a path, no bot
    player is made: [`Create`](#nextbot2playercreate-name-botname) returns `nil` and why, and
    [`Refused`](#nextbot2playerrefused) gives the reason beforehand.

A bot player's walk is the engine's: its path is searched for by NextBot2's native search and
followed by the engine's own `PathFollower`, which climbs ledges, vaults what the bot can jump
and makes laid sprint jumps. The follower never asks the bot to climb a ladder, so the drive
climbs the ladders on its path itself, up and down. A path the bot is stuck on for 3 s is
given up, and [`engine.PathOutcome`](engine.md#bot-players) says how each path ended.

## `player.CreateNextBot2 (botName, class)`

The short way to call [`nextbot2.player.Create`](#nextbot2playercreate-name-botname), beside
GMod's own `player.CreateNextBot`: the bot's name first, and the class optional.

| Parameter | Type | |
|---|---|---|
| `botName` | string | The player's name |
| `class` | string | A registered class. Default `"nextbot_walker"` |

**Returns** and **errors** as `nextbot2.player.Create` does.

```lua
local alice = player.CreateNextBot2 ("Alice")
local bob   = player.CreateNextBot2 ("Bob", "my_bot_class")
```

## `player.GetNextBots (bIncludeRegularNextBots)`

The bot players NextBot2 drives, beside GMod's own `player.GetBots`, on the server alone.
Every entry is a Player: no NPC is listed, and neither is a bot of the engine's own.

| Parameter | Type | |
|---|---|---|
| `bIncludeRegularNextBots` | boolean | Also list the players GMod's `player.CreateNextBot` made. Default `false` |

**Returns** a new list of players, which the caller may change. It is
[`nextbot2.player.NextBots`](#nextbot2playernextbots-bots-includeregular) over
`player.GetBots ()`.

**Errors** with `true` where the binary is missing or did not bind, naming why: nothing in
GMod's own Lua tells a NextBot player from an engine bot, and only the binary's
[`engine.IsNextBotPlayer`](engine.md#bot-players) reads it from the player's class.

```lua
for _, bot in ipairs (player.GetNextBots ()) do bot:Kill () end
```

<!-- reference: module nextbot2.player lua/nextbot2/player.lua -->

## Making bots

### `nextbot2.player.Create (name, botName)`

Makes a bot player of the class `name`, called `botName` in the game.

| Parameter | Type | |
|---|---|---|
| `name` | string | A registered class |
| `botName` | string | The player's name |

**Returns** the player; or `nil` and a string saying why: what
[`Refused`](#nextbot2playerrefused) answers, or [`NO_SLOT`](#constants) when the game made no
player.

**Errors** when the class, or a base of it, is not registered, or when no services are
installed.

The player is made by `nextbot2.engine.CreateBotPlayer`. It is a regular player: its team, spawn,
health and loadout are the gamemode's.

```lua
local bot, why = nextbot2.player.Create ("nextbot_walker", "Alice")
if not bot then print ("no bot: " .. why) end
```

### `nextbot2.player.Refused ()`

**Returns** why no bot player can be made on this server, a string, or `nil` where one can.
None can where:

- the binary module is not installed or did not bind (the reason is `nextbot2.engine`'s
  `refused`);
- the engine lacks `Insert` or `Drive`;
- the engine searches for no path (the reason is its
  [`ComputePathRefused`](engine.md#also-on-the-engine-table));
- the engine follows no path (the reason is its
  [`DrivePathRefused`](engine.md#also-on-the-engine-table));
- the engine measures no hull against the mesh (the reason is its
  [`HullClearanceRefused`](engine.md#also-on-the-engine-table)).

**Errors** when no services are installed.

A full server is not among them: only `Create` finds that out.

```lua
local why = nextbot2.player.Refused ()
if why then print ("this server runs no bot players: " .. why) end
```

### `nextbot2.player.Attach (ply, name)`

Makes an existing bot player a bot of the class `name`: it gets an input controller of its
own, whose `ClassName` is `name`, and the controller's `Initialize (ply)` runs.

| Parameter | Type | |
|---|---|---|
| `ply` | Player | A bot player made by `nextbot2.engine.CreateBotPlayer` |
| `name` | string | A registered class |

**Returns** `ply`.

**Errors** where [`Refused`](#nextbot2playerrefused) gives a reason, with that reason; when
the class, or a base of it, is not registered; and for a player made any other way (by
`player.CreateNextBot`, say), which the engine will not run actions on.

`Create` calls this. Call it yourself to take over a bot player something else made.

```lua
if nextbot2.player.Refused () then return end
local ply = nextbot2.engine.CreateBotPlayer ("Bob")
if IsValid (ply) then nextbot2.player.Attach (ply, "nextbot_walker") end
```

### `nextbot2.player.InputController (ply)`

**Returns** the bot's input controller, or `nil` for a player that is not one of this
module's bots. This is how an action, handed the player as `me`, reaches the bot's methods
and state.

```lua
local controller = nextbot2.player.InputController (me)
if controller and controller:IsAlive (me) then controller:RunCommand (me, "+duck") end
```

### `nextbot2.player.Of (ply)`

**Returns** the name of the class `ply` is a bot of, or `nil`.

```lua
if nextbot2.player.Of (ply) == "nextbot_walker" then print (ply:Nick () .. " is a walker") end
```

### `nextbot2.player.Driven ()`

**Returns** the bot players NextBot2 drives, in no particular order, as one array that is
kept until a bot starts or stops being driven. A loop over it builds no table, and
[`nextbot2.player.Iterator`](#nextbot2playeriterator) walks it. The array is shared: do not
change it, and copy it before a loop that removes bots.

```lua
for _, bot in ipairs (nextbot2.player.Driven ()) do print (bot:Nick ()) end
```

### `nextbot2.player.Iterator ()`

Walks the bot players NextBot2 drives, the players `player.GetNextBots ()` lists, in no
particular order, as GMod's `player.Iterator` walks the players. It returns `ipairs` over the
array [`Driven ()`](#nextbot2playerdriven) returns, so a loop builds no table. Do not start or
stop driving a bot inside a loop over it. The live NPCs are walked by
[`nextbot2.npc.Iterator ()`](npc.md#nextbot2npciterator), and both kinds by
[`nextbot2.Iterator ()`](npc.md#nextbot2iterator).

```lua
for _, bot in nextbot2.player.Iterator () do print (bot:Nick ()) end
```

### `nextbot2.player.NextBots (bots, includeRegular)`

**Returns** a new list of the players among `bots` that NextBot2 drives, in their order. With
`includeRegular`, the list also holds every other NextBot player among them: those GMod's own
`player.CreateNextBot` made, and those of no class. Only the binary tells those from a player of
the engine's own, by [`engine.IsNextBotPlayer`](engine.md#bot-players), so where it is missing,
did not bind or has no such reader, `includeRegular` is refused with an error naming why. This is what
[`player.GetNextBots`](#playergetnextbots-bincluderegularnextbots) asks of `player.GetBots ()`.

| Parameter | Type | |
|---|---|---|
| `bots` | table | A list of players |
| `includeRegular` | boolean | Whether GMod's own NextBot players are listed too. Default `false` |

## Classes

### `nextbot2.player.Register (name, class)`

Registers the table `class` under `name`. The class's `Base` field names the class it
derives from.

| Parameter | Type | |
|---|---|---|
| `name` | string | |
| `class` | table | Its fields and methods; `Base` names its base class |

**Returns** `class`.

**Errors** when `name` is not a string or `class` is not a table.

Registering a name again replaces the class: bots made afterwards use the new one, and
live bots do once [`Refresh`](#nextbot2playerrefresh-name) is called. A class file in a
`nextbots/` folder is registered for you, so you rarely call this directly.

!!! warning "Set `Base` yourself"
    A class with no `Base` field derives from nothing: `Get` links a class only to the
    base it names. Set `BOT.Base = nextbot2.player.ROOT_CLASS` (or another class's name) in
    every class.

### `nextbot2.player.IsRegistered (name)`

**Returns** whether a class is registered under `name`. `Get` raises an error for an
unknown name, so a class file that wants what its previous load left on the class asks
this first.

```lua
local previous = nextbot2.player.IsRegistered ("nextbot_jumper") and nextbot2.player.Get ("nextbot_jumper")
```

### `nextbot2.player.Get (name)`

**Returns** the class `name`, wired to read through to its base: its fields and methods,
and each of its profile tables (those listed in the class's `ProfileTables`) through to the
base's table of the same name.

**Errors** when the class or any base in its chain is not registered, or a class is its own
base.

A class may be loaded before its base; the chain is resolved here, when the class is used.

```lua
local Base = nextbot2.player.Get (nextbot2.player.ROOT_CLASS)

function BOT:OnSpawn (me)
	Base.OnSpawn (self, me)
	me:Give ("weapon_crowbar")
end
```

### `nextbot2.player.Refresh (name)`

Points every live bot of the class `name` at the class as it is registered now: each input
controller reads through to the new class, and its profile copies to the new class's
tables. What is the controller's own (its profile values, its `state`) is kept, and
`Initialize` does not run again.

**Returns** how many bots were refreshed.

`LoadClass` calls this, so reloading a class file reaches live bots.

## Loading class files

### `nextbot2.player.LoadFolders (loader, gamemode)`

Loads every class in the `nextbots/` folders.

| Parameter | Type | |
|---|---|---|
| `loader` | table | Answers [`LOADER`](#nextbot2playerloader): `Find (dir)` and `Include (path)` |
| `gamemode` | table | The gamemode's table (`FolderName`, `BaseClass`), as `gmod.GetGamemode ()` returns |

**Returns** the names loaded, in order.

Folders are read in the order [`Roots`](#nextbot2playerroots-gamemode) gives; within a
folder, classes load in name order. A later class of the same name replaces an earlier one.
NextBot2 calls this once, from the `Initialize` hook on the server, with GMod's `file.Find`
and `include`. Call it again to reload every class.

### `nextbot2.player.LoadClass (loader, root, name)`

Loads one class: runs its file with the global `BOT` set to a fresh table (whose `Folder`
is the class's path from the Lua root), registers the table under `name`, refreshes the
live bots of it, and puts `BOT` back as it was.

| Parameter | Type | |
|---|---|---|
| `loader` | table | Answers `LOADER` |
| `root` | string | A folder from the Lua root, ending in `/` (for instance `"nextbots/"`) |
| `name` | string | The class: `<root><name>.lua`, or the folder `<root><name>/` with an `init.lua` |

**Returns** the class.

**Errors** when the name is both a file and a folder, is neither, or is a folder without
`init.lua`.

```lua
-- reload one class while the server runs
nextbot2.player.LoadClass (
	{
		Find = function (dir) return file.Find (dir .. "*", "LUA") end,
		Include = include
	},
	"nextbots/",
	"nextbot_jumper"
)
```

### `nextbot2.player.Roots (gamemode)`

**Returns** the folders classes are read from, in order: `"nextbots/"` (every addon's
`lua/nextbots/`), then `<FolderName>/entities/nextbots/` for the gamemode's base chain, from
its outermost base down to the gamemode itself. So a derived gamemode's class replaces its
base's, and both replace an addon's.

## Services

### `nextbot2.player.Install (services)`

Installs what bot players reach the game through, and adds the game hooks that reach the
bots.

| Parameter | Type | |
|---|---|---|
| `services` | table | Answers [`SERVICES`](#nextbot2playerservices), and has an `Engine` table |

**Returns** `services`.

**Errors** when a service is missing or `Engine` is not a table.

NextBot2 installs GMod's own on the server as it loads, so you call this only to substitute
something (a test's fakes, a different way to create bot players). The installed services
are the module's field `current`.

The hooks it adds, all under the identifier [`HOOK_ID`](#constants): `StartCommand`,
`PlayerSpawn`, `EntityTakeDamage`, `DoPlayerDeath`, `PlayerHurt`, `PlayerDeath`, `Think`
and `EntityRemoved`. Each does nothing for a player that is not one of this module's bots.

### `nextbot2.player.SERVICES`

The port `Install` holds the services to. Each is a plain function (not a method):

| Service | Signature | What NextBot2 installs |
|---|---|---|
| `CreateBot` | `(name)` → a bot player, or `nil` | `nextbot2.engine.CreateBotPlayer`. Called only where `Refused` gives no reason |
| `Now` | `()` → the game's time | `CurTime` |
| `Angle` | `(pitch, yaw, roll)` → an Angle | `Angle` |
| `RunConCommand` | `(ply, name, args, argStr)` → whether a Lua console command ran | `concommand.Run` |
| `AddHook` | `(name, id, fn)` | `hook.Add` |

Beside them, `services.Engine` is `nextbot2.engine`, or a table whose `refused` field says
why it is not bound.

### `nextbot2.player.LOADER`

The port class files are read through:

| Method | Signature | |
|---|---|---|
| `Find` | `(dir)` → files, folders | What is in `dir`, a path from the Lua root ending in `/` (GMod: `file.Find (dir .. "*", "LUA")`) |
| `Include` | `(path)` | Runs a file (`include`) |

## Constants

| Name | Value | |
|---|---|---|
| `ROOT_CLASS` | `"base_nextbot_player"` | The class every class derives from in the end |
| `NO_SLOT` | `"the game made no player (no slot free)"` | What `Create` gives as its reason when the game made no player |
| `HOOK_ID` | `"nextbot2.player"` | The identifier the module's game hooks are added under |
| `FOLDER` | `"nextbots/"` | Where an addon's classes are, from the Lua root |
| `GAMEMODE_FOLDER` | `"/entities/nextbots/"` | Where a gamemode's classes are, under its own folder |
| `INIT` | `"init.lua"` | The file a folder class runs |
| `GLOBAL` | `"BOT"` | The global a class's file fills while it runs |

## Notes

- A class file runs on the server only. A class that draws something on clients sends its
  own client files from its `init.lua`, as any addon does.
- A bot removed from the game is forgotten on `EntityRemoved`, and its controller's
  `OnRemove (ent)` runs then.

## Components

<!-- reference: methods Player=nextbot2.player lua/nextbot2/player/components.lua -->

A bot player's locomotion, body and vision components are the engine's plain ones, which
answer nothing of their own. NextBot2 gives each a Lua table that answers for it, through
[`engine.OverrideComponent`](engine.md#bot-players). When the engine asks the component
something (a path follower's `Approach`, an action's `AimHeadTowards`), the table turns it
into what the bot means to do, kept on its input controller's `state`, from which its user
command is made each tick.

Each bot has its own table of each kind, reading through to its class's: its
`inputController` field is the bot's input controller, and
[`BOT:GetComponent (me, kind)`](base-nextbot-player.md#components) returns it. A method is
called `(component, ply, ...)` with what the engine passed. Answering `nil` leaves the call
to the engine's own component.

A class with tables of its own returns them from
[`BOT:ComponentClass (me, kind)`](base-nextbot-player.md#components), extending these:

```lua
local Body = setmetatable ({}, { __index = nextbot2.player.Body })

function BOT:ComponentClass (me, kind)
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
