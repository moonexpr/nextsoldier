-- base_nextbot_player: the class every CLuaNextBotPlayer's input controller comes to (nextbot2.player), with
-- base_nextbot2's interface for a player. A bot's input controller is an instance of it (or of a class
-- deriving from it), and the player is handed to each of its methods as me, as the engine's stack
-- hands an action its bot: self is the input controller, which holds what the bot means to do (self.state), me
-- the player, whose own state (its health, team, weapons) is the game's. Its file is NextBot2's
-- nextbots/base_nextbot_player.lua, run with BOT its table (nextbot2.player.LoadFolders).
--   its profile   NextBotDefaults, LocomotionDefaults, BodyDefaults and VisionDefaults, each
--                 bot's own copy reading through to its class's (SetupProfile, OnProfile)
--   its behaviour the engine's Behavior that player.CreateNextBot2 gave its intention holds
--                 its root at its top: the action BOT.Behavior names in action_registry
--                 (NextBotPlayer, here, or a class's deriving from it), which sets its pace each
--                 update and contains InitialAction, as base_nextbot2's root does; its legs
--                 (BOT.Legs) beside it
--   its battery   its fatigue and the budget of its costly work (BatteryDefaults), as
--                 base_nextbot2's
--   a player      a regular one in the game: its team, spawns, health, model and loadout are the
--                 gamemode's, as any player's; its class hears of them
--   its life      a player's: alive while the player is (IsAlive), each life begun again
--                 (Reset, from PlayerSpawn), hurt (OnInjured) and killed (OnKilled, OnDeath) by
--                 the game's own hooks, which hand it the damage; told after the game has done
--                 each (OnHurt from PlayerHurt, OnDied from PlayerDeath)
--   components    its locomotion, body and vision answer the engine from its actors
--                 (Actor(me, kind), nextbot2.player.actors), each its input controller's, which keep what
--                 it means to do on the input controller's state.{loco, body, vision}
-- and what a player has besides:
--   commands      RunCommand(me, text) runs console commands as it, as a client's typed ones: its
--                 class's OnCommand first, then +/- keys held, a player's own (say, say_team,
--                 kill, use, impulse), then Lua's console commands; the engine's nb_command
--                 reaches it through its root
--   user command  each tick (StartCommand) it presses what SetUserCmd gave it (once; a
--                 nextbot2.player.usercmd's fields), else what its components mean to do
--                 (ComposeUserCmd), with the keys its commands hold; OnUserCmd has the last word
local Player = nextbot2.player
local Usercmd = nextbot2.player.usercmd
local Commands = nextbot2.player.commands
local Actors = nextbot2.player.actors
local Action = nextbot2.behavior.action
local Battery = nextbot2.behavior.battery
local Registry = action_registry
local PlayerBody = nextbot2.body.player_body
local Distance2D = math.geometry.Distance2D
local ipairs, math_min, pcall, select, setmetatable, tonumber, type =
ipairs, math.min, pcall, select, setmetatable, tonumber, type

-- How near its goal it stops (player_body's).
local ARRIVE = PlayerBody.ARRIVE

-- The components it actors, by the engine's names.
local KINDS = { "locomotion", "body", "vision" }

-- The profile's defaults, by component, a player's own: a class sets only the values it
-- changes, in a table of the same name. Its health is not among them: the gamemode spawns it.
BOT.NextBotDefaults = {}
BOT.LocomotionDefaults =
{
	-- its paces: CalcDesiredSpeed chooses between them
	WalkSpeed = 200,
	RunSpeed = 400,
	-- what a path is planned by
	StepHeight = 18,
	MaxJumpHeight = 58,
	DeathDropHeight = 200
}
BOT.BodyDefaults =
{
	HullWidth = 32,
	HullHeight = 72,
	CrouchHullHeight = 36
}
BOT.VisionDefaults =
{
	FieldOfView = 90,
	MaxVisionRange = 2000,
	MinRecognizeTime = 0.2
}

-- Its battery (nextbot2.behavior.battery), base_nextbot2's: its capacity, recharge a second,
-- the charge it is spent at and the one it recovers at; what its actions cost and what clever
-- play gives back.
BOT.BatteryDefaults =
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
BOT.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "VisionDefaults", "BatteryDefaults" }

-- What it runs, by name in action_registry: its behaviour, the action at its Behavior's root
-- (NextBotPlayer, or a class's deriving from it), and its legs', the tree beside it, or none.
BOT.Behavior = "NextBotPlayer"
BOT.Legs = nil

-------------------------------------------------------------------------------
-- Its root: NextBotPlayer, the action at its Behavior's top, as base_nextbot2's NextBot2, handed
-- the player (me), whose input controller it reaches by nextbot2.player.InputController. A class with more to do each
-- update registers its own, deriving from this one, and names it:
--
--   local Base = action_registry.Get("NextBotPlayer")
--   local Mine = action_registry.Register("Mine", {}, "NextBotPlayer")
--   function Mine:Update(me, interval)
--       Base.Update(self, me, interval)
--       ...
--       return self:Continue()
--   end
--   BOT.Behavior = "Mine"

local InputController = Player.InputController
local Root = Registry.Register ("NextBotPlayer", {})
BOT.ROOT = Root

-- Alive, its pace: the class's, held to its walk while its battery is exhausted; faster than its
-- walk, a sprint, which its battery pays for by the second.
function Root:Update (me, interval)
	local inputController = InputController (me)
	if inputController:IsAlive (me) then
		local walk = inputController.LocomotionDefaults.WalkSpeed
		local speed = inputController:CalcDesiredSpeed (me)
		if inputController:IsExhausted (me) then speed = math_min (speed, walk) end
		if speed > walk then inputController:SpendBattery (me, "SprintCost", interval) end
		inputController.state.loco.pace = speed
	end
	return self:Continue ()
end

-- Its battery exhausted, it would rather retreat a while: asked last, so what it runs answers
-- first.
function Root:ShouldRetreat (me)
	if InputController (me):IsExhausted (me) then return Action.ANSWER_YES end
end

function Root:InitialContainedAction (me) return InputController (me):InitialAction (me) end

-- nb_command: the command is one it runs.
function Root:OnCommandString (me, command)
	InputController (me):RunCommand (me, command)
	return self:TryContinue ()
end

function Root:OnStuck (me)
	InputController (me):OnStuck (me)
	return self:TryContinue ()
end

-------------------------------------------------------------------------------
-- The bot: setup, life

-- Gives the input controller its own copy of each profile table, under the same name, reading through to its
-- class's (each class's to its base's).
function BOT:SetupProfile (me)
	local class = Player.Get (self.ClassName)
	for _, key in ipairs (self.ProfileTables) do
		self [key] = setmetatable ({}, { __index = class [key] })
	end
end

-- Its profile first, which the class has its say over (OnProfile); then its state, its actors and
-- last its root in the engine's Behavior, which hands its actions the player. A class with more
-- calls this through, then builds its own. Without the binary its root is run from Lua
-- (UpdateUnbound), and state.unbound says why.
function BOT:Initialize (me)
	local engine = Player.current.Engine
	self:SetupProfile (me)
	self:OnProfile (me)
	self.state = { actors = {} }
	self:Reset (me)
	self:ActorComponents (me, engine)
	local root = self:RootAction (me)
	if engine.Insert then
		if root then engine.Insert (me, root, me) end
		local legs = self:LegsAction (me)
		if legs then engine.InsertGroup (me, legs, me) end
		self.state.debug = Action.DebugNpc (me, engine.Stack, engine.GroupStack)
	else
		self.state.unbound = engine.refused or "nextbot2.engine is not bound"
		self.state.root = root and { action = root }
	end
end

-- Unbound, its root is started at its first tick and updated each one after with the time
-- since, as the engine would (an InitialAction, the engine's, is not run); bound, the engine
-- runs it.
function BOT:UpdateUnbound (me, now)
	local root = self.state.root
	if not root then return end
	if not root.at then
		if root.action.OnStart then root.action:OnStart (me) end
	else
		root.action:Update (me, now - root.at)
	end
	root.at = now
end

-- Its components answer the engine from its actors, each the input controller's own (its
-- inputController field, reading through to the class's actor: state.actors.of[kind], ActorOf);
-- one the binary does not actor is driven from Lua alone through it, and state.actors.refused[kind]
-- says why.
function BOT:ActorComponents (me, engine)
	local actors = self.state.actors
	local refused = engine.actor_refused or {}
	actors.refused, actors.of = {}, {}
	for _, kind in ipairs (KINDS) do
		local actor = self:Actor (me, kind)
		local own = actor and setmetatable ({ inputController = self }, { __index = actor })
		actors.of [kind] = own
		local why = not engine.Actor and "nextbot2.engine has no Actor" or refused [kind]
		if why then
			actors.refused [kind] = why
		elseif own then
			actors [kind] = engine.Actor (me, kind, own)
		end
	end
end

-- The actor its component of kind answers from (nil: the component's own): the base's.
function BOT:Actor (me, kind) return Actors.DEFAULTS [kind] end

-- Its own actor of kind, the input controller's (ActorComponents), bound or not; nil when its class has none.
function BOT:ActorOf (me, kind) return self.state.actors.of [kind] end

-- Its behaviour (BOT.Behavior), one per bot: a class whose root takes more than its name
-- returns its own, and one whose mode inserts each life's tree itself (engine.End, then
-- engine.Insert: the AI war's soldiers) returns none, so none is in the way.
function BOT:RootAction (me) return Registry.New (self.Behavior) end

-- Its legs' first action (BOT.Legs), or none: a class whose legs take more than a name (a
-- native kind's config, made by the binary that registered the kind) returns its own.
function BOT:LegsAction (me)
	if self.Legs then return Registry.New (self.Legs) end
end

-- Its first behaviour, an engine action contained under its root; none by default.
function BOT:InitialAction (me) end

-- Begins again (TF2's INextBot::Reset): a new life, what its components mean to do and its
-- input afresh.
function BOT:Reset (me)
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
function BOT:Battery (me) return self.state.battery end
function BOT:IsExhausted (me) return self.state.battery:Exhausted (Player.current.Now ()) end

-- An action's cost drawn from its battery: a BatteryDefaults name (SprintCost) or an amount,
-- scaled; what it spent.
function BOT:SpendBattery (me, cost, scale)
	local amount = type (cost) == "string" and self.BatteryDefaults [cost] or cost
	return self.state.battery:Draw (Player.current.Now (), (amount or 0) * (scale or 1))
end

-- Clever play rewarded: a BatteryDefaults name (ManeuverReward) or an amount.
function BOT:RewardBattery (me, reward)
	local amount = type (reward) == "string" and self.BatteryDefaults [reward] or reward
	self.state.battery:Reward (Player.current.Now (), amount or 0)
end

function BOT:IsAlive (me) return me:Alive () end
function BOT:IsDead (me) return not self:IsAlive (me) end
function BOT:IsDown (me) return false end

-- A life begins (PlayerSpawn).
function BOT:OnSpawn (me) self:Reset (me) end

-- Hurt, before the damage is taken: whoever did it is remembered.
function BOT:OnInjured (me, dmg)
	local attacker = dmg:GetAttacker ()
	if attacker ~= me then self.state.attacker = attacker end
end

-- Dead (DoPlayerDeath): this life over, where it was going and looking let go, then the
-- class's OnDeath.
function BOT:OnKilled (me, dmg)
	local state = self.state
	state.life.alive = false
	state.loco.goal = nil
	state.body.aim = nil
	self:OnDeath (me, dmg)
end

-- Removed: what its root holds ends now, while it is whole. The binary's own EntityRemoved may
-- have let its tree go already, and then there is nothing to end.
function BOT:OnRemove (me)
	if not self.state.unbound then pcall (Player.current.Engine.End, me) end
end

-------------------------------------------------------------------------------
-- The update: no coroutine. Its root (BOT.Behavior) is its own each update; the game's Think
-- hook runs Think and BodyUpdate each tick. BehaveStart and BehaveUpdate, which GMod's
-- CLuaBehaviour calls on an entity, are kept as base_nextbot2 keeps them: nothing calls them here.

function BOT:BehaveStart (me) end
function BOT:BehaveUpdate (me, interval) end
function BOT:Think (me) end
function BOT:BodyUpdate (me) end

-- How fast it wants to go now: its run, or its walk while it walks.
function BOT:CalcDesiredSpeed (me)
	local defaults = self.LocomotionDefaults
	return self.state.loco.running and defaults.RunSpeed or defaults.WalkSpeed
end

-------------------------------------------------------------------------------
-- Console commands

-- The text after a command's name, its quotes left off when it is all one quoted.
local function Text (argStr) return argStr:match ('^"(.*)"$') or argStr end

-- A player's own commands, which a bot's client would have sent its server: (inputController, me,
-- args, argStr).
local BUILTINS =
{
	say = function (_, me, _, argStr) me:Say (Text (argStr), false) end,
	say_team = function (_, me, _, argStr) me:Say (Text (argStr), true) end,
	kill = function (_, me) me:Kill () end,
	use = function (_, me, args) if args [1] then me:SelectWeapon (args [1]) end end,
	impulse = function (self, _, args) self.state.input.impulse = tonumber (args [1]) end
}

-- Runs the console commands of a line as it.
function BOT:RunCommand (me, text)
	for _, command in ipairs (Commands.Parse (text)) do
		self:ClientCommand (me, command.name, command.args, command.argStr)
	end
end

-- Runs one console command as it: its class's OnCommand first, then a key held or let go, a
-- player's own, then Lua's. Whether anything ran it.
function BOT:ClientCommand (me, name, args, argStr)
	if self:OnCommand (me, name, args, argStr) then return true end
	local input = self.state.input
	local held = Commands.Hold (input.held, name)
	if held then
		input.held = held
		return true
	end
	local builtin = BUILTINS [name:lower ()]
	if builtin then
		builtin (self, me, args, argStr)
		return true
	end
	return Player.current.RunConCommand (me, name, args, argStr) and true or false
end

-------------------------------------------------------------------------------
-- The user command

-- What it presses at its next command, in place of what it would: a usercmd's fields, parsed
-- now (refused now when they are not one).
function BOT:SetUserCmd (me, fields) self.state.input.given = Usercmd.New (fields) end

-- Where it looks this tick: what it aims at (unexpired), else the way its body was turned.
-- A point, and whether to look level.
function BOT:LookTarget (me, now)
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
function BOT:ComposeUserCmd (me)
	local state, now = self.state, Player.current.Now ()
	local loco, body = state.loco, state.body
	local fields = {}
	local pos, goal = me:GetPos (), loco.goal
	local moveYaw
	if goal then
		if Distance2D (pos, goal) > ARRIVE then
			moveYaw = select (2, Usercmd.AnglesTo (pos, goal))
		else
			loco.goal = nil
		end
	end
	local look, level = self:LookTarget (me, now)
	if look then
		fields.pitch, fields.yaw = Usercmd.AnglesTo (me:EyePos (), look)
		if level then fields.pitch = 0 end
	elseif moveYaw then
		fields.pitch, fields.yaw = 0, moveYaw
	end
	body.onTarget = look ~= nil and not level
	if moveYaw then
		local eyeYaw = fields.yaw or me:EyeAngles ().y
		fields.forward, fields.side = Usercmd.Steer (eyeYaw, moveYaw, loco.speed or loco.pace or self:CalcDesiredSpeed (me))
	end
	local buttons = 0
	if loco.jump then
		buttons = Usercmd.Press (buttons, "jump")
		loco.jump = nil
	end
	if body.posture == Actors.Body.CROUCH then buttons = Usercmd.Press (buttons, "duck") end
	fields.buttons = buttons
	return Usercmd.New (fields)
end

-- Each tick's command (StartCommand): what it was given, else what it means, with the keys its
-- commands hold and an impulse asked; then its class's last word (OnUserCmd), written onto the
-- engine's CUserCmd, and the weapon it names selected.
function BOT:StartCommand (me, cmd)
	local input = self.state.input
	local given = input.given
	input.given = nil
	local command = Usercmd.With (given or self:ComposeUserCmd (me), input.held, input.impulse)
	input.impulse = nil
	command = self:OnUserCmd (me, command) or command
	Usercmd.Apply (command, cmd, Player.current.Angle)
	if command.weapon then me:SelectWeapon (command.weapon) end
end

-------------------------------------------------------------------------------
-- Its paths: searched for by the engine on the player itself (a NextBotPlayer is an INextBot: no
-- other body stands in for it), as base_nextbot2's are.

-- Its annotations as its path's cost reads them (info_annotator's closed areas and factors for
-- its class, its team, a player), or nil where none prices.
function BOT:PricedAnnotations (me)
	local Annotator = nextbot2.world.Annotator
	return Annotator and Annotator ():BriefPathCost (me) or nil
end

-- What its locomotion and body answer the engine of its legs and hull (engine.Body's measures),
-- read from the player and its profile: the step its movement takes, the jump and the drop its
-- paths are planned by, its hulls standing and crouched, what stops a player. Given the binary
-- once a life (its hull is the gamemode's to set as it spawns), never asked for.
function BOT:BodyMeasures (me)
	local profile = self.LocomotionDefaults
	local mins, maxs = me:GetHull ()
	local _, duckMaxs = me:GetHullDuck ()
	return
	{
		stepHeight = me:GetStepSize (),
		maxJumpHeight = profile.MaxJumpHeight,
		deathDropHeight = profile.DeathDropHeight,
		hullWidth = maxs.x - mins.x,
		standHeight = maxs.z,
		crouchHeight = duckMaxs.z,
		solidMask = MASK_PLAYERSOLID,
		climbs = true,
		jumpsGaps = true
	}
end

-- path (a PathFollower) computed to goal by the engine's own search, priced by spec with no Lua a
-- link (a path spec without cost or extra: a walker, its rooms, its clearance), the annotations
-- binding it added, under the budget every bot's searches share in a tick (Path.ComputeBudgeted):
-- whether it found the goal, or nil where the tick's budget is spent, to ask again next tick. A
-- search a debugger watches (DebugPathWatch, on it or on the player) is reported as OnPathComputed.
function BOT:ComputePath (me, path, goal, spec)
	spec.annotations = self:PricedAnnotations (me)
	local watch = self.DebugPathWatch or me.DebugPathWatch
	local began = watch and SysTime ()
	local found = Path.ComputeBudgeted (path, me, goal, spec)
	if not watch or found == nil then return found end

	local Debug = nextbot2.host.current:PathDebug ()
	local points, areaIds, lastArea = {}, {}, nil
	for i, segment in ipairs (path:GetAllSegments () or {}) do
		points [i] = { pos = segment.pos, move = Debug.MoveOfSegment (segment.type) }
		if IsValid (segment.area) then
			lastArea = segment.area
			areaIds [#areaIds + 1] = lastArea:GetID ()
		end
	end
	hook.Run ("OnPathComputed", me, Debug.NewPathReport (
		{
			source = Debug.SOURCE_ENGINE,
			strategy = self.ClassName .. ":engine.ComputePath",
			start = me:GetPos (),
			goal = goal,
			found = found,
			points = points,
			areaIds = areaIds,
			totalCost = lastArea and lastArea:GetCostSoFar () or nil,
			microseconds = (SysTime () - began) * 1e6,
			computedAt = CurTime ()
		}
	))
	return found
end

-------------------------------------------------------------------------------
-- Debugging: the generic debug layer's behavior view, as base_nextbot2's. What its root holds,
-- as the engine holds it, when it holds anything; else the class's own name for what it does
-- (DebugBehavior).

function BOT:DebugStack (me)
	local debug = self.state.debug
	if debug and #Player.current.Engine.Stack (me) > 1 then return debug:Stack () end
	local name = self.DebugBehavior or self.ClassName
	return self.ClassName,
	{
		{
			depth = 0,
			name = name,
			short = name
		}
	}
end

function BOT:DebugWatch (me, log)
	local debug = self.state.debug
	if debug then debug:Watch (log) end
	self.DebugBehaviorLog = log
end

function BOT:DebugBehaviorChanged (me, from, to)
	local log = self.DebugBehaviorLog
	if log and from ~= to then log:Event ((from or "(none)") .. " -> " .. to) end
end

-------------------------------------------------------------------------------
-- The hooks' defaults, for a class that does not define one or calls this one through:
-- base_nextbot2's, and a player's own, each handed the player first.

function BOT:OnProfile (me) end
function BOT:OnNewEnemy (me, enemy) end
function BOT:OnEnemyChange (me, old, new) end
function BOT:OnLastEnemy (me, enemy) end
function BOT:OnSpotted (me, ent) end
function BOT:OnLost (me, ent) end
function BOT:OnComputePath (me, from, to, ladder) return nil end
function BOT:OnUpdateAnimation (me) return nil end
function BOT:OnDeath (me, dmg) end
-- After the game has done it (PlayerHurt, PlayerDeath), where OnInjured (EntityTakeDamage) and
-- OnKilled (DoPlayerDeath) come before: hurt, only by damage the game let through; dead, among the
-- death hooks, in no order of theirs.
function BOT:OnHurt (me, attacker, healthLeft, damage) end
function BOT:OnDied (me, inflictor, attacker) end
function BOT:OnStuck (me) end
-- A console command run as it, before any other hears it: true when the class handled it.
function BOT:OnCommand (me, name, args, argStr) return nil end
-- Its command this tick, to change: another (Usercmd.With, Usercmd.New), or nil for this one.
function BOT:OnUserCmd (me, command) return nil end
-- Whether its vision pays an entity no heed: nil leaves it to the component.
function BOT:IsIgnoring (me, ent) return nil end
