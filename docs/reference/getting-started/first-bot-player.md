# A first bot player

A bot player is a real player in the game (it has a team, spawns, health and a loadout, all
the gamemode's) whose keys a Lua class presses. NextBot2 calls the class's instance the
bot player's **input controller**.

Use a bot player when the actor should be a player to the rest of the game: scored, killed
and respawned as players are. Use [an entity on base_nextbot2](first-nextbot.md) for
an NPC.

## The quickest bot player: nextbot_walker

NextBot2 ships one ready class, [`nextbot_walker`](../nextbot2/nextbot-walker.md), a bot player
that walks where it is sent. From the server console, or as a superadmin:

```
nb2_walker_add Alice
nb2_walker_goto
```

`nb2_walker_goto` with no arguments sends every walker to where you are looking. From Lua:

```lua
local bot, why = player.CreateNextBot2 ("Alice")
if bot then
	local controller = nextbot2.player.InputController (bot)
	controller:WalkTo (bot, Vector (0, 0, 0))
else
	print ("no bot: " .. why)
end
```

`CreateNextBot2` returns `nil` and the reason when no bot player was made: the binary module is missing or
did not bind, or the server has no free player slot.

## Writing a class

A class is one Lua file in a `nextbots/` folder: `lua/nextbots/` in an addon, or
`<gamemode>/entities/nextbots/` in a gamemode. NextBot2 loads every file there on the
server once the gamemode is up, with the global `BOT` set to the class's table, and
registers the class under the file's name. Nothing of it is sent to clients.

This bot player jumps every two seconds and answers a console command:

```lua
-- lua/nextbots/nextbot_jumper.lua
local Player = nextbot2.player
-- Every class names its base. The root of them all is "base_nextbot_player".
BOT.Base = Player.ROOT_CLASS

-- Only the profile values this class changes.
BOT.LocomotionDefaults = { RunSpeed = 320 }

-- How often it jumps, in seconds.
local JUMP_EVERY = 2

local Jumping = Action ("JumperJumping", "Action")

function Jumping:OnStart (me)
	self.nextJump = 0
	return self:Continue ()
end

-- me is the player. Its input controller is reached through nextbot2.player.
function Jumping:Update (me, interval)
	local now = CurTime ()
	if now >= self.nextJump then
		self.nextJump = now + JUMP_EVERY
		Player.InputController (me):SetVInputCmd (me, { buttons = { "jump" } })
	end
	return self:Continue ()
end

-- The first action the bot player runs, under its root.
function BOT:GetInitialAction (me) return Jumping:New () end

-- A console command run as the bot player: true when the class handled it.
function BOT:OnCommand (me, name, args, argStr)
	if name == "greet" then
		me:Say ("Hello, " .. (args [1] or "everyone"), false)
		return true
	end
end
```

Make one after the classes have loaded (they load in the `Initialize` hook):

```lua
concommand.Add ("jumper_add", function (ply)
	if IsValid (ply) and not ply:IsSuperAdmin () then return end
	local bot, why = nextbot2.player.Create ("nextbot_jumper", "Jumper")
	if not bot then
		print ("jumper_add: " .. why)
		return
	end
	nextbot2.player.InputController (bot):RunCommand (bot, "greet world")
end)
```

## What to know

**Every method takes the player.** An input controller's methods are all
`(self, me, ...)`: `self` is the input controller, `me` the player. Nothing is added to the
player entity itself, so GMod's own `Player` methods stay as they are.

**State lives on the input controller.** `self.state.loco`, `self.state.body` and
`self.state.vision` hold what the bot player means to do; each tick the class turns them into the
keys it presses ([`BOT:ComposeVInputCmd`](../nextbot2/base-nextbot-player.md#the-user-command)).
To press exact keys for one tick instead, give it a user command with
[`BOT:SetVInputCmd`](../nextbot2/base-nextbot-player.md#the-user-command), as above.

**The engine's questions reach the components.** When the engine asks a bot player's locomotion,
body or vision something (a path follower's `Approach`, an action's `AimHeadTowards`), NextBot2's
own tables answer and keep what it asks on that same state. A class with answers of its own returns its tables
from `BOT:GetComponentClass (me, kind)`, extending `nextbot2.player.Locomotion`,
`nextbot2.player.Body` or `nextbot2.player.Vision`
([the components](../nextbot2/player.md#components)).

**The game's hooks reach the class.** `PlayerSpawn`, `EntityTakeDamage`, `DoPlayerDeath`,
`PlayerHurt` and `PlayerDeath` arrive as `BOT:OnSpawn`, `BOT:OnInjured`, `BOT:OnKilled`,
`BOT:OnHurt` and `BOT:OnDied`. When you override one the base does work in (`OnSpawn`,
`OnInjured`, `OnKilled`), call the base's through:

```lua
function BOT:OnSpawn (me)
	Player.Get (Player.ROOT_CLASS).OnSpawn (self, me)
	me:Give ("weapon_pistol")
end
```

**The binary module is required.** A bot player needs `gmsv_nextbot2` bound on the server:
the engine runs its actions and walks it. Without it no bot player is made, so a class need not
check for it; report the reason `Create` returns, or ask
[`nextbot2.player.Refused`](../nextbot2/player.md#nextbot2playerrefused) first.

**Walking somewhere.** A path across the nav mesh is searched for and followed by the engine
(the base's `BOT:ComputePath`, then `BOT:DispatchVInputs` with the path in its commands, which give the
engine the body's measures once a life).
[nextbot2.locomotion](../nextbot2/locomotion.md#walking-a-bot-player-with-the-engines-follower)
shows the calls.

## Next

- [Creating a bot player: a simple TTT bot](../guides/ttt-bot.md): a complete worked example.
- [nextbot2.player](../nextbot2/player.md): registering classes and making bot players.
- [base_nextbot_player](../nextbot2/base-nextbot-player.md): every method and hook of the class.
- [nextbot2.player.vinputcmd](../nextbot2/vinputcmd.md): the user command's fields and buttons.
