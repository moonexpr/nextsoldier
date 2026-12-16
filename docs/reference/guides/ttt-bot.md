# Creating a player bot: a simple TTT bot

This guide builds `nextbot_ttt_player`: a bot **player** that plays Trouble in Terrorist
Town at a simple level. It is a complete addon in the repository, at
`examples/nextbot2_ttt_bot/`, which you can copy into `garrysmod/addons/`. Every listing on
this page is quoted from those files.

The point is to teach the bot player API, not to play TTT well: a class, its state, the
keys it presses, walking by the engine's path follower, and actions.

!!! warning "Not yet run in game"
    This example has **not been run in Garry's Mod**. Its choice of whom to fight is tested
    under LuaJIT (`luajit tests/lua/ttt_bot_targets_test.lua`, 11 tests), and every file
    compiles, but the bot has not been put in a TTT round on a server. Treat what follows as
    a design with code, not as a demonstration.

!!! note "Bot players need the binary module"
    A bot player needs NextBot2's binary module (`gmsv_nextbot2`) on the server: its paths
    are searched for and followed by the engine, and its actions are run by it. There is no
    Lua-only way to run one. This class says so and removes its bot when the module is
    missing.

## What it does

- **Wanders** the map from one random spot of the nav mesh to another.
- **Picks up a gun** it finds lying about, when it has none.
- As an **innocent** or a **detective**, fights a player it saw kill someone, or who
  attacked it.
- As a **traitor**, does the same, and also attacks a player it can see whom nobody else
  would see die.
- **Reacts to being hurt** by looking about at once and fighting whoever did it.

What it leaves out is most of TTT: it identifies no bodies, buys nothing, trusts nobody's
word, and takes any killer for a suspect, guilty or not.

## The files

```
examples/nextbot2_ttt_bot/
    addon.json
    lua/ttt_bot/targets.lua               whom to fight: plain Lua, no GMod in it
    lua/nextbots/nextbot_ttt_player.lua   the bot's class and its actions
    lua/autorun/server/ttt_bot.lua        a console command, and two game hooks
tests/lua/ttt_bot_targets_test.lua        the choice's tests
```

A bot player's class is a file in a `nextbots/` folder. NextBot2 loads every such file on
the server once the gamemode is up, with the global `BOT` set to the class's table, and
registers the class under the file's name with
[`nextbot2.player.Register`](../nextbot2/player.md#nextbot2playerregister-name-class). You
do not call `Register` yourself.

## Step 1: the class

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
local Player = nextbot2.player
local Usercmd = nextbot2.player.usercmd
local Action = nextbot2.behavior.action
local Targets = include ("ttt_bot/targets.lua")
local ROLE = Targets.ROLE

-- How often it looks about for someone to fight or a gun to fetch, in seconds.
local THINK_EVERY = 0.5
-- Half its field of view, as a cosine: what lies within 60 degrees of where it looks.
local VIEW_DOT = 0.5
-- How far away it notices a gun lying about.
local GUN_RANGE = 1500
-- Nearer its target than this it stands and shoots; farther, it closes in.
local FIGHT_RANGE = 400
-- How long it keeps after a target it no longer sees.
local LOSE_AFTER = 3
-- How its eyes pan along its way while the engine walks it: it aims at nothing.
local WALK_PAN = { frequency = 2, damping = 1, pursuit = 1 }

BOT.Base = Player.ROOT_CLASS
-- The profile: only what it changes of base_nextbot_player's. A TTT player runs at 220.
BOT.LocomotionDefaults = { RunSpeed = 220 }

-- The class it derives from, read as it is used: classes load in no promised order.
local function Base () return Player.Get (Player.ROOT_CLASS) end
```

Three things to notice:

- **`BOT.Base`** names the class this one derives from. Every class sets it; the root of
  them all is `base_nextbot_player` (`Player.ROOT_CLASS`).
- **The profile** (`BOT.LocomotionDefaults`) lists only what this class changes. The rest
  read through to [`base_nextbot_player`](../nextbot2/base-nextbot-player.md#the-profile)'s.
- **Every method is `(self, me, ...)`**: `self` is the bot's *input controller*, an
  instance of this class; `me` is the player. Nothing is stored on the player.

`Initialize` runs once for each bot. It calls the base's through, checks for the binary
module, and makes the state this class keeps beside the base's:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:Initialize (me)
	Base ().Initialize (self, me)
	if self.state.unbound then
		ErrorNoHalt ("nextbot_ttt_player needs NextBot2's binary module (" .. self.state.unbound .. ")\n")
		me:Kick ("nextbot_ttt_player needs NextBot2's binary module")
		return
	end
	-- what this class keeps, beside the base's state
	self.state.ttt =
	{
		memory = Targets.NewMemory (),
		-- the path it walks, where to, and whether the engine is walking it now
		path = Path ("follow"),
		goal = nil,
		walking = false,
		-- whether its trigger was pulled last tick: a gun that is not automatic fires on a pull
		pulled = false
	}
end

function BOT:InitialAction (me)
	return action_registry.New ("TttBotWander")
end
```

`InitialAction` names the first action the bot runs. Actions are below.

## Step 2: making one

The addon adds a console command. `nextbot2.player.Create` makes a bot player of a class and
returns it, or `nil` when the server is full:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/autorun/server/ttt_bot.lua -->

```lua
concommand.Add ("ttt_bot_add", function (ply, _, args)
	if IsValid (ply) and not ply:IsSuperAdmin () then return end
	local bot = nextbot2.player.Create (CLASS, args [1] or "TTT Bot")
	local said = bot and (bot:Nick () .. " is in the game") or "the game made no player (no slot free)"
	if IsValid (ply) then
		ply:PrintMessage (HUD_PRINTCONSOLE, "ttt_bot_add: " .. said)
	else
		print ("ttt_bot_add: " .. said)
	end
end, nil, "Adds a TTT example bot: ttt_bot_add [name]")
```

The bot is a regular player from then on. TTT gives it a role, spawns it and scores it as it
does anyone.

## Step 3: hearing about the game

NextBot2 passes a bot the game's hooks about *itself*: `BOT:OnSpawn`, `BOT:OnInjured`,
`BOT:OnKilled`, `BOT:OnHurt`, `BOT:OnDied`. This bot remembers whoever hurts it:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:OnInjured (me, dmg)
	Base ().OnInjured (self, me, dmg)
	local attacker = dmg:GetAttacker ()
	if self.state.ttt and IsValid (attacker) and attacker:IsPlayer () and attacker ~= me then
		self.state.ttt.memory:AttackedBy (attacker)
	end
end

-- Someone was killed (the addon's PlayerDeath hook tells every bot): a killer it saw is
-- remembered. It asks nothing of why: at this level whoever kills is a suspect.
function BOT:OnPlayerKilled (me, victim, attacker)
	if not self.state.ttt then return end
	if not (IsValid (attacker) and attacker:IsPlayer ()) or attacker == me or attacker == victim then return end
	if self:CanSee (me, attacker) then self.state.ttt.memory:Witnessed (attacker) end
end
```

`OnPlayerKilled` is not NextBot2's: it is this class's own method, for something that
happens to *another* player. The addon's autorun file adds the hook and tells every bot of
the class, reaching each one's input controller through `nextbot2.player`:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/autorun/server/ttt_bot.lua -->

```lua
local CLASS = "nextbot_ttt_player"

-- Calls fn (inputController, bot) for every live bot of the class.
local function EachBot (fn)
	for _, bot in ipairs (nextbot2.player.All ()) do
		if nextbot2.player.Of (bot) == CLASS then fn (nextbot2.player.InputController (bot), bot) end
	end
end

-- Every bot hears of every kill: one that saw the killer remembers them.
hook.Add ("PlayerDeath", "ttt_bot", function (victim, inflictor, attacker)
	EachBot (function (inputController, bot) inputController:OnPlayerKilled (bot, victim, attacker) end)
end)

-- TTT's own hook: a round begins, and nobody is a suspect.
hook.Add ("TTTBeginRound", "ttt_bot", function ()
	EachBot (function (inputController, bot) inputController:OnRoundBegin (bot) end)
end)
```

## Step 4: seeing, and choosing whom to fight

This bot sees with GMod's own tests: an entity is seen when it is within 60 degrees of
where the bot looks and `Player:Visible` finds a clear line to it.

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:CanSee (me, ent)
	local toward = (ent:WorldSpaceCenter () - me:EyePos ()):GetNormalized ()
	return me:GetAimVector ():Dot (toward) >= VIEW_DOT and me:Visible (ent)
end
```

!!! note "Not NextBot2's vision component"
    NextBot2 has a native vision component for bots
    ([nextbot2.senses.sight](../nextbot2/senses.md#nextbot2sensessight)) that remembers and
    ranks what it sees. This guide does not use it: its methods are not yet documented in
    this reference, and a plain test is enough for a bot this simple.

The choice itself is a pure function in `ttt_bot/targets.lua`. The class describes each
player it sees as a *candidate*, and is given back the one to fight, or none:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/ttt_bot/targets.lua -->

```lua
local function Nearest (candidates, wanted)
	local nearest
	for _, candidate in ipairs (candidates) do
		if candidate.alive and not candidate.ally and wanted (candidate) then
			if not nearest or candidate.distance < nearest.distance then nearest = candidate end
		end
	end
	return nearest
end

local function IsSuspect (candidate) return candidate.suspect end
local function IsIsolated (candidate) return candidate.witnesses == 0 end

-- By role: what a bot with no suspect to fight does.
local OTHERWISE =
{
	-- an innocent, and a detective, leave alone whoever has done nothing
	[ROLE.INNOCENT] = function () return nil end,
	[ROLE.DETECTIVE] = function () return nil end,
	-- a traitor takes the nearest player nobody else would see die
	[ROLE.TRAITOR] = function (candidates) return Nearest (candidates, IsIsolated) end
}

-- Whom a bot of this role fights: the nearest living suspect (one it saw kill, or who attacked
-- it), else what its role says. A candidate is { who, alive, distance, suspect, ally (a fellow
-- traitor, to a traitor), witnesses (how many others would see it attacked) }.
function Targets.Choose (role, candidates)
	local otherwise = OTHERWISE [role]
	if not otherwise then error ("no TTT role " .. tostring (role), 2) end
	return Nearest (candidates, IsSuspect) or otherwise (candidates)
end
```

Keeping the choice free of GMod means each rule is a test, written before the code:

<!-- reference: quote tests/lua/ttt_bot_targets_test.lua -->

```lua
Test ("test_a_traitor_attacks_the_nearest_isolated_player", function ()
	local candidates =
	{
		Candidate ("ann", 100, { witnesses = 2 }),
		Candidate ("bob", 400),
		Candidate ("cat", 250)
	}
	assert (Chosen (ROLE.TRAITOR, candidates) == "cat")
end)

Test ("test_a_traitor_leaves_a_watched_player_alone", function ()
	assert (Chosen (ROLE.TRAITOR, { Candidate ("ann", 100, { witnesses = 1 }) }) == nil)
end)
```

The class's side is gathering the candidates from the game:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:Candidates (me)
	local role, memory = self:Role (me), self.state.ttt.memory
	local others = {}
	for _, ply in player.Iterator () do
		if ply ~= me and InRound (ply) then others [#others + 1] = ply end
	end
	local candidates = {}
	for _, ply in ipairs (others) do
		if self:CanSee (me, ply) then
			local witnesses = 0
			for _, other in ipairs (others) do
				if other ~= ply and Targets.IsWitness (other:GetPos ():Distance (ply:GetPos ()), other:Visible (ply)) then
					witnesses = witnesses + 1
				end
			end
			candidates [#candidates + 1] =
			{
				who = ply,
				alive = true,
				distance = me:GetPos ():Distance (ply:GetPos ()),
				suspect = memory:IsSuspect (ply),
				ally = role == ROLE.TRAITOR and RoleOf (ply) == ROLE.TRAITOR,
				witnesses = witnesses
			}
		end
	end
	return candidates
end

-- The player it should fight now, or nil: nobody outside a round under way.
function BOT:Target (me)
	if GetRoundState and GetRoundState () ~= ROUND_ACTIVE then return nil end
	local choice = Targets.Choose (self:Role (me), self:Candidates (me))
	return choice and choice.who
end
```

## Step 5: walking, by the engine's follower

A bot player does not steer itself along a path. It asks the engine for a path and then
lets the engine drive it: the engine's own path follower presses its movement keys.

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:WalkTo (me, goal)
	local nb2, ttt, profile = Player.current.Engine, self.state.ttt, self.LocomotionDefaults
	local measures = self:BodyMeasures (me)
	nb2.Body (me, measures)
	local found = self:ComputePath (
		me,
		ttt.path,
		goal,
		{
			clearance = nextbot2.host.current:PathClearance (me),
			jumpHeight = profile.MaxJumpHeight,
			deathDropHeight = profile.DeathDropHeight,
			fit = measures
		}
	)
	if found == nil then return nil end
	if not (found and ttt.path:IsValid ()) then return false end
	nb2.Drive (
		me,
		{
			now = CurTime (),
			interval = engine.TickInterval (),
			speed = profile.RunSpeed,
			pan = WALK_PAN,
			path = ttt.path
		}
	)
	ttt.walking = true
	return true
end

-- Lets go of the engine's drive: its keys are its class's again.
function BOT:StopWalking (me)
	local ttt = self.state.ttt
	if not (ttt and ttt.walking) then return end
	ttt.walking = false
	Player.current.Engine.Undrive (me)
end
```

Step by step:

1. `nb2.Body (me, measures)` tells the engine the body's measures: its hull, how high it
   steps and jumps, how far it will drop
   ([`BOT:BodyMeasures`](../nextbot2/base-nextbot-player.md#paths)).
2. [`BOT:ComputePath`](../nextbot2/base-nextbot-player.md#paths) searches for the path with
   the engine's search. It shares one per-tick budget with every other bot, so it can
   answer `nil`: "not this tick, ask again".
3. `nb2.Drive (me, orders)` hands the bot to the engine with the path in its orders. From
   here until `Undrive`, the bot's keys are the engine's.

The local is called `nb2`, not `engine`, so that GMod's own `engine.TickInterval ()` stays
in reach.

While it is driven, the class must not write a user command of its own, so `StartCommand`
steps aside:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:StartCommand (me, cmd)
	local ttt = self.state.ttt
	if ttt and ttt.walking then return end
	return Base ().StartCommand (self, me, cmd)
end
```

`Travel` wraps all of that in one call an action can make every update. It answers
`"moving"`, `"arrived"` or `"failed"`; how a walk ended comes from
`nextbot2.engine.PathOutcome`:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:Travel (me, goal)
	local ttt = self.state.ttt
	if ttt.goal ~= goal then
		self:StopWalking (me)
		ttt.goal = goal
	end
	if not ttt.walking then
		if self:WalkTo (me, goal) == false then
			ttt.goal = nil
			return "failed"
		end
		return "moving"
	end
	local outcome = Player.current.Engine.PathOutcome (me)
	if not outcome then return "moving" end
	self:StopWalking (me)
	ttt.goal = nil
	return outcome
end
```

## Step 6: fighting, with its own keys

To fight, the bot lets go of the engine's drive and presses its own keys. Each tick it
gives itself one **user command**: where its eyes point, how it moves, which buttons are
down ([nextbot2.player.usercmd](../nextbot2/usercmd.md)).

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:FightKeys (me, target)
	local ttt = self.state.ttt
	local eye, at = me:EyePos (), target:WorldSpaceCenter ()
	local pitch, yaw = Usercmd.AnglesTo (eye, at)
	local buttons = {}
	local gun = me:GetActiveWeapon ()
	if IsValid (gun) and gun:Clip1 () == 0 then
		buttons [1] = "reload"
	elseif not ttt.pulled and self:CanSee (me, target) then
		buttons [1] = "attack"
	end
	ttt.pulled = buttons [1] == "attack"
	self:SetUserCmd (
		me,
		{
			pitch = pitch,
			yaw = yaw,
			forward = eye:Distance (at) > FIGHT_RANGE and self.LocomotionDefaults.RunSpeed or 0,
			buttons = buttons
		}
	)
end
```

`SetUserCmd` lasts one tick, so the action calls this every update while it fights. The
trigger is pulled every other tick because a gun that is not automatic fires on the pull,
not while held.

Console commands are the other way to give input. A bot runs them as a client would, and
`use <class>` switches weapon:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function BOT:DrawGun (me)
	local gun = self:Gun (me)
	if gun then self:RunCommand (me, "use " .. gun:GetClass ()) end
end
```

## Step 7: the actions

The bot's behaviour is three [actions](../nextbot2/action.md). In an action's hooks `me` is
the player, and the input controller is one call away:
`Player.InputController (me)`.

**Wander** is what it does by default. Twice a second it looks about; when there is someone
to fight or a gun to fetch it *suspends for* another action, which puts that action on top
and resumes Wander when it is done:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
local Wander = Action.Extend ("TttBotWander")
local FetchGun = Action.Extend ("TttBotFetchGun")
local Fight = Action.Extend ("TttBotFight")

-- Wander: from one random spot of the map to another, looking about as it goes.

function Wander:OnStart (me)
	self.thinkAt, self.goal = 0, nil
	return self:Continue ()
end

function Wander:Update (me, interval)
	local bot, now = Player.InputController (me), CurTime ()
	if not bot:IsAlive (me) then return self:Continue () end
	if now >= self.thinkAt then
		self.thinkAt = now + THINK_EVERY
		local target = bot:Target (me)
		if target then return self:SuspendFor (Fight:New ({ target = target }), "Someone to fight") end
		local gun = not bot:Gun (me) and bot:NearestGun (me)
		if gun then return self:SuspendFor (FetchGun:New ({ gun = gun }), "A gun lying about") end
	end
	self.goal = self.goal or bot:WanderSpot (me)
	if self.goal and bot:Travel (me, self.goal) ~= "moving" then self.goal = nil end
	return self:Continue ()
end

-- Covered by a fight or an errand, it lets go of its walk; uncovered, it sets out afresh.
function Wander:OnSuspend (me)
	Player.InputController (me):StopWalking (me)
	return self:Continue ()
end

function Wander:OnResume (me)
	self.goal = nil
	return self:Continue ()
end

-- Hurt (the engine's event): it looks about at once, not at its next look.
function Wander:OnInjured (me)
	self.thinkAt = 0
	return self:TryContinue ()
end
```

- `OnSuspend` and `OnResume` are called as another action covers this one and uncovers it.
  Wander lets go of its walk when covered, since a fight needs the keys.
- `Wander:OnInjured` is an **event** hook. The engine tells a bot's running actions when
  the bot is hurt; an event's hook returns a *Try* result. Here it only brings the next
  look forward. The damage itself (who did it) arrived separately, at `BOT:OnInjured`.

**FetchGun** and **Fight** each run until they are `Done`, with a reason:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player.lua -->

```lua
function FetchGun:Update (me, interval)
	local bot, gun = Player.InputController (me), self.gun
	if bot:Gun (me) then return self:Done ("Armed") end
	if not IsValid (gun) or IsValid (gun:GetOwner ()) then return self:Done ("The gun is gone") end
	if bot:Travel (me, gun:GetPos ()) ~= "moving" then return self:Done ("As near the gun as it gets") end
	return self:Continue ()
end

function FetchGun:OnEnd (me)
	local bot = Player.InputController (me)
	bot:StopWalking (me)
	bot:DrawGun (me)
end

-- Fight: until its target is dead, gone, or out of its sight too long.

function Fight:OnStart (me)
	local bot = Player.InputController (me)
	bot:StopWalking (me)
	bot:DrawGun (me)
	self.lastSeen = CurTime ()
	return self:Continue ()
end

function Fight:Update (me, interval)
	local bot, target, now = Player.InputController (me), self.target, CurTime ()
	if not bot:IsAlive (me) then return self:Done ("Dead") end
	if not (IsValid (target) and InRound (target)) then return self:Done ("Nobody left to fight") end
	if bot:CanSee (me, target) then
		self.lastSeen = now
	elseif now - self.lastSeen > LOSE_AFTER then
		return self:Done ("Lost them")
	end
	bot:FightKeys (me, target)
	return self:Continue ()
end
```

## Trying it

1. Copy `examples/nextbot2_ttt_bot/` into `garrysmod/addons/`.
2. Start a server on the `terrortown` gamemode, with `gmsv_nextbot2` and a map that has a
   nav mesh.
3. As a superadmin or from the server console: `ttt_bot_add Alice`.
4. Watch its actions with `nb2_debug_select` and `nb2_debug BEHAVIOR`
   ([console commands](../nextbot2/console.md)).

## What a live check must cover

Nothing below has been done yet.

- The class loads from `lua/nextbots/` and `ttt_bot_add` puts a bot in the game; on a
  server without the binary module the bot is kicked with the message.
- TTT gives the bot a role and spawns it each round; `BOT:Role` reads it.
- Wander: a path is found and the engine walks the bot; `PathOutcome` reports arrival and
  failure; a new spot is picked after each; the per-tick budget's `nil` is retried.
- FetchGun: it reaches a gun, TTT lets it pick the gun up by touch, and `use` draws it.
- Fight: it turns to its target, closes in, fires (automatic and non-automatic guns),
  reloads on an empty clip, and gives up after losing sight.
- Witnessing: a kill in its view makes the killer a suspect; a kill behind it does not.
- Traitor: it leaves a watched player alone, attacks an isolated one, never a fellow
  traitor.
- Being hurt: it turns on its attacker promptly.
- Round changes, the bot's own death and respawn, and removing the bot mid-walk.
