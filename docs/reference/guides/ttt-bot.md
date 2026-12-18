# Creating a bot player: a simple TTT bot

This guide builds `nextbot_ttt_player`: a bot **player** that plays Trouble in Terrorist
Town at a simple level. It is a complete addon in the repository, at
`examples/nextbot2_ttt_bot/`, which you can copy into `garrysmod/addons/`. Every listing on
this page is quoted from those files.

The point is to teach the bot player API, not to play TTT well: a class, its state, the
keys it presses, walking by the engine's path follower, and actions.

!!! note "Bot players need the binary module"
    A bot player needs NextBot2's binary module (`gmsv_nextbot2`) on the server: its paths
    are searched for and followed by the engine, and its actions are run by it. Without the
    module no bot player is made, and this addon's console command says why.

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
    lua/nextbots/nextbot_ttt_player/init.lua     the class: its life, walking, keys and actions
    lua/nextbots/nextbot_ttt_player/vision.lua   what it sees, and the enemy it chooses
    lua/autorun/server/ttt_bot.lua               a console command, and two game hooks
```

A bot player's class is a file in a `nextbots/` folder, or, as here, a folder whose `init.lua`
includes the rest. NextBot2 loads every class on the server once the gamemode is up, with the
global `BOT` set to the class's table, and registers it under the name of its file or folder with
[`nextbot2.player.Register`](../nextbot2/player.md#nextbot2playerregister-name-class). You
do not call `Register` yourself.

## Step 1: the class

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
local Player = nextbot2.player
local VInputCmd = nextbot2.player.vinputcmd

-- How often it looks about for someone to fight or a gun to fetch, in seconds.
local THINK_EVERY = 0.5
-- How far away it notices a gun lying about.
local GUN_RANGE = 1500
-- Nearer its enemy than this it stands and shoots; farther, it closes in.
local FIGHT_RANGE = 400
-- How long it keeps after an enemy it no longer sees.
local LOSE_AFTER = 3
-- How its eyes pan along its way while the engine walks it: it aims at nothing.
local WALK_PAN = { frequency = 2, damping = 1, pursuit = 1 }

BOT.Base = Player.ROOT_CLASS
-- The profile: only what it changes of base_nextbot_player's. A TTT player runs at 220.
BOT.LocomotionDefaults = { RunSpeed = 220 }

include ("vision.lua")

-- The class it derives from, read as it is used: classes load in no promised order.
local function Base () return Player.Get (Player.ROOT_CLASS) end
```

Three things to notice:

- **`BOT.Base`** names the class this one derives from. Every class sets it; the root of
  them all is `base_nextbot_player` (`Player.ROOT_CLASS`).
- **The profile** (`BOT.LocomotionDefaults`) lists only what this class changes. The rest
  read through to [`base_nextbot_player`](../nextbot2/base-nextbot-player.md#the-profile)'s.
- **Every method is `(self, me, ...)`**: `self` is the bot player's *input controller*, an
  instance of this class; `me` is the player. Nothing is stored on the player.

`Initialize` runs once for each bot player. It calls the base's through, then makes the state this
class keeps beside the base's:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
function BOT:Initialize (me)
	Base ().Initialize (self, me)
	-- what this class keeps, beside the base's state
	self.state.ttt =
	{
		-- whom it saw kill, and who attacked it, this round: player -> true
		suspects = {},
		-- the path it walks, where to, and whether the engine is walking it now
		path = Path ("follow"),
		goal = nil,
		walking = false,
		-- whether its trigger was pulled last tick: a gun that is not automatic fires on a pull
		pulled = false
	}
end

function BOT:GetInitialAction (me)
	return Action ("TroubleBotWander"):New ()
end
```

`GetInitialAction` names the first action the bot player runs. Actions are below.

## Step 2: making one

The addon adds a console command.
[`nextbot2.player.Create`](../nextbot2/player.md#nextbot2playercreate-name-botname) makes a
bot player of a class and returns it, or returns `nil` and why: the binary module is missing
or did not bind, or the server is full. The command tells its caller which:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/autorun/server/ttt_bot.lua -->

```lua
concommand.Add ("ttt_bot_add", function (ply, _, args)
	if IsValid (ply) and not ply:IsSuperAdmin () then return end
	local bot, why = nextbot2.player.Create (CLASS, args [1] or "TTT Bot")
	local said = bot and (bot:Nick () .. " is in the game") or why
	if IsValid (ply) then
		ply:PrintMessage (HUD_PRINTCONSOLE, "ttt_bot_add: " .. said)
	else
		print ("ttt_bot_add: " .. said)
	end
end, nil, "Adds a TTT example bot: ttt_bot_add [name]")
```

The bot player is a regular player from then on. TTT gives it a role, spawns it and scores it as it
does anyone.

## Step 3: seeing, and choosing an enemy

`vision.lua` is the bot player's eyes. It sees with GMod's own tests: an entity is seen when it is
within 60 degrees of where the bot player looks and `Player:Visible` finds a clear line to it.

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/vision.lua -->

```lua
-- Half its field of view, as a cosine: what lies within 60 degrees of where it looks.
local VIEW_DOT = 0.5
-- How near another player must be, with a clear line, to witness what happens to someone.
local WITNESS_RANGE = 800

-- Whether a player is in the round: alive, and no spectator.
function BOT:IsInRound (me, ply)
	return ply:Alive () and (not ply.IsTerror or ply:IsTerror ())
end

-- Whether it sees an entity: within its field of view, with a clear line to it.
function BOT:CanSee (me, ent)
	local toward = (ent:WorldSpaceCenter () - me:EyePos ()):GetNormalized ()
	return me:GetAimVector ():Dot (toward) >= VIEW_DOT and me:Visible (ent)
end

-- It saw this player kill, or was attacked by them: an enemy until the round is over.
function BOT:Suspect (me, ply) self.state.ttt.suspects [ply] = true end
```

!!! note "Not NextBot2's vision component"
    NextBot2 has a native vision for bot players ([nextbot2.vision](../nextbot2/vision.md#nextbot2vision))
    that remembers and ranks what it sees. A class is given one when it sets
    [`BOT.Vision`](../nextbot2/base-nextbot-player.md#enemies-sight-and-relations), and keeps it on
    its input controller. This class sets none, so it pays nothing for a vision: a plain test is
    enough for a bot player this simple.

`GetEnemy` is the choice. A suspect comes first, whatever the bot player's role. Only a traitor looks
further, for someone nobody else would see die:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/vision.lua -->

```lua
local function IsTraitor (ply)
	return ply.GetRole ~= nil and ply:GetRole () == ROLE_TRAITOR
end

-- Whether anyone but the bot player would see what happens to ply.
function BOT:HasWitness (me, ply)
	for _, other in player.Iterator () do
		if other ~= me and other ~= ply and self:IsInRound (me, other)
			and other:GetPos ():Distance (ply:GetPos ()) <= WITNESS_RANGE and other:Visible (ply) then
			return true
		end
	end
	return false
end

-- The player it should fight now, or nil: the nearest suspect it sees, or, to a traitor, the
-- nearest player it sees whom nobody else would see die. Traitors leave each other alone, and
-- nobody is fought outside a round under way.
function BOT:GetEnemy (me)
	if GetRoundState and GetRoundState () ~= ROUND_ACTIVE then return nil end
	local traitor, suspects = IsTraitor (me), self.state.ttt.suspects
	local suspect, loner
	local suspectRange, lonerRange = math.huge, math.huge
	for _, ply in player.Iterator () do
		local ally = traitor and IsTraitor (ply)
		if ply ~= me and not ally and self:IsInRound (me, ply) and self:CanSee (me, ply) then
			local range = me:GetPos ():Distance (ply:GetPos ())
			if suspects [ply] then
				if range < suspectRange then suspect, suspectRange = ply, range end
			elseif traitor and range < lonerRange and not self:HasWitness (me, ply) then
				loner, lonerRange = ply, range
			end
		end
	end
	return suspect or loner
end
```

## Step 4: hearing about the game

NextBot2 passes a bot player the game's hooks about *itself*: `BOT:OnSpawn`, `BOT:OnInjured`,
`BOT:OnKilled`, `BOT:OnHurt`, `BOT:OnDied`. This bot player remembers whoever hurts it:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
function BOT:OnInjured (me, dmg)
	Base ().OnInjured (self, me, dmg)
	local attacker = dmg:GetAttacker ()
	if IsValid (attacker) and attacker:IsPlayer () and attacker ~= me then
		self:Suspect (me, attacker)
	end
end

-- Someone was killed (the addon's PlayerDeath hook tells every bot player): a killer it saw is
-- remembered. It asks nothing of why: at this level whoever kills is a suspect.
function BOT:OnPlayerKilled (me, victim, attacker)
	if not (IsValid (attacker) and attacker:IsPlayer ()) or attacker == me or attacker == victim then return end
	if self:CanSee (me, attacker) then self:Suspect (me, attacker) end
end
```

`OnPlayerKilled` is not NextBot2's: it is this class's own method, for something that
happens to *another* player. The addon's autorun file adds the hook and tells every bot player of
the class, reaching each one's input controller through `nextbot2.player`:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/autorun/server/ttt_bot.lua -->

```lua
local CLASS = "nextbot_ttt_player"

-- Calls fn (inputController, bot) for every live bot player of the class.
local function EachBot (fn)
	for _, bot in nextbot2.player.Iterator () do
		if nextbot2.player.Of (bot) == CLASS then fn (nextbot2.player.InputController (bot), bot) end
	end
end

-- Every bot player hears of every kill: one that saw the killer remembers them.
hook.Add ("PlayerDeath", "ttt_bot", function (victim, inflictor, attacker)
	EachBot (function (inputController, bot) inputController:OnPlayerKilled (bot, victim, attacker) end)
end)

-- TTT's own hook: a round begins, and nobody is a suspect.
hook.Add ("TTTBeginRound", "ttt_bot", function ()
	EachBot (function (inputController, bot) inputController:OnRoundBegin (bot) end)
end)
```

## Step 5: walking, by the engine's follower

A bot player does not steer itself along a path. It asks the engine for a path and then
has the engine dispatch its virtual inputs (VInputs): the engine's own path follower presses
its movement keys.

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
function BOT:WalkTo (me, goal)
	local ttt, profile = self.state.ttt, self.LocomotionDefaults
	local found = self:ComputePath (
		me,
		ttt.path,
		goal,
		{
			clearance = nextbot2.host.current:PathClearance (me),
			jumpHeight = profile.MaxJumpHeight,
			deathDropHeight = profile.DeathDropHeight
		}
	)
	if found == nil then return nil end
	if not (found and ttt.path:IsValid ()) then return false end
	self:DispatchVInputs (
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

-- Stops the engine dispatching its VInputs: its keys are its class's again.
function BOT:StopWalking (me)
	local ttt = self.state.ttt
	if not ttt.walking then return end
	ttt.walking = false
	Player.current.Engine.StopDispatchingVInputs (me)
end
```

Step by step:

1. [`BOT:ComputePath`](../nextbot2/base-nextbot-player.md#paths) searches for the path with
   the engine's search. It shares one per-tick budget with every other bot player, so it can
   answer `nil`: "not this tick, ask again".
2. [`BOT:DispatchVInputs`](../nextbot2/base-nextbot-player.md#paths) hands the bot player to the
   engine with the path in its commands. From here until `StopDispatchingVInputs`, the bot player's
   keys are the engine's.

The class never tells the engine its body's measures (its hull, how high it steps and jumps,
how far it will drop). Its base reads them from
[`BOT:GetBodyMeasures`](../nextbot2/base-nextbot-player.md#paths) and gives them once a life,
before the life's first search or dispatch, and `ComputePath` lays the path where that body fits.
A class whose body differs overrides `GetBodyMeasures`.

While its VInputs are dispatched, the class must not write a user command of its own, so `StartCommand`
steps aside:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
function BOT:StartCommand (me, cmd)
	if self.state.ttt.walking then return end
	return Base ().StartCommand (self, me, cmd)
end
```

`Travel` wraps all of that in one call an action can make every update. It answers
`"moving"`, `"arrived"` or `"failed"`; how a walk ended comes from
`nextbot2.engine.PathOutcome`:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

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

To fight, the bot player stops the engine dispatching its VInputs and presses its own keys. Each tick it
gives itself one **user command**: where its eyes point, how it moves, which buttons are
down ([nextbot2.player.vinputcmd](../nextbot2/vinputcmd.md)).

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
function BOT:FightKeys (me, enemy)
	local ttt = self.state.ttt
	local eye, at = me:EyePos (), enemy:WorldSpaceCenter ()
	local pitch, yaw = VInputCmd.AnglesTo (eye, at)
	local buttons = {}
	local gun = me:GetActiveWeapon ()
	if IsValid (gun) and gun:Clip1 () == 0 then
		buttons [1] = "reload"
	elseif not ttt.pulled and self:CanSee (me, enemy) then
		buttons [1] = "attack"
	end
	ttt.pulled = buttons [1] == "attack"
	self:SetVInputCmd (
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

`SetVInputCmd` lasts one tick, so the action calls this every update while it fights. The
trigger is pulled every other tick because a gun that is not automatic fires on the pull,
not while held.

Console commands are the other way to give input. A bot player runs them as a client would, and
`use <class>` switches weapon. `Gun` is the one it carries, and `NearestGun` one it could fetch:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
-- Whether a weapon is a gun worth carrying: TTT's primary and secondary kinds.
local function IsGun (weapon)
	return weapon.Kind == WEAPON_HEAVY or weapon.Kind == WEAPON_PISTOL
end

-- The gun it carries, or nil.
function BOT:Gun (me)
	for _, weapon in ipairs (me:GetWeapons ()) do
		if IsGun (weapon) then return weapon end
	end
	return nil
end

-- The nearest gun lying about within GUN_RANGE, or nil.
function BOT:NearestGun (me)
	local nearest, range
	for _, ent in ipairs (ents.FindInSphere (me:GetPos (), GUN_RANGE)) do
		if ent:IsWeapon () and not IsValid (ent:GetOwner ()) and IsGun (ent) then
			local distance = me:GetPos ():Distance (ent:GetPos ())
			if not range or distance < range then nearest, range = ent, distance end
		end
	end
	return nearest
end

-- Takes its gun in hand, as a player would: by a console command run as it.
function BOT:DrawGun (me)
	local gun = self:Gun (me)
	if gun then self:RunCommand (me, "use " .. gun:GetClass ()) end
end
```

## Step 7: the actions

The bot player's behaviour is three [actions](../nextbot2/action.md). In an action's hooks `me` is
the player, and the input controller is one call away:
`Player.InputController (me)`.

**Wander** is what it does by default. Twice a second it looks about; when there is someone
to fight or a gun to fetch it *suspends for* another action, which puts that action on top
and resumes Wander when it is done. With neither, it walks to a random spot of the nav mesh:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
local areas

function BOT:WanderSpot (me)
	areas = areas or navmesh.GetAllNavAreas ()
	if #areas == 0 then return nil end
	return areas [math.random (#areas)]:GetRandomPoint ()
end
```

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

```lua
local Wander = Action ("TroubleBotWander", "Action")
local FetchGun = Action ("TroubleBotFetchGun", "Action")
local Fight = Action ("TroubleBotFight", "Action")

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
		local enemy = bot:GetEnemy (me)
		if enemy then return self:SuspendFor (Fight:New ({ enemy = enemy }), "Someone to fight") end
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
- `Wander:OnInjured` is an **event** hook. The engine tells a bot player's running actions when
  the bot player is hurt; an event's hook returns a *Try* result. Here it only brings the next
  look forward. The damage itself (who did it) arrived separately, at `BOT:OnInjured`.

**FetchGun** and **Fight** each run until they are `Done`, with a reason:

<!-- reference: quote examples/nextbot2_ttt_bot/lua/nextbots/nextbot_ttt_player/init.lua -->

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

-- Fight: until its enemy is dead, gone, or out of its sight too long.

function Fight:OnStart (me)
	local bot = Player.InputController (me)
	bot:StopWalking (me)
	bot:DrawGun (me)
	self.lastSeen = CurTime ()
	return self:Continue ()
end

function Fight:Update (me, interval)
	local bot, enemy, now = Player.InputController (me), self.enemy, CurTime ()
	if not bot:IsAlive (me) then return self:Done ("Dead") end
	if not (IsValid (enemy) and bot:IsInRound (me, enemy)) then return self:Done ("Nobody left to fight") end
	if bot:CanSee (me, enemy) then
		self.lastSeen = now
	elseif now - self.lastSeen > LOSE_AFTER then
		return self:Done ("Lost them")
	end
	bot:FightKeys (me, enemy)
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
