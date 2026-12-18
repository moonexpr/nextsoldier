-- base_nextbot_player: the class every CLuaNextBotPlayer's input controller comes to (nextbot2.player), with
-- base_nextbot2's interface for a player. A bot player's input controller is an instance of it (or of a class
-- deriving from it), and the player is handed to each of its methods as me, as the engine's stack
-- hands an action its actor: self is the input controller, which holds what the bot player means to do (self.state), me
-- the player, whose own state (its health, team, weapons) is the game's. Its file is NextBot2's
-- nextbots/base_nextbot_player.lua, run with BOT its table (nextbot2.player.LoadFolders).
--   its profile   NextBotDefaults, LocomotionDefaults, BodyDefaults and VisionDefaults, each
--                 bot player's own copy reading through to its class's (SetupProfile, OnProfile)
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
--                 (GetComponentClass(me, kind), nextbot2.player.COMPONENTS), each its input
--                 controller's, which keep what it means to do on the input controller's
--                 state.{loco, body, vision}
-- and what a player has besides:
--   commands      RunCommand(me, text) runs console commands as it, as a client's typed ones: its
--                 class's OnCommand first, then +/- keys held, a player's own (say, say_team,
--                 kill, use, impulse), then Lua's console commands; the engine's nb_command
--                 reaches it through its root
--   moves         FollowPath(me, goal[, how]), ChasePath, PrecisePath keep one move, which its
--                 tick searches for, dispatches the engine's follower along and settles by telling
--                 its behaviours OnMoveToSuccess(me, move) or OnMoveToFailure(me, move, reason)
--                 (nextbot2.locomotion.move); StopMoving, GetMove. Opt-in: a class may search
--                 (ComputePath) and dispatch (DispatchVInputs) its own paths instead, and must not do both at
--                 once; either gives the engine its body's measures (GetBodyMeasures) once a life
--   user command  each tick no kept move dispatches it (StartCommand) it presses what SetVInputCmd gave
--                 it (once; a nextbot2.player.vinputcmd's fields), else what its components mean to do
--                 (ComposeVInputCmd), with the keys its commands hold; OnVInputCmd has the last word,
--                 but for the jump a dispatch's end on a ladder presses (engine.LettingGoOfLadder)
local Player = nextbot2.player
local VInputCmd = nextbot2.player.vinputcmd
local Commands = nextbot2.player.commands
local Action = nextbot2.behavior.action
local Battery = nextbot2.behavior.battery
local Registry = action_registry
local PlayerBody = nextbot2.body.player_body
local Move = nextbot2.locomotion.move
local Distance2D = math.geometry.Distance2D
local ipairs, math_min, pcall, select, setmetatable, tonumber, type =
ipairs, math.min, pcall, select, setmetatable, tonumber, type

-- The longest gap between turns its hand pans across: past it, the hand starts at rest.
local PAN_GAP = 0.1

-- How near its goal it stops (player_body's).
local ARRIVE = PlayerBody.ARRIVE

-- Where a goal stands now: a point, or an entity's position.
local function Where (goal)
	if goal.GetPos then return goal:GetPos () end
	return goal
end

-- Its kept move's VInputs no longer dispatched, its keys its class's again.
local function StopDispatchingVInputs (self, me)
	local moving = self.state.moving
	self.state.moving = nil
	if moving and moving.dispatched then Player.current.Engine.StopDispatchingVInputs (me) end
end

-- Its body's measures this life (GetBodyMeasures), given the engine the first time a search or a dispatch
-- asks for them: its hull is the gamemode's, set in PlayerSpawn after the hooks a life begins on.
local function GiveBodyMeasures (self, me)
	local life = self.state.life
	if life.measures then return life.measures end
	life.measures = self:GetBodyMeasures (me)
	Player.current.Engine.SetBodyMeasures (me, life.measures)
	return life.measures
end

-- The components it overrides, by the engine's names.
local KINDS = { "locomotion", "body", "vision" }

-- The profile's defaults, by component, a player's own: a class sets only the values it
-- changes, in a table of the same name. Its health is not among them: the gamemode spawns it.

--- The profile's values for the bot player as a whole, empty for a player: its health is the gamemode's to
--- set as it spawns. `DefaultRelationship`, where a class sets it, is how it regards a body it shares
--- no faction with (`GetDisposition`).
---@type table
BOT.NextBotDefaults = {}
--- The profile's values for its legs: its two paces, `WalkSpeed` 200 and `RunSpeed` 400 (between
--- which `GetDesiredSpeed` chooses), and what a path is planned by, `StepHeight` 18, `MaxJumpHeight`
--- 58 and `DeathDropHeight` 200.
---@type table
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
--- The profile's values for its hull, standing and crouched: `HullWidth` 32, `HullHeight` 72 and
--- `CrouchHullHeight` 36.
---@type table
BOT.BodyDefaults =
{
	HullWidth = 32,
	HullHeight = 72,
	CrouchHullHeight = 36
}
--- The profile's values its vision component answers the engine by: `FieldOfView` 90,
--- `MaxVisionRange` 2000 and `MinRecognizeTime` 0.2.
---@type table
BOT.VisionDefaults =
{
	FieldOfView = 90,
	MaxVisionRange = 2000,
	MinRecognizeTime = 0.2
}

--- The profile's values for its battery (`nextbot2.behavior.battery`), as base_nextbot2's:
--- `Capacity` 100, `Recharge` 8 a second, `Empty` 5 (the charge it is spent at) and `Recovered` 50
--- (the one it recovers at); what a second of sprint costs, `SprintCost` 10; and what clever play
--- gives back, `ManeuverReward` 12 and `AmbushReward` 25.
---@type table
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

--- The names of the profile's tables, the five above. A class that adds a table lists all of them.
---@type table
BOT.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "VisionDefaults", "BatteryDefaults" }

--- The name, in `action_registry`, of the action at the root of its behaviour: `"NextBotPlayer"`, or
--- a class's own deriving from it.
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
--- The root action `"NextBotPlayer"` itself, for a class that calls its hooks through.
---@type table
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
-- The bot player: setup, life

--- Gives the input controller its own copy of each profile table, under the same name, reading
--- through to its class's. `Initialize` calls it.
---@param me Player The bot player.
---@return nil
function BOT:SetupProfile (me)
	local class = Player.Get (self.ClassName)
	for _, key in ipairs (self.ProfileTables) do
		self [key] = setmetatable ({}, { __index = class [key] })
	end
end

--- Called once, by `nextbot2.player.Attach`. It sets up the profile (`SetupProfile`, `OnProfile`),
--- makes `self.state`, begins a life (`Reset`), connects its components to the engine
--- (`SetupComponents`), and puts its root action and the responder it equips, if any
--- (`GetResponder`), in the engine's behaviour. A class with more to build calls this through
--- first. The engine is always bound here, since no bot player is made where it is not
--- (`nextbot2.player.Refused`), so a class need not check.
---@param me Player The bot player.
---@return nil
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

--- Gives the engine a table of its own for each kind of component, reading through to the class's
--- (`GetComponentClass`), its `inputController` field the input controller
--- (`engine.OverrideComponent`). Where the binary cannot override a kind,
--- `self.state.components.refused [kind]` says why, and the component is reached from Lua alone.
--- `Initialize` calls it.
---@param me Player The bot player.
---@param engine table The binary's `nextbot2.engine`.
---@return nil
function BOT:SetupComponents (me, engine)
	local components = self.state.components
	local refused = engine.OverrideComponentRefused or {}
	components.refused, components.of = {}, {}
	for _, kind in ipairs (KINDS) do
		local class = self:GetComponentClass (me, kind)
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

--- The table a class's component of a kind answers the engine from. The base's is
--- `nextbot2.player.COMPONENTS [kind]`.
---@param me Player The bot player.
---@param kind string `"locomotion"`, `"body"` or `"vision"`.
---@return table|nil class The table, or nil to leave the engine's own component.
function BOT:GetComponentClass (me, kind) return Player.COMPONENTS [kind] end

--- This bot player's own component of a kind, a table reading through to its class's, whether the engine
--- took it or not (`SetupComponents`).
---@param me Player The bot player.
---@param kind string `"locomotion"`, `"body"` or `"vision"`.
---@return table|nil component Its component, or nil where its class has none.
function BOT:GetComponent (me, kind) return self.state.components.of [kind] end

--- A new instance of its root action (`action_registry.New (self.Behavior)`), one per bot player. A class
--- whose root takes more than a name to make returns its own, and one whose mode inserts each
--- life's tree itself (`engine.End`, then `engine.Insert`) returns none, so none is in the way.
---@param me Player The bot player.
---@return table|nil root The root action, or nil for none.
function BOT:GetRootAction (me) return Registry.New (self.Behavior) end

--- A hook: the responder the bot player equips, the first action of an optional second tree that runs
--- beside the main one, after it, each update, and hears the engine's events after it (legs, as
--- Left 4 Dead 2's survivors have). `Initialize` gives it to the engine with `engine.InsertGroup`.
--- None by default.
---@param me Player The bot player.
---@return table|nil responder A registered action's instance, or a native kind's root made by the
--- binary that registered it; nil for none.
function BOT:GetResponder (me) end

--- A hook: the first action the bot player runs, contained under its root. None by default.
---@param me Player The bot player.
---@return table|nil action An action's instance, or nil for none.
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

--- Begins a life again, as TF2's `INextBot::Reset` does: fresh `self.state.life`, `loco`, `body`,
--- `vision` and `input`, its kept move let go, its vision made or reset where its class sets
--- `BOT.Vision`, and a full battery made from `BatteryDefaults`. `Initialize` and `OnSpawn` call it.
---@param me Player The bot player.
---@return nil
function BOT:Reset (me)
	local state = self.state
	state.life = { alive = true }
	state.loco = { running = true }
	state.body = {}
	state.vision = {}
	state.input = { held = 0 }
	if self.Vision then Sees (self, me) end
	if state.moving then StopDispatchingVInputs (self, me) end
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

--- Its battery.
---@param me Player The bot player.
---@return nextbot2.behavior.battery.Battery battery Its battery, made anew each life.
function BOT:GetBattery (me) return self.state.battery end
--- Whether its battery is spent and not yet recovered. While it is, the root holds the bot player to its
--- walk and answers `ShouldRetreat` with yes.
---@param me Player The bot player.
---@return boolean exhausted True while its battery is spent.
function BOT:IsExhausted (me) return self.state.battery:Exhausted (Player.current.Now ()) end

--- Draws a cost from its battery.
---@param me Player The bot player.
---@param cost string|number A `BatteryDefaults` name, such as `"SprintCost"`, or an amount.
---@param scale? number What the cost is multiplied by, 1 where none is given.
---@return number spent What it spent.
function BOT:SpendBattery (me, cost, scale)
	local amount = type (cost) == "string" and self.BatteryDefaults [cost] or cost
	return self.state.battery:Draw (Player.current.Now (), (amount or 0) * (scale or 1))
end

--- Gives charge back to its battery, for clever play.
---@param me Player The bot player.
---@param reward string|number A `BatteryDefaults` name, such as `"ManeuverReward"`, or an amount.
---@return nil
function BOT:RewardBattery (me, reward)
	local amount = type (reward) == "string" and self.BatteryDefaults [reward] or reward
	self.state.battery:Reward (Player.current.Now (), amount or 0)
end

--- Whether the player is alive.
---@param me Player The bot player.
---@return boolean alive `me:Alive ()`.
function BOT:IsAlive (me) return me:Alive () end
--- Whether the player is dead, the opposite of `IsAlive`.
---@param me Player The bot player.
---@return boolean dead True while it is not alive.
function BOT:IsDead (me) return not self:IsAlive (me) end
--- Whether it is down: never here. A class with a downed state answers it.
---@param me Player The bot player.
---@return boolean down False.
function BOT:IsDown (me) return false end

--- A life begins, on GMod's `PlayerSpawn`. The base calls `Reset`, and a class calls it through.
---@param me Player The bot player.
---@return nil
function BOT:OnSpawn (me) self:Reset (me) end

--- Hurt, before the damage is taken, on GMod's `EntityTakeDamage`. The base remembers the attacker
--- in `self.state.attacker`, and a class calls it through.
---@param me Player The bot player.
---@param dmg CTakeDamageInfo The damage.
---@return nil
function BOT:OnInjured (me, dmg)
	local attacker = dmg:GetAttacker ()
	if attacker ~= me then self.state.attacker = attacker end
end

--- Dead, on GMod's `DoPlayerDeath`. The base ends the life, lets go of where it was going and
--- aiming and of its kept move, so a bot player does not resume its last errand when it respawns, then
--- calls `OnDeath`, which a class overrides in place of this.
---@param me Player The bot player.
---@param dmg CTakeDamageInfo The damage that killed it.
---@return nil
function BOT:OnKilled (me, dmg)
	local state = self.state
	state.life.alive = false
	state.loco.goal = nil
	state.body.aim = nil
	self:StopMoving (me)
	self:OnDeath (me, dmg)
end

--- The player is leaving the game, on GMod's `EntityRemoved`: what its root holds is ended now,
--- while it is whole. A class calls it through.
---@param me Player The bot player.
---@return nil
-- The binary's own EntityRemoved may have let its tree go already, and then there is nothing to end.
function BOT:OnRemove (me)
	pcall (Player.current.Engine.End, me)
end

-------------------------------------------------------------------------------
-- The update: no coroutine. Its root (BOT.Behavior) is its own each update; the game's Think
-- hook runs Think and BodyUpdate each tick. GMod's CLuaBehaviour, which calls BehaveStart and
-- BehaveUpdate on an entity, never runs on a bot player, so it has neither.

--- A hook, every tick after its kept move is stepped (`UpdateMove`). Empty by default.
---@param me Player The bot player.
---@return nil
function BOT:Think (me) end
--- A hook, every tick after `Think`. Empty by default.
---@param me Player The bot player.
---@return nil
function BOT:BodyUpdate (me) end

--- How fast the bot player wants to go now. The base's is `RunSpeed` while `self.state.loco.running` is
--- true, as it is from each spawn, else `WalkSpeed`. The root holds it to the walk while the battery
--- is exhausted.
---@param me Player The bot player.
---@return number speed In units a second.
function BOT:GetDesiredSpeed (me)
	local defaults = self.LocomotionDefaults
	return self.state.loco.running and defaults.RunSpeed or defaults.WalkSpeed
end

-------------------------------------------------------------------------------
-- Console commands

-- The text after a command's name, its quotes left off when it is all one quoted.
local function Text (argStr) return argStr:match ('^"(.*)"$') or argStr end

-- A player's own commands, which a bot player's client would have sent its server: (inputController, me,
-- args, argStr).
local BUILTINS =
{
	say = function (_, me, _, argStr) me:Say (Text (argStr), false) end,
	say_team = function (_, me, _, argStr) me:Say (Text (argStr), true) end,
	kill = function (_, me) me:Kill () end,
	use = function (_, me, args) if args [1] then me:SelectWeapon (args [1]) end end,
	impulse = function (self, _, args) self.state.input.impulse = tonumber (args [1]) end
}

--- Runs a line of console commands as the bot player, as if its client had typed them. The line is split
--- at semicolons and line ends outside double quotes (`nextbot2.player.commands.Parse`), and each
--- command goes to `ClientCommand`.
---@param me Player The bot player.
---@param text string The line.
---@return nil
function BOT:RunCommand (me, text)
	for _, command in ipairs (Commands.Parse (text)) do
		self:ClientCommand (me, command.name, command.args, command.argStr)
	end
end

--- Runs one console command as the bot player. The first that takes it wins: the class's `OnCommand`; a
--- held key, `+name` holding the button `name` and `-name` letting it go (held keys are pressed in
--- every user command until let go); a player's own commands, `say`, `say_team`, `kill`,
--- `use <weapon class>` and `impulse <number>`; and last a Lua console command (`concommand.Run`).
---@param me Player The bot player.
---@param name string The command's name.
---@param args table The words after it.
---@param argStr string The text after it, as given.
---@return boolean ran True where anything ran it.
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

--- Gives the bot player the user command it presses the next tick it makes one, in place of what it would
--- compose. It lasts that one tick. While its kept move's VInputs are dispatched, the keys are the
--- engine's and no command is made, so the one given waits until the dispatch ends. To hold a key longer, run `+name`
--- through `RunCommand`. The fields are parsed now, and fields that are no user command are refused
--- with an error.
---@param me Player The bot player.
---@param fields table A user command's fields, as `nextbot2.player.vinputcmd.New` takes them.
---@return nil
function BOT:SetVInputCmd (me, fields) self.state.input.given = VInputCmd.New (fields) end

--- Where the bot player looks this tick: what its body aims at while that has not expired, else the way
--- its body was last turned (`FaceTowards`).
---@param me Player The bot player.
---@param now number The game's time, in seconds.
---@return Vector|nil point The point it looks at, or nil for none.
---@return boolean|nil level Whether to look level, or nil for no point.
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

--- The user command its state means: moving toward `self.state.loco.goal` at its pace, a jump where
--- one was asked, and ducking while its body's posture is crouched. Its eyes go where `GetLookTarget`
--- says: at what its body aims at, or level toward where it was turned by `FaceTowards`. With
--- neither, they look level along its way, and with no way either they stay as they are. They get
--- there as the binary's VInputs move theirs: an aim pans as a hand does (`VInputsPan`), any other
--- turn goes at `nextbot2.body.player_body.TURN_RATE`, and the turn is a mouse's counts
--- (`nextbot2.player.vinputcmd.Mouse`). A goal it has reached is cleared. A class that composes its
--- own keys from scratch overrides it.
---@param me Player The bot player.
---@return table cmd The user command, a `nextbot2.player.vinputcmd` value.
function BOT:ComposeVInputCmd (me)
	local state, now = self.state, Player.current.Now ()
	local loco, body = state.loco, state.body
	local fields = {}
	local pos, goal = me:GetPos (), loco.goal
	local moveYaw
	if goal then
		if Distance2D (pos, goal) > ARRIVE then
			moveYaw = select (2, VInputCmd.AnglesTo (pos, goal))
		else
			loco.goal = nil
		end
	end
	local look, level = self:GetLookTarget (me, now)
	local toPitch, toYaw
	if look then
		toPitch, toYaw = VInputCmd.AnglesTo (me:EyePos (), look)
		if level then toPitch = 0 end
	elseif moveYaw then
		toPitch, toYaw = 0, moveYaw
	end
	local hand = body.hand or PlayerBody.Hand ()
	body.hand = hand
	-- the time since it last turned, capped so a turn after a while of none (a dispatch, a death)
	-- starts its hand afresh instead of springing across the gap
	local dt = now - (body.turnedAt or now)
	body.turnedAt = now
	if dt > PAN_GAP then hand.pitch, hand.yaw, dt = 0, 0, 0 end
	body.onTarget = false
	if toPitch then
		local eye = me:EyeAngles ()
		local pitch, yaw = math.NormalizeAngle (eye.p), eye.y
		local panned, swung
		if look and not level then
			panned, swung = PlayerBody.Pan (hand, pitch, yaw, toPitch, toYaw, 0, 0, dt, self.VInputsPan)
		else
			hand.pitch, hand.yaw = 0, 0
			panned, swung = PlayerBody.Turn (pitch, yaw, toPitch, toYaw, PlayerBody.TURN_RATE * dt)
		end
		body.mouseRest = body.mouseRest or { x = 0, y = 0 }
		fields.mousedx, fields.mousedy, fields.pitch, fields.yaw =
			VInputCmd.Mouse (pitch, yaw, panned, swung, self.VInputsPan.sensitivity, body.mouseRest)
		body.onTarget = look ~= nil and not level
			and PlayerBody.Aimed (me:EyePos (), look, 0, fields.pitch, fields.yaw)
	else
		hand.pitch, hand.yaw = 0, 0
	end
	if moveYaw then
		local eyeYaw = fields.yaw or me:EyeAngles ().y
		fields.forward, fields.side = VInputCmd.Steer (eyeYaw, moveYaw,
			loco.speed or loco.pace or self:GetDesiredSpeed (me))
	end
	local buttons = 0
	if loco.jump then
		buttons = VInputCmd.Press (buttons, "jump")
		loco.jump = nil
	end
	if body.posture == Player.Body.CROUCH then buttons = VInputCmd.Press (buttons, "duck") end
	fields.buttons = buttons
	return VInputCmd.New (fields)
end

--- Each tick's command, on GMod's `StartCommand`. It takes the command `SetVInputCmd` gave, once,
--- else what `ComposeVInputCmd` returns; adds the keys its console commands hold and any impulse
--- asked; lets `OnVInputCmd` replace it; writes it onto the engine's command; and selects the weapon
--- it names. While its kept move's VInputs are dispatched, the keys are the engine's and nothing is
--- written but the mouse counts they made, where `WriteVInputMouse` asks for them. Where a dispatch ended with the bot player held on a ladder, jump is pressed over what
--- `OnVInputCmd` returns until the ladder lets it go (`engine.LettingGoOfLadder`): GMod's ladders hold
--- a player for as long as its ladder is set, and only the jump key clears it.
---@param me Player The bot player.
---@param cmd CUserCmd The engine's command for this tick.
---@return nil
function BOT:StartCommand (me, cmd)
	local moving = self.state.moving
	if moving and moving.dispatched then
		local engine = Player.current.Engine
		if self.WriteVInputMouse and engine.VInputCmd then
			local made = engine.VInputCmd (me)
			if made then
				cmd:SetMouseX (made.mousedx)
				cmd:SetMouseY (made.mousedy)
			end
		end
		return
	end
	local input = self.state.input
	local given = input.given
	input.given = nil
	local command = VInputCmd.With (given or self:ComposeVInputCmd (me), input.held, input.impulse)
	input.impulse = nil
	command = self:OnVInputCmd (me, command) or command
	if Player.current.Engine.LettingGoOfLadder (me) then
		command = VInputCmd.With (command, VInputCmd.BUTTONS.jump)
	end
	VInputCmd.Apply (command, cmd, Player.current.Angle)
	if command.weapon then me:SelectWeapon (command.weapon) end
end

-------------------------------------------------------------------------------
-- Its kept move: the bot player's half of nextbot2.locomotion.move's contract, as base_nextbot2's
-- locomotion keeps one. A behaviour asks once; each tick (UpdateMove) its path is searched for,
-- under the tick's shared budget, the engine's follower dispatched along it, and the move settled
-- once the follower lets the path go. Opt-in: a class dispatching its own paths asks none of this.

--- The route names its moves take, `{ default = true }`, each handed to `GetPathSpec` to price. A
--- move naming another is refused.
---@type table
BOT.Routes = { [Move.DEFAULT_ROUTE] = true }

-- How often a chase may plan again, and how far its target moves on before it does.
local CHASE_REPLAN, CHASE_DRIFT = 0.5, 64
--- How a chase is laid again: `CHASE_REPLAN`, 0.5, the fewest seconds between its searches, and
--- `CHASE_DRIFT`, 64, how far its target moves before it is laid again.
---@type number
BOT.CHASE_REPLAN, BOT.CHASE_DRIFT = CHASE_REPLAN, CHASE_DRIFT

--- How its VInputs pan its eyes along its way (engine.DispatchVInputs' `pan`, which the binary requires):
--- the rate its eyes turn at, in hertz, their damping (1: critically) and the share of the way's
--- own turn they pursue. Its moves aim at nothing. A class may add `sensitivity`, a player's mouse
--- sensitivity: given, its eyes turn by whole mouse counts, as a player's do.
---@type table
BOT.VInputsPan = { frequency = 2, damping = 1, pursuit = 1 }

--- Whether its VInputs' mouse counts are written into the engine's command each tick while they are
--- dispatched (`engine.VInputCmd`), for what reads a player's mouse. Off by default: the eyes turn
--- without it, and writing it costs a call from Lua each tick.
---@type boolean
BOT.WriteVInputMouse = false

-- How the follower let a path go (engine.PathOutcome), and what each settles: arrived, failed (its
-- follower fails a path only where its body cannot go on along it) or stuck (the dispatch gave the
-- path up, its body stuck past the binary's limit), so a failure is stuck either way. No way there
-- is the search's to say (FAIL_NO_PATH_EXISTS, UpdateMove).
local OUTCOMES =
{
	arrived = { "reached" },
	failed  = { "failed", Move.FAIL_STUCK },
	stuck   = { "failed", Move.FAIL_STUCK }
}

--- The path follower its moves are laid on, made once a life: `Path ("follow")`, calibrated again
--- to each move's mode as the move is laid.
---@param me Player The bot player.
---@return PathFollower path The path follower.
function BOT:NewPath (me) return Path ("follow") end

--- Its host's clearance handle for its hull, whether it fits the mesh's areas and openings
--- (`nextbot2.host`'s `PathClearance`).
---@param me Player The bot player.
---@return userdata|nil clearance The handle, or nil where every one fits.
function BOT:PathClearance (me) return nextbot2.host.current:PathClearance (me) end

--- The spec a move's path is priced by, for a route its moves name: by default its jump and drop
--- (`MaxJumpHeight`, `DeathDropHeight`) and its clearance. A class prices a route its own way by
--- returning another spec for it, such as a pricer's handle or its rooms. The spec's `fit` is set
--- after it.
---@param me Player The bot player.
---@param route string A name in `BOT.Routes`.
---@return table spec The path spec.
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
--- contract, nextbot2.contract): searched and walked by its tick (`UpdateMove`), its behaviours told
--- how it ended. Asked again for the same goal and route, the move under way. The engine's follower
--- decides arrival by the path's goal tolerance: `how.tolerance` where given, else the follow mode's
--- 20 units.
---@param me Player The bot player.
---@param goal Vector|Entity A point, or an entity where it stands.
---@param how? table `{ tolerance?, route? }`: how near counts, and a route in `BOT.Routes`.
---@return table move The move kept (nextbot2.locomotion.move's).
function BOT:FollowPath (me, goal, how) return self.state.mover:Start (Move.FOLLOW, goal, how) end

--- Keeps a chase of a moving target, laid again once the target has moved `BOT.CHASE_DRIFT` units,
--- at most every `BOT.CHASE_REPLAN` seconds.
---@param me Player The bot player.
---@param target Entity The body chased.
---@param how? table `{ tolerance?, route? }`, as `FollowPath` takes it.
---@return table move The move kept.
function BOT:ChasePath (me, target, how) return self.state.mover:Start (Move.CHASE, target, how) end

--- Keeps a move to a spot to stand on exactly, its path laid to the precise mode's goal tolerance
--- (4 units) and lookahead (16), or to `how.tolerance`. A bot player keeps one path a life, laid to
--- each move's mode as the move is laid.
---@param me Player The bot player.
---@param goal Vector The spot.
---@param how? table `{ tolerance?, route? }`, as `FollowPath` takes it.
---@return table move The move kept.
function BOT:PrecisePath (me, goal, how) return self.state.mover:Start (Move.PRECISE, goal, how) end

--- The move it keeps.
---@param me Player The bot player.
---@return table|nil move The move under way, or nil.
function BOT:GetMove (me) return self.state.mover:Current () end

--- Ends the move it keeps quietly, and stops dispatching its VInputs.
---@param me Player The bot player.
---@return nil
function BOT:StopMoving (me)
	self.state.mover:Stop ()
	StopDispatchingVInputs (self, me)
end

--- Steps the kept move. NextBot2 calls it each tick, on GMod's `Think`, before `Think`. A move
--- replaced or stopped stops dispatching its VInputs. One not yet laid is searched for by
--- `ComputePath` (asked again the next tick where the tick's budget is spent) and given the engine's
--- follower (`DispatchVInputs`). A laid one is settled from `nextbot2.engine.PathOutcome` once the
--- follower lets its path go, and a chase is laid again once its target has moved on.
---@param me Player The bot player.
---@return nil
function BOT:UpdateMove (me)
	local state = self.state
	local mover, moving = state.mover, state.moving
	local move = mover:Current ()
	if moving and moving.move ~= move then
		StopDispatchingVInputs (self, me)
		moving = nil
	end
	if not move then return end
	local bound, now = Player.current.Engine, Player.current.Now ()
	if not moving then
		state.movePath = state.movePath or self:NewPath (me)
		moving = { move = move, path = state.movePath }
		state.moving = moving
	end
	if moving.dispatched then
		local settled = OUTCOMES [bound.PathOutcome (me)]
		if settled then
			StopDispatchingVInputs (self, me)
			mover:Settle (settled [1], settled [2])
			return
		end
		if move.kind ~= Move.CHASE or now - moving.laidAt < CHASE_REPLAN then return end
		if Distance2D (Where (move.goal), moving.laidFor) < CHASE_DRIFT then return end
	end
	-- one path kept a life: laid to its move's mode, and the move's own tolerance, each time
	Path.Calibrate (moving.path, Path.Mode (move.kind), move.tolerance)
	local goal = Where (move.goal)
	local spec = self:GetPathSpec (me, move.route)
	local found = self:ComputePath (me, moving.path, Vector (goal.x, goal.y, goal.z), spec)
	if found == nil then return end
	if not (found and moving.path:IsValid ()) then
		StopDispatchingVInputs (self, me)
		mover:Settle ("unreachable")
		return
	end
	self:DispatchVInputs (
		me,
		{
			now = now,
			interval = engine.TickInterval (),
			speed = state.loco.pace or self:GetDesiredSpeed (me),
			pan = self.VInputsPan,
			path = moving.path
		}
	)
	moving.dispatched, moving.laidAt, moving.laidFor = true, now, { x = goal.x, y = goal.y, z = goal.z }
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

--- Turns it toward a point, or a body where it stands: its body faces it the next tick it composes
--- a command, where it aims at nothing (GetLookTarget). While its kept move's VInputs are dispatched,
--- no command is composed, so the turn waits until the dispatch ends.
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
---@type table|nil
BOT.Vision = nil

--- The enemy its vision has settled on, while it is there.
---@param me Player The bot player.
---@return Entity|nil enemy Nil without a vision, or with no enemy.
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

--- Puts it in a faction, and its vision too where it has one. Bot players sharing a faction like each other.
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

--- The factions it is in: its mode's for a player (the host's `PlayerFactions`, where it has one),
--- then those it joined, each once. Every vision reads this of it (`nextbot2.vision.Factions`).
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

--- Every path it follows: its kept move's, as its locomotion's, then each action's own kept as
--- `self.path` on its stacks (`nextbot2.behavior.action.PathsOf`).
---@param me Player The bot player.
---@return table paths A list of `{ path, owner }`s.
function BOT:GetPaths (me)
	local moving = self.state.moving
	return nextbot2.behavior.action.PathsOf (me, moving and moving.path)
end

--- The spec its spatial queries are priced by: `GetPathSpec`'s for the route, with the annotations
--- binding it. A route its moves do not take is refused with an error.
---@param me Player The bot player.
---@param route? string A name in `BOT.Routes`, the default route where none is given.
---@return table spec The path spec.
function BOT:GetTravelSpec (me, route)
	route = route or Move.DEFAULT_ROUTE
	if not self.Routes [route] then error ("no route its body takes is " .. tostring (route), 3) end
	local spec = self:GetPathSpec (me, route)
	spec.annotations = self:GetPricedAnnotations (me)
	return spec
end

--- Whether it can walk to a goal.
---@param me Player The bot player.
---@param goal Entity|Vector|table The goal: a point, or an entity where it stands.
---@param route? string A name in `BOT.Routes`, the default route where none is given.
---@return boolean reaches True where its walk reaches the goal's area.
function BOT:CanReach (me, goal, route) return Queries ():CanReach (me, self:GetTravelSpec (me, route), goal) end

--- The cost of its walk to a goal.
---@param me Player The bot player.
---@param goal Entity|Vector|table The goal: a point, or an entity where it stands.
---@param route? string A name in `BOT.Routes`, the default route where none is given.
---@return number|nil cost The walk's cost, or nil where it or the goal is off the mesh or the walk
--- does not reach the goal.
function BOT:GetTravelDistance (me, goal, route)
	return Queries ():Distance (me, self:GetTravelSpec (me, route), goal)
end

--- Every area its walk reaches within a range, with its cost.
---@param me Player The bot player.
---@param range number How far the walk goes, at the most.
---@param route? string A name in `BOT.Routes`, the default route where none is given.
---@return table areas The cost of each area reached, by its id; empty where it is off the mesh.
function BOT:GetReachableAreas (me, range, route)
	return Queries ():Areas (me, self:GetTravelSpec (me, route), range)
end

--- The area its walk reaches nearest a goal, for a goal it may not reach.
---@param me Player The bot player.
---@param goal Entity|Vector|table The goal: a point, or an entity where it stands.
---@param range? number How far the walk goes, at the most.
---@param route? string A name in `BOT.Routes`, the default route where none is given.
---@return CNavArea|nil area The area reached nearest the goal, or nil where none is.
---@return number|nil cost The walk's cost to that area, or nil where none is.
---@return number|nil away How far the goal is from that area's floor, or nil where none is.
function BOT:GetNearestReachableArea (me, goal, range, route)
	return Queries ():Nearest (me, self:GetTravelSpec (me, route), goal, range)
end

-------------------------------------------------------------------------------
-- Its paths: searched for by the engine on the player itself (a NextBotPlayer is an INextBot: no
-- other body stands in for it), as base_nextbot2's are.

--- The map's path annotations that apply to this bot player, as a path's cost reads them: the closed areas
--- and factors `info_annotator` briefs for its class, its team or the player.
---@param me Player The bot player.
---@return table|nil annotations `{ closed, factors }`, or nil where none prices.
function BOT:GetPricedAnnotations (me)
	local Annotator = nav_notes.Annotator
	return Annotator and Annotator ():BriefPathCost (me) or nil
end

--- What the engine is told of the bot player's legs and hull, read from the player and its profile: the
--- step its movement takes, the jump and the drop its paths are planned by, its hulls standing and
--- crouched, and what stops a player. The base gives it to `nextbot2.engine.SetBodyMeasures` once a
--- life, before the life's first search (`ComputePath`) or dispatch (`DispatchVInputs`), since its hull is the
--- gamemode's to set as it spawns. A class changes its body's measures only by overriding this.
---@param me Player The bot player.
---@return table measures `{ stepHeight, maxJumpHeight, deathDropHeight, hullWidth, standHeight,
--- crouchHeight, solidMask, climbs, jumpsGaps }`.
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

--- Computes a path to a goal by the engine's own search on the player itself, priced by a spec
--- with no Lua a link and with the annotations binding it added, under the budget every bot player's
--- searches share in a tick (`Path.ComputeBudgeted`). It gives the engine its body's measures
--- (`GetBodyMeasures`) once a life and fills `spec.fit` with them, so the path is laid where its
--- body fits. A search the debug layer watches
--- (`DebugPathWatch`, on the input controller or on the player) is reported through the
--- `OnPathComputed` hook.
---@param me Player The bot player.
---@param path PathFollower The path to compute.
---@param goal Vector The goal.
---@param spec table The path spec, without `cost` or `extra`; its `fit` is the base's to fill.
---@return boolean|nil found Whether it found the goal, or nil where the tick's budget is spent, to
--- ask again the next tick.
function BOT:ComputePath (me, path, goal, spec)
	spec.fit = GiveBodyMeasures (self, me)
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

--- Dispatches its virtual inputs (VInputs) by these commands (`nextbot2.engine.DispatchVInputs`):
--- its keys made natively each tick, and with `commands.path` the engine's own `PathFollower` walking
--- it along that path. It gives the engine its body's measures (`GetBodyMeasures`) once a life before
--- the first dispatch.
---@param me Player The bot player.
---@param commands table Its VInput commands, as `nextbot2.engine.DispatchVInputs` takes them.
---@return nil
function BOT:DispatchVInputs (me, commands)
	GiveBodyMeasures (self, me)
	Player.current.Engine.DispatchVInputs (me, commands)
end

-------------------------------------------------------------------------------
-- Debugging: the generic debug layer's behavior view, as base_nextbot2's. What its root holds,
-- as the engine holds it, when it holds anything; else the class's own name for what it does
-- (DebugBehavior).

--- The stack of actions the debug layer shows for the bot player: the engine's own where it holds any,
--- else one frame named by `self.DebugBehavior` or the class.
---@param me Player The bot player.
---@return string class The class's name.
---@return table stack The frames, each `{ depth, name, short }`.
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

--- Has the debug layer's log told each change to the bot player's stack.
---@param me Player The bot player.
---@param log table The debug layer's behaviour log.
---@return nil
function BOT:DebugWatch (me, log)
	local debug = self.state.debug
	if debug then debug:Watch (log) end
	self.DebugBehaviorLog = log
end

--- Tells a watching log that the class's own named behaviour changed.
---@param me Player The bot player.
---@param from string|nil The behaviour it had, or nil for none.
---@param to string The behaviour it has now.
---@return nil
function BOT:DebugBehaviorChanged (me, from, to)
	local log = self.DebugBehaviorLog
	if log and from ~= to then log:Event ((from or "(none)") .. " -> " .. to) end
end

-------------------------------------------------------------------------------
-- The hooks' defaults, for a class that does not define one or calls this one through:
-- base_nextbot2's, and a player's own, each handed the player first. Nothing in this class calls
-- the enemy and sight hooks: they are there for a class, or the code driving its vision, to call.

--- A hook, called once from `Initialize` after `SetupProfile` and before anything is built from the
--- profile: the place to change this bot player's own values. Empty by default.
---@param me Player The bot player.
---@return nil
function BOT:OnProfile (me) end
--- A hook: it settled on an enemy, having had none. Empty by default.
---@param me Player The bot player.
---@param enemy Entity The enemy.
---@return nil
function BOT:OnNewEnemy (me, enemy) end
--- A hook: its enemy changed. Empty by default.
---@param me Player The bot player.
---@param old Entity The enemy it had.
---@param new Entity The enemy it has now.
---@return nil
function BOT:OnEnemyChange (me, old, new) end
--- A hook: it lost its last enemy. Empty by default.
---@param me Player The bot player.
---@param enemy Entity The enemy it lost.
---@return nil
function BOT:OnLastEnemy (me, enemy) end
--- A hook: it caught sight of an entity. Empty by default.
---@param me Player The bot player.
---@param ent Entity What it saw.
---@return nil
function BOT:OnSpotted (me, ent) end
--- A hook: it lost sight of an entity. Empty by default.
---@param me Player The bot player.
---@param ent Entity What it lost sight of.
---@return nil
function BOT:OnLost (me, ent) end
--- A hook: the animation it plays, as base_nextbot2's. None by default.
---@param me Player The bot player.
---@return nil
function BOT:GetAnimation (me) return nil end
--- A hook: the bot player died, called by `OnKilled`. Empty by default.
---@param me Player The bot player.
---@param dmg CTakeDamageInfo The damage that killed it.
---@return nil
function BOT:OnDeath (me, dmg) end
-- After the game has done it (PlayerHurt, PlayerDeath), where OnInjured (EntityTakeDamage) and
-- OnKilled (DoPlayerDeath) come before: hurt, only by damage the game let through; dead, among the
-- death hooks, in no order of theirs.
--- A hook, after the game applied damage it let through, on GMod's `PlayerHurt`. Empty by default.
---@param me Player The bot player.
---@param attacker Entity Whoever hurt it.
---@param healthLeft number Its health after.
---@param damage number The damage taken.
---@return nil
function BOT:OnHurt (me, attacker, healthLeft, damage) end
--- A hook, among the game's death hooks, on GMod's `PlayerDeath`, in no order of theirs. Empty by
--- default.
---@param me Player The bot player.
---@param inflictor Entity What killed it.
---@param attacker Entity Whoever killed it.
---@return nil
function BOT:OnDied (me, inflictor, attacker) end
--- A hook: the engine reported the bot player stuck, which its root passes on. Empty by default.
---@param me Player The bot player.
---@return nil
function BOT:OnStuck (me) end
--- A hook, asked first for every console command run as the bot player, before any other hears it.
---@param me Player The bot player.
---@param name string The command's name.
---@param args table The words after it.
---@param argStr string The text after it, as given.
---@return boolean|nil handled True where the class handled it.
function BOT:OnCommand (me, name, args, argStr) return nil end
--- A hook with the last word on each tick's command it makes, but for the jump a dispatch's end on a
--- ladder presses over it (`engine.LettingGoOfLadder`). While its kept move's VInputs are dispatched,
--- no command is made and it is not asked.
---@param me Player The bot player.
---@param command table The user command it would press.
---@return table|nil command Another user command to press in its place (`vinputcmd.With`,
--- `vinputcmd.New`), or nil to keep it.
function BOT:OnVInputCmd (me, command) return nil end
--- Whether its vision pays an entity no heed.
---@param me Player The bot player.
---@param ent Entity The entity.
---@return boolean|nil ignoring Nil by default, which leaves it to the component.
function BOT:IsIgnoring (me, ent) return nil end
