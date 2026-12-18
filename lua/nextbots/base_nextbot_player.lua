-- base_nextbot_player: the class every CLuaNextBotPlayer's input controller comes to (nextbot2.player), with
-- base_nextbot2's interface for a player. A bot's input controller is an instance of it (or of a class
-- deriving from it), and the player is handed to each of its methods as me, as the engine's stack
-- hands an action its bot: self is the input controller, which holds what the bot means to do (self.state), me
-- the player, whose own state (its health, team, weapons) is the game's. Its file is NextBot2's
-- nextbots/base_nextbot_player.lua, run with BOT its table (nextbot2.player.LoadFolders).
--   its profile   NextBotDefaults, LocomotionDefaults, BodyDefaults and VisionDefaults, each
--                 bot's own copy reading through to its class's (SetupProfile, OnProfile)
--   its behaviour the engine's Behavior that engine.CreateBotPlayer gave its intention holds
--                 its root at its top: the action BOT.Behavior names in action_registry
--                 (NextBotPlayer, here, or a class's deriving from it), which sets its pace each
--                 update and contains GetInitialAction, as base_nextbot2's root does; the
--                 responder its class equips (GetResponder) beside it, or none
--   its battery   its fatigue and the budget of its costly work (BatteryDefaults), as
--                 base_nextbot2's
--   a player      a regular one in the game: its team, spawns, health, model and loadout are the
--                 gamemode's, as any player's; its class hears of them
--   its life      a player's: alive while the player is (IsAlive), each life begun again
--                 (Reset, from PlayerSpawn), hurt (OnInjured) and killed (OnKilled, OnDeath) by
--                 the game's own hooks, which hand it the damage; told after the game has done
--                 each (OnHurt from PlayerHurt, OnDied from PlayerDeath)
--   components    its locomotion, body and vision answer the engine from Lua tables
--                 (ComponentClass(me, kind), nextbot2.player.COMPONENTS), each its input controller's, which keep what
--                 it means to do on the input controller's state.{loco, body, vision}
-- and what a player has besides:
--   commands      RunCommand(me, text) runs console commands as it, as a client's typed ones: its
--                 class's OnCommand first, then +/- keys held, a player's own (say, say_team,
--                 kill, use, impulse), then Lua's console commands; the engine's nb_command
--                 reaches it through its root
--   moves         FollowPath(me, goal[, how]), ChasePath, PrecisePath keep one move, which its
--                 tick searches for, drives the engine's follower along and settles by telling
--                 its behaviours OnMoveToSuccess(me, move) or OnMoveToFailure(me, move, reason)
--                 (nextbot2.locomotion.move); StopMoving, GetMove. Opt-in: a class may drive its
--                 own paths (engine.Drive) instead, and must not do both at once
--   user command  each tick (StartCommand) it presses what SetUserCmd gave it (once; a
--                 nextbot2.player.usercmd's fields), else what its components mean to do
--                 (ComposeUserCmd), with the keys its commands hold; OnUserCmd has the last word,
--                 but for the jump a drive's end on a ladder presses (engine.LettingGoOfLadder)
local Player = nextbot2.player
local Usercmd = nextbot2.player.usercmd
local Commands = nextbot2.player.commands
local Action = nextbot2.behavior.action
local Battery = nextbot2.behavior.battery
local Registry = action_registry
local PlayerBody = nextbot2.body.player_body
local Move = nextbot2.locomotion.move
local Distance2D = math.geometry.Distance2D
local ipairs, math_min, pcall, select, setmetatable, tonumber, type =
ipairs, math.min, pcall, select, setmetatable, tonumber, type

-- How near its goal it stops (player_body's).
local ARRIVE = PlayerBody.ARRIVE

-- Where a goal stands now: a point, or an entity's position.
local function Where (goal)
	if goal.GetPos then return goal:GetPos () end
	return goal
end

-- Its kept move's drive let go, its keys its class's again.
local function StopDriving (self, me)
	local moving = self.state.moving
	self.state.moving = nil
	if moving and moving.driven then Player.current.Engine.StopDriving (me) end
end

-- The components it overrides, by the engine's names.
local KINDS = { "locomotion", "body", "vision" }

-- The profile's defaults, by component, a player's own: a class sets only the values it
-- changes, in a table of the same name. Its health is not among them: the gamemode spawns it.
BOT.NextBotDefaults = {}
BOT.LocomotionDefaults =
{
	-- its paces: GetDesiredSpeed chooses between them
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
-- (NextBotPlayer, or a class's deriving from it).
BOT.Behavior = "NextBotPlayer"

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
		local speed = inputController:GetDesiredSpeed (me)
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

function Root:InitialContainedAction (me) return InputController (me):GetInitialAction (me) end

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

-- Its profile first, which the class has its say over (OnProfile); then its state, its components and
-- last its root in the engine's Behavior, which hands its actions the player. A class with more
-- calls this through, then builds its own. The engine is bound: no bot player is made where it is
-- not (nextbot2.player.Refused).
function BOT:Initialize (me)
	local engine = Player.current.Engine
	self:SetupProfile (me)
	self:OnProfile (me)
	self.state = { components = {} }
	self:Reset (me)
	self:SetupComponents (me, engine)
	local root = self:GetRootAction (me)
	if root then engine.Insert (me, root, me) end
	local responder = self:GetResponder (me)
	if responder then engine.InsertGroup (me, responder, me) end
	self.state.debug = Action.DebugNpc (me, engine.Stack, engine.GroupStack)
end

-- Its components answer the engine from Lua, each the input controller's own table (its
-- inputController field, reading through to the class's: state.components.of[kind], GetComponent);
-- one the binary does not override is driven from Lua alone through it, and
-- state.components.refused[kind] says why.
function BOT:SetupComponents (me, engine)
	local components = self.state.components
	local refused = engine.OverrideComponentRefused or {}
	components.refused, components.of = {}, {}
	for _, kind in ipairs (KINDS) do
		local class = self:ComponentClass (me, kind)
		local own = class and setmetatable ({ inputController = self }, { __index = class })
		components.of [kind] = own
		local why = not engine.OverrideComponent and "nextbot2.engine has no OverrideComponent" or refused [kind]
		if why then
			components.refused [kind] = why
		elseif own then
			components [kind] = engine.OverrideComponent (me, kind, own)
		end
	end
end

-- The table its component of kind answers from (nil: the engine's own component): the base's.
function BOT:ComponentClass (me, kind) return Player.COMPONENTS [kind] end

-- Its own component of kind, the input controller's (SetupComponents), bound or not; nil when its class has none.
function BOT:GetComponent (me, kind) return self.state.components.of [kind] end

-- Its behaviour (BOT.Behavior), one per bot: a class whose root takes more than its name
-- returns its own, and one whose mode inserts each life's tree itself (engine.End, then
-- engine.Insert: the AI war's soldiers) returns none, so none is in the way.
function BOT:GetRootAction (me) return Registry.New (self.Behavior) end

-- The responder it equips, or none: an optional second tree beside its behaviour, which its
-- intention runs after it and tells the engine's events after it (legs, as L4D2's survivors
-- have). No bot has one by default; a class that wants one returns its first action (a
-- registered action's instance, or a native kind's root made by the binary that registered it).
function BOT:GetResponder (me) end

-- Its first behaviour, an engine action contained under its root; none by default.
function BOT:GetInitialAction (me) end

-- Its vision, for a class that declares its vision (BOT.Vision): made the first time through
-- nextbot2.vision.Vision, as base_nextbot2's is (hostile by its own relations, liking whoever
-- shares a faction, else its default; the class's keys over these), and joined to the factions it
-- is in; afterwards reset, so a new life forgets what the last one knew. The class looks with it
-- (vision:Look ()) and hears its events (vision:Events ()) as it chooses, as the AI war's soldiers do.
local function Sees (self, me)
	if self.vision then
		self.vision:Reset ()
		return
	end
	local settings =
	{
		track = nextbot2.host.current:Marksmanship ().track,
		hostility = "relations",
		defaultDisposition = self.NextBotDefaults.DefaultRelationship or D_NU,
		allyDisposition = D_LI
	}
	for key, value in pairs (self.Vision) do settings [key] = value end
	local vision = nextbot2.vision.Vision (me, settings)
	for _, faction in ipairs (self:GetFactions (me)) do vision:Join (faction) end
	self.vision = vision
end

-- Begins again (TF2's INextBot::Reset): a new life, what its components mean to do and its
-- input afresh, and its vision, where its class declares its sight.
function BOT:Reset (me)
	local state = self.state
	state.life = { alive = true }
	state.loco = { running = true }
	state.body = {}
	state.vision = {}
	state.input = { held = 0 }
	if self.Vision then Sees (self, me) end
	if state.moving then StopDriving (self, me) end
	local function Tell (event, move, reason) Player.current.Engine.Event (me, event, move, reason) end
	state.mover = Move.Mover (Tell, self.Routes)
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
function BOT:GetBattery (me) return self.state.battery end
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
	self:StopMoving (me)
	self:OnDeath (me, dmg)
end

-- Removed: what its root holds ends now, while it is whole. The binary's own EntityRemoved may
-- have let its tree go already, and then there is nothing to end.
function BOT:OnRemove (me)
	pcall (Player.current.Engine.End, me)
end

-------------------------------------------------------------------------------
-- The update: no coroutine. Its root (BOT.Behavior) is its own each update; the game's Think
-- hook runs Think and BodyUpdate each tick. GMod's CLuaBehaviour, which calls BehaveStart and
-- BehaveUpdate on an entity, never runs on a bot player, so it has neither.

function BOT:Think (me) end
function BOT:BodyUpdate (me) end

-- How fast it wants to go now: its run, or its walk while it walks.
function BOT:GetDesiredSpeed (me)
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
function BOT:GetLookTarget (me, now)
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
	local look, level = self:GetLookTarget (me, now)
	if look then
		fields.pitch, fields.yaw = Usercmd.AnglesTo (me:EyePos (), look)
		if level then fields.pitch = 0 end
	elseif moveYaw then
		fields.pitch, fields.yaw = 0, moveYaw
	end
	body.onTarget = look ~= nil and not level
	if moveYaw then
		local eyeYaw = fields.yaw or me:EyeAngles ().y
		fields.forward, fields.side = Usercmd.Steer (eyeYaw, moveYaw, loco.speed or loco.pace or self:GetDesiredSpeed (me))
	end
	local buttons = 0
	if loco.jump then
		buttons = Usercmd.Press (buttons, "jump")
		loco.jump = nil
	end
	if body.posture == Player.Body.CROUCH then buttons = Usercmd.Press (buttons, "duck") end
	fields.buttons = buttons
	return Usercmd.New (fields)
end

-- Each tick's command (StartCommand): what it was given, else what it means, with the keys its
-- commands hold and an impulse asked; then its class's last word (OnUserCmd), written onto the
-- engine's CUserCmd, and the weapon it names selected. While its kept move drives it, its keys
-- are the drive's: nothing is written. Where a drive ended with the game holding it on a ladder,
-- jump is pressed over its class's word until the ladder lets it go (engine.LettingGoOfLadder):
-- GMod's ladders hold a player while its ladder is set, and only the jump key clears it.
function BOT:StartCommand (me, cmd)
	local moving = self.state.moving
	if moving and moving.driven then return end
	local input = self.state.input
	local given = input.given
	input.given = nil
	local command = Usercmd.With (given or self:ComposeUserCmd (me), input.held, input.impulse)
	input.impulse = nil
	command = self:OnUserCmd (me, command) or command
	if Player.current.Engine.LettingGoOfLadder (me) then
		command = Usercmd.With (command, Usercmd.BUTTONS.jump)
	end
	Usercmd.Apply (command, cmd, Player.current.Angle)
	if command.weapon then me:SelectWeapon (command.weapon) end
end

-------------------------------------------------------------------------------
-- Its kept move: the bot player's half of nextbot2.locomotion.move's contract, as base_nextbot2's
-- locomotion keeps one. A behaviour asks once; each tick (UpdateMove) its path is searched for,
-- under the tick's shared budget, the engine's follower driven along it, and the move settled
-- once the follower lets the path go. Opt-in: a class driving its own paths asks none of this.

-- The route names its moves take, each handed to GetPathSpec to price.
BOT.Routes = { [Move.DEFAULT_ROUTE] = true }

-- How often a chase may plan again, and how far its target moves on before it does.
local CHASE_REPLAN, CHASE_DRIFT = 0.5, 64
BOT.CHASE_REPLAN, BOT.CHASE_DRIFT = CHASE_REPLAN, CHASE_DRIFT

--- How its drive pans its eyes along its way (engine.Drive's `pan`, which the binary requires):
--- the rate its eyes turn at, in hertz, their damping (1: critically) and the share of the way's
--- own turn they pursue. Its moves aim at nothing.
---@type table
BOT.DrivePan = { frequency = 2, damping = 1, pursuit = 1 }

-- How the follower let a path go (engine.PathOutcome), and what each settles: arrived, failed (its
-- follower fails a path only where its body cannot go on along it) or stuck (the drive gave the
-- path up, its body stuck past the binary's limit), so a failure is stuck either way. No way there
-- is the search's to say (FAIL_NO_PATH_EXISTS, UpdateMove).
local OUTCOMES =
{
	arrived = { "reached" },
	failed  = { "failed", Move.FAIL_STUCK },
	stuck   = { "failed", Move.FAIL_STUCK }
}

-- A path follower for its moves: NextBot2's, calibrated to follow.
function BOT:NewPath (me) return Path ("follow") end

-- Whether its hull fits the mesh's areas and openings: its host's (nextbot2.host).
function BOT:PathClearance (me) return nextbot2.host.current:PathClearance (me) end

-- Its path's cost as the engine's search takes it, for a route its moves name (one of Routes):
-- its walker's limits and clearance, laid where its body fits. A class prices its own routes by
-- returning another spec for them (a pricer's handle, its rooms...); fit is set after it.
function BOT:GetPathSpec (me, route)
	local profile = self.LocomotionDefaults
	return
	{
		clearance = self:PathClearance (me),
		jumpHeight = profile.MaxJumpHeight,
		deathDropHeight = profile.DeathDropHeight
	}
end

--- Keeps a move to a goal that stands, or nearly, as an entity's `FollowPath` does (the core
--- contract, nextbot2.contract): searched and driven by its tick (`UpdateMove`), its behaviours told
--- how it ended. Asked again for the same goal and route, the move under way.
---@param me Player The bot player.
---@param goal Vector|Entity A point, or an entity where it stands.
---@param how? table `{ tolerance?, route? }`: how near counts, and a route in `BOT.Routes`.
---@return table move The move kept (nextbot2.locomotion.move's).
function BOT:FollowPath (me, goal, how) return self.state.mover:Start (Move.FOLLOW, goal, how) end

--- Keeps a chase of a moving target, laid again once it has moved on.
---@param me Player The bot player.
---@param target Entity The body chased.
---@param how? table `{ tolerance?, route? }`, as `FollowPath` takes it.
---@return table move The move kept.
function BOT:ChasePath (me, target, how) return self.state.mover:Start (Move.CHASE, target, how) end

--- Keeps a move to a spot to stand on exactly, its path laid to the precise mode.
---@param me Player The bot player.
---@param goal Vector The spot.
---@param how? table `{ tolerance?, route? }`, as `FollowPath` takes it.
---@return table move The move kept.
function BOT:PrecisePath (me, goal, how) return self.state.mover:Start (Move.PRECISE, goal, how) end

--- The move it keeps.
---@param me Player The bot player.
---@return table? move The move under way, or nil.
function BOT:GetMove (me) return self.state.mover:Current () end

--- Ends the move it keeps quietly, and lets its drive go.
---@param me Player The bot player.
---@return nil
function BOT:StopMoving (me)
	self.state.mover:Stop ()
	StopDriving (self, me)
end

-- Its kept move, a tick on (the game's Think, before Think): a move replaced or stopped lets its
-- drive go; one not yet laid is searched for (nil: the budget spent, asked again next tick); a
-- laid one is settled once the follower lets its path go, and a chase is laid again once its
-- target has moved on.
function BOT:UpdateMove (me)
	local state = self.state
	local mover, moving = state.mover, state.moving
	local move = mover:Current ()
	if moving and moving.move ~= move then
		StopDriving (self, me)
		moving = nil
	end
	if not move then return end
	local bound, now = Player.current.Engine, Player.current.Now ()
	if not moving then
		state.movePath = state.movePath or self:NewPath (me)
		moving = { move = move, path = state.movePath }
		state.moving = moving
	end
	if moving.driven then
		local settled = OUTCOMES [bound.PathOutcome (me)]
		if settled then
			StopDriving (self, me)
			mover:Settle (settled [1], settled [2])
			return
		end
		if move.kind ~= Move.CHASE or now - moving.laidAt < CHASE_REPLAN then return end
		if Distance2D (Where (move.goal), moving.laidFor) < CHASE_DRIFT then return end
	end
	if not state.life.measures then
		state.life.measures = self:GetBodyMeasures (me)
		bound.SetBodyMeasures (me, state.life.measures)
	end
	-- one path kept a life: laid to its move's mode, and the move's own tolerance, each time
	Path.Calibrate (moving.path, Path.Mode (move.kind), move.tolerance)
	local goal = Where (move.goal)
	local spec = self:GetPathSpec (me, move.route)
	spec.fit = state.life.measures
	local found = self:ComputePath (me, moving.path, Vector (goal.x, goal.y, goal.z), spec)
	if found == nil then return end
	if not (found and moving.path:IsValid ()) then
		StopDriving (self, me)
		mover:Settle ("unreachable")
		return
	end
	bound.Drive (
		me,
		{
			now = now,
			interval = engine.TickInterval (),
			speed = state.loco.pace or self:GetDesiredSpeed (me),
			pan = self.DrivePan,
			path = moving.path
		}
	)
	moving.driven, moving.laidAt, moving.laidFor = true, now, { x = goal.x, y = goal.y, z = goal.z }
end

--- Whether it is moving across the ground (a fall straight down is not).
---@param me Player The bot player.
---@return boolean moving True while it crosses the ground.
function BOT:IsMoving (me) return me:GetVelocity ():Length2DSqr () > 1 end

--- Whether it has come to its goal, by the rule both bodies arrive by (nextbot2.locomotion.move's
--- Arrived), its hull's height the most the goal may lie under its feet.
---@param me Player The bot player.
---@param goal Vector The goal.
---@param within number How near counts across the ground, in units.
---@return boolean arrived True once it has come to the goal.
function BOT:HasArrivedAt (me, goal, within)
	local mins, maxs = me:GetCollisionBounds ()
	return Move.Arrived (me:GetPos (), goal, within, maxs.z - mins.z)
end

--- Its distance to a point, or to a body where it stands.
---@param me Player The bot player.
---@param target Vector|Entity What it measures to.
---@return number distance In units.
function BOT:DistanceTo (me, target)
	if isentity (target) then target = target:GetPos () end
	return me:GetPos ():Distance (target)
end

--- Turns it toward a point, or a body where it stands: its body faces it at its next command,
--- where it aims at nothing (GetLookTarget).
---@param me Player The bot player.
---@param target Vector|Entity What it turns to.
---@return nil
function BOT:FaceTowards (me, target)
	if isentity (target) then target = target:GetPos () end
	self.state.body.face = target
end

-------------------------------------------------------------------------------
-- Enemies, sight and relations: the core contract's (nextbot2.contract), base_nextbot2's with the
-- player as me. A bot player's vision is its class's choice: a class that declares its sight
-- (BOT.Vision) is given one at spawn (Sees, above), kept as the input controller's `vision`; one
-- that declares none has none and pays nothing for it, and the getters answer as a body that sees
-- nothing. Its relations are its own: the factions it is in, which every vision reads of it
-- (nextbot2.vision's Factions), and how it regards another by them.

--- A class's own vision, as base_nextbot2's `ENT.Vision`: nil, so a bot player has none. A class
--- that sets it (the keys of `nextbot2.vision.Vision`: reaction, memory, range, fieldOfView,
--- noticeNear...) is given a vision at spawn by them.
---@type table?
BOT.Vision = nil

--- The enemy its vision has settled on, while it is there.
---@param me Player The bot player.
---@return Entity? enemy Nil without a vision, or with no enemy.
function BOT:GetEnemy (me)
	local vision = self.vision
	if not vision then return nil end
	local enemy = vision:Enemy ()
	return IsValid (enemy) and enemy or nil
end

--- Whether it has an enemy.
---@param me Player The bot player.
---@return boolean has True while GetEnemy answers one.
function BOT:HasEnemy (me) return self:GetEnemy (me) ~= nil end

--- Whether an entity is in sight, as of its vision's last look.
---@param me Player The bot player.
---@param ent Entity The entity asked of.
---@return boolean visible False without a vision.
function BOT:CanSeeEntity (me, ent)
	local vision = self.vision
	return vision ~= nil and vision:Visible (ent)
end

-- The factions it joined itself, kept on its input controller across its lives.
local function Joined (self)
	self.joinedFactions = rawget (self, "joinedFactions") or {}
	return self.joinedFactions
end

--- Puts it in a faction, and its vision too where it has one. Bots sharing a faction like each other.
---@param me Player The bot player.
---@param faction string The faction's name.
---@return nil
function BOT:JoinFaction (me, faction)
	local joined = Joined (self)
	for _, held in ipairs (joined) do
		if held == faction then return end
	end
	joined [#joined + 1] = faction
	if self.vision then self.vision:Join (faction) end
end

--- Takes it out of a faction it joined, and its vision too where it has one.
---@param me Player The bot player.
---@param faction string The faction's name.
---@return nil
function BOT:LeaveFaction (me, faction)
	local joined = Joined (self)
	for i, held in ipairs (joined) do
		if held == faction then
			table.remove (joined, i)
			if self.vision then self.vision:Leave (faction) end
			return
		end
	end
end

--- The factions it is in: its mode's for a player (the host's PlayerFactions, where it has one),
--- then those it joined, each once.
---@param me Player The bot player.
---@return table factions A list of faction names.
function BOT:GetFactions (me)
	local host, factions, seen = nextbot2.host.current, {}, {}
	local function Add (faction)
		if seen [faction] then return end
		seen [faction] = true
		factions [#factions + 1] = faction
	end
	if host and host.PlayerFactions then
		for _, faction in ipairs (host:PlayerFactions (me) or {}) do Add (faction) end
	end
	for _, faction in ipairs (Joined (self)) do Add (faction) end
	return factions
end

--- How it regards another, as a vision's relations do with none set of its own: liking whoever
--- shares a faction (D_LI), else its default (`NextBotDefaults.DefaultRelationship`, D_NU where
--- none).
---@param me Player The bot player.
---@param other Entity The body regarded.
---@return number disposition GMod's `D_*`.
---@return number priority 0: a bot player sets no priorities.
function BOT:GetDisposition (me, other)
	local theirs = {}
	for _, faction in ipairs (nextbot2.vision.Factions (other) or {}) do theirs [faction] = true end
	for _, faction in ipairs (self:GetFactions (me)) do
		if theirs [faction] then return D_LI, 0 end
	end
	return self.NextBotDefaults.DefaultRelationship or D_NU, 0
end

-------------------------------------------------------------------------------
-- Its spatial queries, base_nextbot2's with the player as me: asked without moving it or laying a
-- path, by the binary's walk over the mesh (nextbot2.world.travel), priced by its path spec for a
-- route it takes (GetPathSpec, the default where none is named) and the annotations binding it.

local Travel = nextbot2.world.travel

local function Queries () return Travel.Default (navmesh, nextbot2.engine, Vector) end

-- Every path it follows, { path, owner }s: its kept move's, then each action's own kept as
-- self.path, found on the engine's stacks (nextbot2.behavior.action's PathsOf).
function BOT:GetPaths (me)
	local moving = self.state.moving
	return nextbot2.behavior.action.PathsOf (me, moving and moving.path)
end

-- The spec its queries are priced by, for route.
function BOT:GetTravelSpec (me, route)
	route = route or Move.DEFAULT_ROUTE
	if not self.Routes [route] then error ("no route its body takes is " .. tostring (route), 3) end
	local spec = self:GetPathSpec (me, route)
	spec.annotations = self:GetPricedAnnotations (me)
	return spec
end

function BOT:CanReach (me, goal, route) return Queries ():CanReach (me, self:GetTravelSpec (me, route), goal) end

function BOT:GetTravelDistance (me, goal, route)
	return Queries ():Distance (me, self:GetTravelSpec (me, route), goal)
end

function BOT:GetReachableAreas (me, range, route)
	return Queries ():Areas (me, self:GetTravelSpec (me, route), range)
end

function BOT:GetNearestReachableArea (me, goal, range, route)
	return Queries ():Nearest (me, self:GetTravelSpec (me, route), goal, range)
end

-------------------------------------------------------------------------------
-- Its paths: searched for by the engine on the player itself (a NextBotPlayer is an INextBot: no
-- other body stands in for it), as base_nextbot2's are.

-- Its annotations as its path's cost reads them (info_annotator's closed areas and factors for
-- its class, its team, a player), or nil where none prices.
function BOT:GetPricedAnnotations (me)
	local Annotator = nav_notes.Annotator
	return Annotator and Annotator ():BriefPathCost (me) or nil
end

-- What its locomotion and body answer the engine of its legs and hull (engine.SetBodyMeasures's measures),
-- read from the player and its profile: the step its movement takes, the jump and the drop its
-- paths are planned by, its hulls standing and crouched, what stops a player. Given the binary
-- once a life (its hull is the gamemode's to set as it spawns), never asked for.
function BOT:GetBodyMeasures (me)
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
	spec.annotations = self:GetPricedAnnotations (me)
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
function BOT:GetAnimation (me) return nil end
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
