# A first bot player

A bot player is a real player in the game (it has a team, spawns, health and a loadout, all
the gamemode's) whose keys a Lua class presses. NextBot2 calls the class's instance the
bot's **input controller**.

Use a bot player when the bot should be a player to the rest of the game: scored, killed
and respawned as players are. Use [an entity on base_nextbot2](first-nextbot.md) for
an NPC.

## The quickest bot: nextbot_walker

NextBot2 ships one ready class, [`nextbot_walker`](../nextbot2/nextbot-walker.md), a bot
that walks where it is sent. From the server console, or as a superadmin:

```
nb2_walker_add Alice
nb2_walker_goto
```

`nb2_walker_goto` with no arguments sends every walker to where you are looking. From Lua:

```lua
local bot = nextbot2.player.Create ("nextbot_walker", "Alice")
if bot then
	local controller = nextbot2.player.InputController (bot)
	controller:WalkTo (bot, Vector (0, 0, 0))
end
```

`Create` returns `nil` when the server has no free player slot.

## Writing a class

A class is one Lua file in a `nextbots/` folder: `lua/nextbots/` in an addon, or
`<gamemode>/entities/nextbots/` in a gamemode. NextBot2 loads every file there on the
server once the gamemode is up, with the global `BOT` set to the class's table, and
registers the class under the file's name. Nothing of it is sent to clients.

This bot jumps every two seconds and answers a console command:

```lua
-- lua/nextbots/nextbot_jumper.lua
local Player = nextbot2.player
local Action = nextbot2.behavior.action

-- Every class names its base. The root of them all is "base_nextbot_player".
BOT.Base = Player.ROOT_CLASS

-- Only the profile values this class changes.
BOT.LocomotionDefaults = { RunSpeed = 320 }

-- How often it jumps, in seconds.
local JUMP_EVERY = 2

local Jumping = Action.Extend ("JumperJumping")

function Jumping:OnStart (me)
	self.nextJump = 0
	return self:Continue ()
end

-- me is the player. Its input controller is reached through nextbot2.player.
function Jumping:Update (me, interval)
	local now = CurTime ()
	if now >= self.nextJump then
		self.nextJump = now + JUMP_EVERY
		Player.InputController (me):SetUserCmd (me, { buttons = { "jump" } })
	end
	return self:Continue ()
end

-- The first action the bot runs, under its root.
function BOT:InitialAction (me) return Jumping:New () end

-- A console command run as the bot: true when the class handled it.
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
	local bot = nextbot2.player.Create ("nextbot_jumper", "Jumper")
	if not bot then return end
	nextbot2.player.InputController (bot):RunCommand (bot, "greet world")
end)
```

## What to know

**Every method takes the player.** An input controller's methods are all
`(self, me, ...)`: `self` is the input controller, `me` the player. Nothing is added to the
player entity itself, so GMod's own `Player` methods stay as they are.

**State lives on the input controller.** `self.state.loco`, `self.state.body` and
`self.state.vision` hold what the bot means to do; each tick the class turns them into the
keys it presses ([`BOT:ComposeUserCmd`](../nextbot2/base-nextbot-player.md#the-user-command)).
To press exact keys for one tick instead, give it a user command with
[`BOT:SetUserCmd`](../nextbot2/base-nextbot-player.md#the-user-command), as above.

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
the engine runs its actions and walks it. The source still has a Lua-only fallback (a plain
bot player whose root action is updated from Lua, `self.state.unbound` holding the reason),
but it is being removed and runs neither `BOT:InitialAction` nor any path. Do not build on
it: check `self.state.unbound` in `BOT:Initialize` and refuse to run, as the
[TTT bot guide](../guides/ttt-bot.md#step-1-the-class) does.

**Walking somewhere.** A path across the nav mesh is searched for and followed by the engine
(`nextbot2.engine.ComputePath`, then `nextbot2.engine.Drive` with the path in its orders).
[nextbot2.locomotion](../nextbot2/locomotion.md#walking-a-bot-player-with-the-engines-follower)
shows the calls.

## Next

- [Creating a player bot: a simple TTT bot](../guides/ttt-bot.md): a complete worked example.
- [nextbot2.player](../nextbot2/player.md): registering classes and making bots.
- [base_nextbot_player](../nextbot2/base-nextbot-player.md): every method and hook of the class.
- [nextbot2.player.usercmd](../nextbot2/usercmd.md): the user command's fields and buttons.
