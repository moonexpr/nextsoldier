-- base_nextbot_player: the class every CLuaNextBotPlayer comes to (nextsoldier.player), as
-- base_nb2 is the ENT every NB2 comes to, with its interface, on a player:
--   its profile   NextBotDefaults, LocomotionDefaults, BodyDefaults and VisionDefaults, each
--                 bot's own copy reading through to its class's (SetupProfile, OnProfile)
--   its behaviour the engine's Behavior that player.CreateNextSoldier gave its intention holds
--                 its root at its top: the action PLAYER.Behavior names in action_registry
--                 (NextBotPlayer, here, or a class's deriving from it), which sets its pace each
--                 update and contains InitialAction, as base_nb2's root does; its legs
--                 (PLAYER.Legs) beside it
--   its battery   its fatigue and the budget of its costly work (BatteryDefaults), as
--                 base_nb2's
--   a player      a regular one in the game: its team, spawns, health, model and loadout are the
--                 gamemode's, as any player's; its class hears of them
--   its life      a player's: alive while the player is (IsAlive), each life begun again
--                 (Reset, from PlayerSpawn), hurt (OnInjured) and killed (OnKilled, OnDeath) by
--                 the game's own hooks, which hand it the damage
--   components    its locomotion, body and vision answer the engine from its puppets
--                 (Puppet(kind), nextsoldier.player.puppets), which keep what it means to do on
--                 self.state.{loco, body, vision}
-- and what a player has besides:
--   commands      RunCommand(text) runs console commands as it, as a client's typed ones: its
--                 class's OnCommand first, then +/- keys held, a player's own (say, say_team,
--                 kill, use, impulse), then Lua's console commands; the engine's nb_command
--                 reaches it through its root
--   user command  each tick (StartCommand) it presses what SetUserCmd gave it (once; a
--                 nextsoldier.player.usercmd's fields), else what its components mean to do
--                 (ComposeUserCmd), with the keys its commands hold; OnUserCmd has the last word
local Player = nextsoldier.player
local Usercmd = nextsoldier.player.usercmd
local Commands = nextsoldier.player.commands
local Puppets = nextsoldier.player.puppets
local Action = nextsoldier.behavior.action
local Battery = nextsoldier.behavior.battery
local Registry = action_registry
local PlayerBody = nextsoldier.body.player_body
local RouteWalk = nextsoldier.locomotion.route_walk
local Distance2D = math.geometry.Distance2D
local ipairs, math_abs, math_min, pcall, select, setmetatable, tonumber, type =
ipairs, math.abs, math.min, pcall, select, setmetatable, tonumber, type
module ("nextsoldier.player.base_nextbot_player")

-- How near its goal it stops (player_body's).
ARRIVE = PlayerBody.ARRIVE

-- The components it puppets, by the engine's names.
KINDS = { "locomotion", "body", "vision" }

local PLAYER = {}
CLASS = PLAYER

-- The profile's defaults, by component, a player's own: a class sets only the values it
-- changes, in a table of the same name. Its health is not among them: the gamemode spawns it.
PLAYER.NextBotDefaults = {}
PLAYER.LocomotionDefaults =
{
	-- its paces: CalcDesiredSpeed chooses between them
	WalkSpeed = 200,
	RunSpeed = 400,
	-- what a path is planned by
	StepHeight = 18,
	MaxJumpHeight = 58,
	DeathDropHeight = 200
}
PLAYER.BodyDefaults =
{
	HullWidth = 32,
	HullHeight = 72,
	CrouchHullHeight = 36
}
PLAYER.VisionDefaults =
{
	FieldOfView = 90,
	MaxVisionRange = 2000,
	MinRecognizeTime = 0.2
}

-- Its battery (nextsoldier.behavior.battery), base_nb2's: its capacity, recharge a second,
-- the charge it is spent at and the one it recovers at; what its actions cost and what clever
-- play gives back.
PLAYER.BatteryDefaults =
{
	Capacity = 100,
	Recharge = 8,
	Empty = 5,
	Recovered = 50,
	SprintCost = 10,
	ManeuverReward = 12,
	AmbushReward = 25
}

-- The profile's tables: a class with more lists them all.
PLAYER.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "VisionDefaults", "BatteryDefaults" }

-- What it runs, by name in action_registry: its behaviour, the action at its Behavior's root
-- (NextBotPlayer, or a class's deriving from it), and its legs', the tree beside it, or none.
PLAYER.Behavior = "NextBotPlayer"
PLAYER.Legs = nil

-------------------------------------------------------------------------------
-- Its root: NextBotPlayer, the action at its Behavior's top, as base_nb2's NB2. A
-- class with more to do each update registers its own, deriving from this one, and names it:
--
--   local Base = action_registry.Get("NextBotPlayer")
--   local Mine = action_registry.Register("Mine", {}, "NextBotPlayer")
--   function Mine:Update(me, interval)
--       Base.Update(self, me, interval)
--       ...
--       return self:Continue()
--   end
--   PLAYER.Behavior = "Mine"

local Root = Registry.Register ("NextBotPlayer", {})
ROOT = Root

-- Alive, its pace: the class's, held to its walk while its battery is exhausted; faster than its
-- walk, a sprint, which its battery pays for by the second.
function Root:Update (me, interval)
	if me:IsAlive () then
		local walk = me.LocomotionDefaults.WalkSpeed
		local speed = me:CalcDesiredSpeed ()
		if me:IsExhausted () then speed = math_min (speed, walk) end
		if speed > walk then me:SpendBattery ("SprintCost", interval) end
		me.state.loco.pace = speed
	end
	return self:Continue ()
end

-- Its battery exhausted, it would rather retreat a while: asked last, so what it runs answers
-- first.
function Root:ShouldRetreat (me)
	if me:IsExhausted () then return Action.ANSWER_YES end
end

function Root:InitialContainedAction (me) return me:InitialAction () end

-- nb_command: the command is one it runs.
function Root:OnCommandString (me, command)
	me:RunCommand (command)
	return self:TryContinue ()
end

function Root:OnStuck (me)
	me:OnStuck ()
	return self:TryContinue ()
end

-------------------------------------------------------------------------------
-- The bot: setup, life

-- Gives the bot its own copy of each profile table, under the same name, reading through to
-- its class's (each class's to its base's).
function PLAYER:SetupProfile ()
	local class = Player.Get (self.NextBotPlayerClass)
	for _, key in ipairs (self.ProfileTables) do
		self [key] = setmetatable ({}, { __index = class [key] })
	end
end

-- Its profile first, which the class has its say over (OnProfile); then its state, its
-- puppets and last its root in the engine's Behavior. A class with more calls this through,
-- then builds its own. Without the binary its root is run from Lua (UpdateUnbound), and
-- state.unbound says why.
function PLAYER:Initialize ()
	local engine = Player.current.Engine
	self:SetupProfile ()
	self:OnProfile ()
	self.state = { puppets = {} }
	self:Reset ()
	self:PuppetComponents (engine)
	local root = self:RootAction ()
	if engine.Insert then
		engine.Insert (self, root, self)
		local legs = self:LegsAction ()
		if legs then engine.InsertGroup (self, legs, self) end
		self.state.debug = Action.DebugNpc (self, engine.Stack, engine.GroupStack)
	else
		self.state.unbound = engine.refused or "nextsoldier.engine is not bound"
		self.state.root = { action = root }
	end
end

-- Unbound, its root is started at its first tick and updated each one after with the time
-- since, as the engine would (an InitialAction, the engine's, is not run); bound, the engine
-- runs it.
function PLAYER:UpdateUnbound (now)
	local root = self.state.root
	if not root then return end
	if not root.at then
		if root.action.OnStart then root.action:OnStart (self) end
	else
		root.action:Update (self, now - root.at)
	end
	root.at = now
end

-- Its components answer the engine from its puppets; one the binary does not puppet is driven
-- from Lua alone, and state.puppets.refused[kind] says why.
function PLAYER:PuppetComponents (engine)
	local puppets = self.state.puppets
	local refused = engine.puppet_refused or {}
	puppets.refused = {}
	for _, kind in ipairs (KINDS) do
		local puppet = self:Puppet (kind)
		local why = not engine.Puppet and "nextsoldier.engine has no Puppet" or refused [kind]
		if why then
			puppets.refused [kind] = why
		elseif puppet then
			puppets [kind] = engine.Puppet (self, kind, puppet)
		end
	end
end

-- The puppet its component of kind answers from (nil: the component's own): the base's.
function PLAYER:Puppet (kind) return Puppets.DEFAULTS [kind] end

-- Its behaviour (PLAYER.Behavior), one per bot: a class whose root takes more than its name
-- returns its own.
-- Made by its class's New (the chart's constructor), so the chart can run it where the engine
-- does not: action_registry.New's bare instance is only the engine's.
function PLAYER:RootAction () return Registry.Get (self.Behavior):New () end

-- Its legs' first action (PLAYER.Legs), or none: a class whose legs take more than a name (a
-- native kind's config: engine.NextLegs) returns its own.
function PLAYER:LegsAction ()
	if self.Legs then return Registry.Get (self.Legs):New () end
end

-- Its first behaviour, an engine action contained under its root; none by default.
function PLAYER:InitialAction () end

-- Begins again (TF2's INextBot::Reset): a new life, what its components mean to do and its
-- input afresh.
function PLAYER:Reset ()
	local state = self.state
	state.life = { alive = true }
	state.loco = { running = true }
	state.body = {}
	state.vision = {}
	state.input = { held = 0 }
	local profile = self.BatteryDefaults
	state.battery = Battery.New (
		{
			capacity = profile.Capacity,
			recharge = profile.Recharge,
			empty = profile.Empty,
			recovered = profile.Recovered
		}
	)
end

-- Its battery, and whether it is spent and not yet recovered: then it walks and would rather
-- retreat (its root's ShouldRetreat).
function PLAYER:Battery () return self.state.battery end
function PLAYER:IsExhausted () return self.state.battery:Exhausted (Player.current.Now ()) end

-- An action's cost drawn from its battery: a BatteryDefaults name (SprintCost) or an amount,
-- scaled; what it spent.
function PLAYER:SpendBattery (cost, scale)
	local amount = type (cost) == "string" and self.BatteryDefaults [cost] or cost
	return self.state.battery:Draw (Player.current.Now (), (amount or 0) * (scale or 1))
end

-- Clever play rewarded: a BatteryDefaults name (ManeuverReward) or an amount.
function PLAYER:RewardBattery (reward)
	local amount = type (reward) == "string" and self.BatteryDefaults [reward] or reward
	self.state.battery:Reward (Player.current.Now (), amount or 0)
end

function PLAYER:IsAlive () return self:Alive () end
function PLAYER:IsDead () return not self:IsAlive () end
function PLAYER:IsDown () return false end

-- A life begins (PlayerSpawn).
function PLAYER:OnSpawn () self:Reset () end

-- Hurt, before the damage is taken: whoever did it is remembered.
function PLAYER:OnInjured (dmg)
	local attacker = dmg:GetAttacker ()
	if attacker ~= self then self.state.attacker = attacker end
end

-- Dead (DoPlayerDeath): this life over, where it was going and looking let go, then the
-- class's OnDeath.
function PLAYER:OnKilled (dmg)
	local state = self.state
	state.life.alive = false
	state.loco.goal = nil
	state.body.aim = nil
	self:OnDeath (dmg)
end

-- Removed: what its root holds ends now, while it is whole. The binary's own EntityRemoved may
-- have let its tree go already, and then there is nothing to end.
function PLAYER:OnRemove ()
	if not self.state.unbound then pcall (Player.current.Engine.End, self) end
end

-------------------------------------------------------------------------------
-- The update: no coroutine. Its root (PLAYER.Behavior) is its own each update; the game's Think
-- hook runs Think and BodyUpdate each tick. BehaveStart and BehaveUpdate, which GMod's
-- CLuaBehaviour calls, are kept as base_nb2 keeps them: nothing calls them here.

function PLAYER:BehaveStart () end
function PLAYER:BehaveUpdate (interval) end
function PLAYER:Think () end
function PLAYER:BodyUpdate () end

-- How fast it wants to go now: its run, or its walk while it walks.
function PLAYER:CalcDesiredSpeed ()
	local defaults = self.LocomotionDefaults
	return self.state.loco.running and defaults.RunSpeed or defaults.WalkSpeed
end

-------------------------------------------------------------------------------
-- Console commands

-- The text after a command's name, its quotes left off when it is all one quoted.
local function Text (argStr) return argStr:match ('^"(.*)"$') or argStr end

-- A player's own commands, which a bot's client would have sent its server.
local BUILTINS =
{
	say = function (self, _, argStr) self:Say (Text (argStr), false) end,
	say_team = function (self, _, argStr) self:Say (Text (argStr), true) end,
	kill = function (self) self:Kill () end,
	use = function (self, args) if args [1] then self:SelectWeapon (args [1]) end end,
	impulse = function (self, args) self.state.input.impulse = tonumber (args [1]) end
}

-- Runs the console commands of a line as it.
function PLAYER:RunCommand (text)
	for _, command in ipairs (Commands.Parse (text)) do
		self:ClientCommand (command.name, command.args, command.argStr)
	end
end

-- Runs one console command as it: its class's OnCommand first, then a key held or let go, a
-- player's own, then Lua's. Whether anything ran it.
function PLAYER:ClientCommand (name, args, argStr)
	if self:OnCommand (name, args, argStr) then return true end
	local input = self.state.input
	local held = Commands.Hold (input.held, name)
	if held then
		input.held = held
		return true
	end
	local builtin = BUILTINS [name:lower ()]
	if builtin then
		builtin (self, args, argStr)
		return true
	end
	return Player.current.RunConCommand (self, name, args, argStr) and true or false
end

-------------------------------------------------------------------------------
-- The user command

-- What it presses at its next command, in place of what it would: a usercmd's fields, parsed
-- now (refused now when they are not one).
function PLAYER:SetUserCmd (fields) self.state.input.given = Usercmd.New (fields) end

-- Where it looks this tick: what it aims at (unexpired), else the way its body was turned.
-- A point, and whether to look level.
function PLAYER:LookTarget (now)
	local body = self.state.body
	local aim = body.aim
	if aim and now > aim.expires then
		body.aim, aim = nil, nil
	end
	local face = body.face
	body.face = nil
	if aim then
		if aim.entity then return aim.entity:WorldSpaceCenter (), false end
		return aim.at, false
	end
	if face then return face, true end
	return nil
end

-- The command its components mean: toward its locomotion's goal at its pace, its eyes where its
-- body aims (else along its way, else as they are), a jump asked of it, ducking while its body
-- would crouch. Its goal reached, it is let go.
function PLAYER:ComposeUserCmd ()
	local state, now = self.state, Player.current.Now ()
	local loco, body = state.loco, state.body
	local fields = {}
	local pos, goal = self:GetPos (), loco.goal
	local moveYaw
	if goal then
		if Distance2D (pos, goal) > ARRIVE then
			moveYaw = select (2, Usercmd.AnglesTo (pos, goal))
		else
			loco.goal = nil
		end
	end
	local look, level = self:LookTarget (now)
	if look then
		fields.pitch, fields.yaw = Usercmd.AnglesTo (self:EyePos (), look)
		if level then fields.pitch = 0 end
	elseif moveYaw then
		fields.pitch, fields.yaw = 0, moveYaw
	end
	body.onTarget = look ~= nil and not level
	if moveYaw then
		local eyeYaw = fields.yaw or self:EyeAngles ().y
		fields.forward, fields.side = Usercmd.Steer (eyeYaw, moveYaw, loco.speed or loco.pace or self:CalcDesiredSpeed ())
	end
	local buttons = 0
	if loco.jump then
		buttons = Usercmd.Press (buttons, "jump")
		loco.jump = nil
	end
	if body.posture == Puppets.Body.CROUCH then buttons = Usercmd.Press (buttons, "duck") end
	fields.buttons = buttons
	return Usercmd.New (fields)
end

-- Each tick's command (StartCommand): what it was given, else what it means, with the keys its
-- commands hold and an impulse asked; then its class's last word (OnUserCmd), written onto the
-- engine's CUserCmd, and the weapon it names selected.
function PLAYER:StartCommand (cmd)
	self:StepRoute (Player.current.Now ())
	local input = self.state.input
	local given = input.given
	input.given = nil
	local command = Usercmd.With (given or self:ComposeUserCmd (), input.held, input.impulse)
	input.impulse = nil
	command = self:OnUserCmd (command) or command
	Usercmd.Apply (command, cmd, Player.current.Angle)
	if command.weapon then self:SelectWeapon (command.weapon) end
end

-------------------------------------------------------------------------------
-- Its locomotion's walks: a route its class plans (PlanRoute) to a goal, walked waypoint by
-- waypoint (nextsoldier.locomotion.route_walk, teleporters and all) as each command is made, and
-- how it goes (Movement): "moving", "arrived", "stalled" (no nearer its waypoint for
-- route_walk's STALL_TIME) or "idle" (sent nowhere, stopped, or a new life).

-- The points of a route from one point to another, or nil for none: straight there, unless its
-- class plans better (the sandbox player's, over the nav mesh).
function PLAYER:PlanRoute (from, goal) return { from, goal } end

-- Whether a straight walk from one point to another is clear: always, unless its class looks.
function PLAYER:CanWalk (from, to) return true end

-- Walks to goal along a route its class plans; false, and it goes nowhere, when there is none.
function PLAYER:MoveTo (goal)
	local loco = self.state.loco
	local route = self:PlanRoute (self:GetPos (), goal)
	if not route then
		self:StopMoving ()
		return false
	end
	loco.walk, loco.destination, loco.movement = RouteWalk.New (route), goal, "moving"
	return true
end

function PLAYER:Movement () return self.state.loco.movement or "idle" end

-- It stands, going nowhere.
function PLAYER:StopMoving ()
	local loco = self.state.loco
	loco.walk, loco.destination, loco.movement = nil, nil, "idle"
	Puppets.Locomotion:Stop (self)
end

-- The pace it moves at (its root's, each update).
function PLAYER:SetPace (speed) self.state.loco.pace = speed end

-- One step of its walk, as its command is made: there (its destination under its feet, within
-- ARRIVE), it has arrived and stands; stalled, it stands; else it makes for the next waypoint.
function PLAYER:StepRoute (now)
	local loco = self.state.loco
	local walk = loco.walk
	if not walk then return end
	local pos, destination = self:GetPos (), loco.destination
	if Distance2D (pos, destination) <= ARRIVE and math_abs (pos.z - destination.z) <= RouteWalk.REACH_HEIGHT then
		self:StopMoving ()
		loco.movement = "arrived"
		return
	end
	local point = walk:Next (pos, function (p) return self:CanWalk (pos, p) end) or destination
	if walk:Stalled (pos, now) then
		self:StopMoving ()
		loco.movement = "stalled"
		return
	end
	Puppets.Locomotion:Approach (self, point)
end

-------------------------------------------------------------------------------
-- Debugging: the generic debug layer's behavior view, as base_nb2's. What its root holds,
-- as the engine holds it, when it holds anything; else the class's own name for what it does
-- (DebugBehavior).

function PLAYER:DebugStack ()
	local debug = self.state.debug
	if debug and #Player.current.Engine.Stack (self) > 1 then return debug:Stack () end
	local name = self.DebugBehavior or self.NextBotPlayerClass
	return self.NextBotPlayerClass,
	{
		{
			depth = 0,
			name = name,
			short = name
		}
	}
end

function PLAYER:DebugWatch (log)
	local debug = self.state.debug
	if debug then debug:Watch (log) end
	self.DebugBehaviorLog = log
end

function PLAYER:DebugBehaviorChanged (from, to)
	local log = self.DebugBehaviorLog
	if log and from ~= to then log:Event ((from or "(none)") .. " -> " .. to) end
end

-------------------------------------------------------------------------------
-- The hooks' defaults, for a class that does not define one or calls this one through:
-- base_nb2's, and a player's own.

function PLAYER:OnProfile () end
function PLAYER:OnNewEnemy (enemy) end
function PLAYER:OnEnemyChange (old, new) end
function PLAYER:OnLastEnemy (enemy) end
function PLAYER:OnFetchEnemy (a, b) return nil end
function PLAYER:OnSpotted (ent) end
function PLAYER:OnLost (ent) end
function PLAYER:OnComputePath (from, to, ladder) return nil end
function PLAYER:OnUpdateAnimation () return nil end
function PLAYER:OnDeath (dmg) end
function PLAYER:OnStuck () end
-- A console command run as it, before any other hears it: true when the class handled it.
function PLAYER:OnCommand (name, args, argStr) return nil end
-- Its command this tick, to change: another (Usercmd.With, Usercmd.New), or nil for this one.
function PLAYER:OnUserCmd (command) return nil end
-- Whether its vision pays an entity no heed: nil leaves it to the component.
function PLAYER:IsIgnoring (ent) return nil end

-- The class itself, as its module's: what a class built on it reads at load, which a reload of
-- nextsoldier.player (its registry made anew) leaves as it was.
CLASS = PLAYER
Player.Register (Player.ROOT_CLASS, PLAYER)
