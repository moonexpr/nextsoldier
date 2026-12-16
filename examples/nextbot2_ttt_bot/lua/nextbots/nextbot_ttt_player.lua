-- nextbot_ttt_player: a bot player that plays Trouble in Terrorist Town at a simple level. An
-- example of a bot player class on NextBot2 (nextbot2.player), which needs its binary module:
-- it wanders the map, picks up a gun, fights whoever it saw kill or who attacks it, and as a
-- traitor attacks a player nobody else would see die. Whom it fights is ttt_bot/targets.lua's:
-- plain Lua, tested without the game.
--
-- A bot player's class is this file's global BOT. Every method is (self, me, ...): self the
-- bot's input controller, an instance of the class, and me the player.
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

-------------------------------------------------------------------------------
-- Setup and life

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

function BOT:OnSpawn (me)
	Base ().OnSpawn (self, me)
	self:StopWalking (me)
end

function BOT:OnDeath (me, dmg) self:StopWalking (me) end

-- Hurt: whoever did it is remembered, and fought.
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

-- A new round: nobody is a suspect.
function BOT:OnRoundBegin (me)
	if self.state.ttt then self.state.ttt.memory:Clear () end
end

-------------------------------------------------------------------------------
-- What it sees, and whom it fights

-- Whether a player is in the round: alive, and no spectator.
local function InRound (ply)
	return ply:Alive () and (not ply.IsTerror or ply:IsTerror ())
end

-- A player's role as the rules name it. TTT's own roles, read from the player.
local function RoleOf (ply)
	if not ply.GetRole then return ROLE.INNOCENT end
	local role = ply:GetRole ()
	if role == ROLE_TRAITOR then return ROLE.TRAITOR end
	if role == ROLE_DETECTIVE then return ROLE.DETECTIVE end
	return ROLE.INNOCENT
end

function BOT:Role (me) return RoleOf (me) end

-- Whether it sees an entity: within its field of view, with a clear line to it.
function BOT:CanSee (me, ent)
	local toward = (ent:WorldSpaceCenter () - me:EyePos ()):GetNormalized ()
	return me:GetAimVector ():Dot (toward) >= VIEW_DOT and me:Visible (ent)
end

-- The players it sees, each as the rules take a candidate.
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

-------------------------------------------------------------------------------
-- Guns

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

-------------------------------------------------------------------------------
-- Walking: by the engine's own path search and follower

-- Sets it walking to goal. true once the engine walks it; false where the search found no
-- way; nil where this tick's searches have spent their budget, to ask again next tick.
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

-- Called every update it should keep going to goal: "moving", "arrived" or "failed".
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

-- While the engine walks it, its keys are the engine's: no command is composed.
function BOT:StartCommand (me, cmd)
	local ttt = self.state.ttt
	if ttt and ttt.walking then return end
	return Base ().StartCommand (self, me, cmd)
end

-- A random spot of the nav mesh, or nil on a map with none.
local areas

function BOT:WanderSpot (me)
	areas = areas or navmesh.GetAllNavAreas ()
	if #areas == 0 then return nil end
	return areas [math.random (#areas)]:GetRandomPoint ()
end

-------------------------------------------------------------------------------
-- Fighting: its own keys, a user command each tick

-- This tick's keys against target: eyes on it, closing in while far, a pull of the trigger
-- every other tick while it sees it, a reload on an empty clip.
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

-------------------------------------------------------------------------------
-- Its actions. me is the player; its input controller is asked for through nextbot2.player.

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

-- FetchGun: to a gun lying about. A TTT player picks one up by walking over it.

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
