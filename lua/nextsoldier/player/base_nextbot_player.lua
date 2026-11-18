-- base_nextbot_player: the class every CLuaNextBotPlayer comes to (nextsoldier.player), as
-- base_nextbot2 is the ENT every NextBot2 comes to, with its interface, on a player:
--   its profile   NextBotDefaults, LocomotionDefaults, BodyDefaults and VisionDefaults, each
--                 bot's own copy reading through to its class's (SetupProfile, OnProfile)
--   its root      the engine's Behavior that player.CreateNextSoldier gave its intention holds
--                 an Action of ours at its top, which calls BehaveStart and BehaveUpdate and
--                 contains InitialAction, as base_nextbot2's root does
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
local PlayerBody = nextsoldier.body.player_body
local Distance2D = math.geometry.Distance2D
local ipairs, pcall, select, setmetatable, tonumber = ipairs, pcall, select, setmetatable, tonumber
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

-- The profile's tables: a class with more lists them all.
PLAYER.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "VisionDefaults" }

-------------------------------------------------------------------------------
-- Its root: in the engine's Behavior, as base_nextbot2's (its sv_main)

local Root = Action.Extend ("NextBotPlayer")
ROOT = Root

function Root:OnStart (me)
	me:BehaveStart ()
	return self:Continue ()
end

function Root:Update (me, interval)
	me:BehaveUpdate (interval)
	return self:Continue ()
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
		root.action:OnStart (self)
	else
		root.action:Update (self, now - root.at)
	end
	root.at = now
end

-- Its components answer the engine from its puppets; where the binary puppets none, the bot is
-- driven from Lua alone, and state.puppets.refused says why.
function PLAYER:PuppetComponents (engine)
	local puppets = self.state.puppets
	if engine.puppet_refused or not engine.Puppet then
		puppets.refused = engine.puppet_refused or "nextsoldier.engine has no Puppet"
		return
	end
	for _, kind in ipairs (KINDS) do
		local puppet = self:Puppet (kind)
		if puppet then puppets [kind] = engine.Puppet (self, kind, puppet) end
	end
end

-- The puppet its component of kind answers from (nil: the component's own): the base's.
function PLAYER:Puppet (kind) return Puppets.DEFAULTS [kind] end

-- Its root, one per bot, named for its class on the stack: a class with a root of its own
-- returns its own.
function PLAYER:RootAction () return Root:New ({ name = self.NextBotPlayerClass }) end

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
-- The update: no coroutine. Its root runs BehaveStart once and BehaveUpdate each update;
-- the game's Think hook runs Think and BodyUpdate each tick.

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
		fields.forward, fields.side = Usercmd.Steer (eyeYaw, moveYaw, loco.speed or self:CalcDesiredSpeed ())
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
-- Debugging: the generic debug layer's behavior view, as base_nextbot2's

-- Unbound, the class's own name for what it does (NSBehavior), as base_nextbot2's.
function PLAYER:NSDebugStack ()
	local debug = self.state.debug
	if debug then return debug:Stack () end
	local name = self.NSBehavior or self.NextBotPlayerClass
	return self.NextBotPlayerClass, { { depth = 0, name = name, short = name } }
end

function PLAYER:NSDebugWatch (log)
	local debug = self.state.debug
	if debug then debug:Watch (log) end
	self.NSDebugBehaviorLog = log
end

function PLAYER:NSDebugBehaviorChanged (from, to)
	local log = self.NSDebugBehaviorLog
	if log and from ~= to then log:Event ((from or "(none)") .. " -> " .. to) end
end

-------------------------------------------------------------------------------
-- The hooks' defaults, for a class that does not define one or calls this one through:
-- base_nextbot2's, and a player's own.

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

Player.Register (Player.ROOT_CLASS, PLAYER)
