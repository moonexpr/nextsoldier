-- base_nextbot2, server side: the composition root. It builds the bot's components into
-- self.state, puts its root in the engine's Behavior and owns its life; each component's
-- state and update are its own file's:
--   net     shared.lua      what the clients are told
--   loco    sv_locomotion   state.loco: the path followed, scrambles
--   jumps   sv_jumps        state.jumps: ledges, gaps, vaults, hops (scrambles it asks for)
--   body    sv_body         self.body: hull, posture, animation, its head
--   vision  sv_vision       self.vision: what it sees and hears, its enemy; and its
--                           attention, what its head looks at
--   root    sv_main         its behaviour, at its Behavior's top (ENT.Behavior), and its
--                           legs beside it (ENT.Legs)
--   life    here            alive, lingering, its death sequence
-- The bot is their mediator: each component is an object behind its interface
-- (nextsoldier.components.INTERFACES), reached only by this file and its own, and asks the bot
-- for anything of another (tests/lua/architecture_test.lua holds every file to it). So any
-- implementation can stand in: the native one, a stand-in for one cut (ENT.Cut), or a class's
-- own (ENT.Components).
AddCSLuaFile("cl_init.lua")
AddCSLuaFile("shared.lua")
AddCSLuaFile("sh_helpers.lua")
include("shared.lua")
local Loco = include("sv_locomotion.lua")
local Jumps = include("sv_jumps.lua")
local Body = include("sv_body.lua")
local Vision = include("sv_vision.lua")
include("sv_main.lua")

local Action = nextsoldier.behavior.action
local Battery = nextsoldier.behavior.battery
local Components = nextsoldier.components
local Standins = nextsoldier.components.standins
-- The mode hosting the bot gives what NextSoldier does not read for itself.
local Host = nextsoldier.host
-- The live bots on the base, which others' noises reach.
local Bots = nextsoldier.bots

-- What lasts one life (Reset begins another).
local function Life()
	return {
		alive = true,
		-- seconds its body stays once dead (Linger), when it does not ragdoll
		linger = 0,
		-- the sequence its body plays out as it dies (DeathSequence), or nil
		deathSequence = nil,
	}
end

-- What it runs, by name in action_registry: its behaviour, the action at its Behavior's root
-- (sv_main's NextBot2, or a class's deriving from it), and its legs', the tree beside it
-- (L4D2's survivors' legs: its intention runs them after its behaviour and tells them the
-- engine's events after it), or none.
ENT.Behavior = "NextBot2"
ENT.Legs = nil

-- What it is built of (nextsoldier.components): the native implementations by default.
-- ENT.Cut cuts any of behavior, locomotion, body and vision (ENT.Cut = { vision = true }),
-- each built as its stand-in (nextsoldier.components.standins):
--   behavior    no root adopted: GMod's CLuaBehaviour stays, calling BehaveStart and
--               BehaveUpdate, where the class drives it (or from Think); no legs
--   locomotion  no path or scramble (asking for one is an error); GMod's own self.loco is set
--               from its profile and paced as ever, and the engine still moves it
--   body        its model, blood and hull, but no CLuaNextBotBody: the engine's IBody stays
--               and calls BodyUpdate, where the class animates it; it never crouches, and its
--               head looks at nothing
--   vision      no CLuaNextBotVision, nor the engine's own IVision: it sees and hears no one,
--               so it has no enemy and its class is told of none
-- ENT.Components gives a class's own implementation of locomotion, body or vision, each
-- { make = function(bot) -> an object answering its interface, needs = { names } }
-- (ENT.Components = { vision = { make = MyVision.New } }); its behaviour it names in
-- ENT.Behavior. A spawn is refused where a kept implementation needs a cut component (the
-- native locomotion needs a body), the class needs a cut one (NeededComponents), or one is both
-- cut and given; and where what an implementation makes does not answer its interface.
ENT.Cut = nil
ENT.Components = nil

-- The base's own implementations, by component.
local NATIVE = {
	[Components.LOCOMOTION] = Loco.NATIVE,
	[Components.BODY] = Body.NATIVE,
	[Components.VISION] = Vision.NATIVE,
}

-- Whether its looks skip tracing for what its PVS leaves out (sv_vision; nextbot2_vision_pvs
-- turns it off for every bot).
ENT.CullByPVS = true

-- A full battery of its profile's (BatteryDefaults).
local function NewBattery(bot)
	local profile = bot.BatteryDefaults
	return Battery.New({
		capacity = profile.Capacity,
		recharge = profile.Recharge,
		empty = profile.Empty,
		recovered = profile.Recovered,
	})
end

-- Says why a bot cannot be one and has it removed next tick: what it needs is missing.
local function Refuse(bot, why)
	ErrorNoHalt(bot:GetClass() .. ": " .. why .. "; removed\n")
	SafeRemoveEntityDelayed(bot, 0)
end

-------------------------------------------------------------------------------
-- The bot: setup, life

-- Its profile first, which the class has its say over (OnProfile); then the bot itself, each
-- component made from its part of the profile, and last its root in the engine's Behavior. A
-- class with more calls this through, then builds its own.
function ENT:Initialize()
	local engine = nextsoldier.engine
	if not (engine and engine.Adopt) then
		local refused = engine and engine.refused
		Refuse(self, "base_nextbot2 needs NextSoldier's binary (nextsoldier.engine"
			.. (refused and ": " .. refused or ", not loaded") .. ")")
		return
	end
	-- what it is built of: its class's cut and its own, refused where what it keeps needs
	-- what it cuts
	local parts, refusal = Components.Parts({
		cut = self.Cut,
		given = self.Components,
		needed = self:NeededComponents(),
		native = NATIVE,
		standin = Standins.SPECS,
	})
	if not parts then
		Refuse(self, "its components were refused: " .. refusal)
		return
	end
	-- the engine's components (self.loco is GMod's own; self.body, self.vision and
	-- self.intention are made over them below), its IVision left unmade: made, the engine
	-- updates it, so only the native vision makes it, as it takes its place
	if engine.Components then engine.Components(self, false) end
	self:SetupProfile()
	self:OnProfile()
	local nextbot = self.NextBotDefaults
	self:SetHealth(nextbot.SpawnHealth)
	self:SetMaxHealth(nextbot.SpawnHealth)
	-- what it walks on: under the engine's NPC mask a body on a map built for players walks a
	-- stair's bare treads, not the clip laid over them
	self:SetSolidMask(Host.current:SolidMask())
	-- an NPC to the map: a trigger flagged for NPCs (a spawn door's) sees it only so
	self:AddFlags(FL_NPC)
	self.state = {}
	self:SetupNWProps()
	local state = self.state
	state.parts = parts
	-- each component made by its implementation: refused where the binary has no native one,
	-- or what one makes does not answer its interface
	local made, why = pcall(function()
		-- its form (model, blood, hull), whatever its body; then its body, over its hull
		Body.Form(self)
		-- what a class keeps of its own on its body (base_nextsoldier's weapons)
		state.body = {}
		self.body = parts:Make(Components.BODY, self)
		-- after its form, which sets its model
		self:SetupCache()
		state.life = Life()
		Loco.Configure(self)
		state.loco = parts:Make(Components.LOCOMOTION, self)
		state.jumps = Jumps.New()
		state.battery = NewBattery(self)
		self.vision = parts:Make(Components.VISION, self)
		state.attention = Vision.Attending.New(self)
	end)
	if not made then
		Refuse(self, "its components were refused: " .. tostring(why))
		return
	end
	Bots[self] = true
	-- cut, GMod's CLuaBehaviour stays its root
	if not parts:Kept(Components.BEHAVIOR) then return end
	-- its behaviour, in CLuaBehaviour's place: CLuaNextBot::Spawn resets the intention before
	-- it calls this, so the root holds for the bot's life; then its legs
	local adopted, why = pcall(engine.Adopt, self, self:RootAction(), self)
	if adopted then
		local legs = self:LegsAction()
		if legs then adopted, why = pcall(engine.InsertGroup, self, legs, self) end
	end
	if not adopted then
		Refuse(self, "its behaviour was refused: " .. tostring(why))
		return
	end
	state.debug = Action.DebugNpc(self, engine.Stack, engine.GroupStack)
end

-- Its behaviour (ENT.Behavior), one per bot: a class whose root takes more than its name
-- returns its own.
function ENT:RootAction() return action_registry.New(self.Behavior) end

-- Its legs' first action (ENT.Legs), or none: a class whose legs take more than a name (a
-- native kind's config: engine.NextLegs) returns its own.
function ENT:LegsAction()
	if self.Legs then return action_registry.New(self.Legs) end
end

-- Its first behaviour, an engine action contained under its root, started by the engine
-- before the root; none by default.
function ENT:InitialAction() end

-- The components its class cannot run without (nextsoldier.components' names), its spawn
-- refused where its cut cuts one: its behaviour, where it has legs, which run beside it. A
-- class that needs more answers them all.
function ENT:NeededComponents()
	if self.Legs then return { Components.BEHAVIOR } end
	return {}
end

-- Begins again (TF2's INextBot::Reset): a new life, its senses, path, scramble and jumps
-- afresh, and its networked properties at their defaults. What it holds and how it stands are
-- kept.
function ENT:Reset()
	local state = self.state
	state.life = Life()
	-- a life's locomotion and jumps, made again by its implementation
	state.loco = state.parts:Make(Components.LOCOMOTION, self)
	state.jumps = Jumps.New()
	state.battery = NewBattery(self)
	self.vision:Reset()
	self.body:Reset()
	state.attention = Vision.Attending.New(self)
	self:SetupNWProps()
end

-- Its battery (nextsoldier.behavior.battery), and whether it is spent and not yet recovered:
-- then it walks, looks at its slowest, would rather retreat (its root's ShouldRetreat), and a
-- class backs off (base_nextsoldier's intention).
function ENT:Battery() return self.state.battery end
function ENT:IsExhausted() return self.state.battery:Exhausted(CurTime()) end

-- An action's cost drawn from its battery: a BatteryDefaults name (SprintCost) or an amount,
-- scaled; what it spent.
function ENT:SpendBattery(cost, scale)
	local amount = type(cost) == "string" and self.BatteryDefaults[cost] or cost
	return self.state.battery:Draw(CurTime(), (amount or 0) * (scale or 1))
end

-- Clever play rewarded: a BatteryDefaults name (ManeuverReward) or an amount.
function ENT:RewardBattery(reward)
	local amount = type(reward) == "string" and self.BatteryDefaults[reward] or reward
	self.state.battery:Reward(CurTime(), amount or 0)
end

function ENT:IsAlive() return self.state.life.alive end
function ENT:IsDead() return not self:IsAlive() end
function ENT:IsDown() return false end

-- Hurt (the engine raises this before the damage is taken): whoever did it is noticed at the
-- next look, wherever it stands, and its head turns to them at once (its attention's "hurt"
-- request).
function ENT:OnInjured(dmg)
	local attacker = dmg:GetAttacker()
	if IsValid(attacker) and attacker ~= self then
		self.vision:Hurt(attacker)
		self:AttendAs("hurt", attacker)
		self:Refocus()
	end
end

-- Dead: the class's OnDeath, then the body: a ragdoll (RagdollOnDeath), or removed once it has
-- lingered (Linger: the clients' ragdoll handoff), with no coroutine to pause, as TF2 keeps
-- none.
function ENT:OnKilled(dmg)
	local life = self.state.life
	if not life.alive then return end
	life.alive, life.linger = false, 0
	self.vision:Reset()
	self.state.loco:Halt()
	hook.Run("OnNPCKilled", self, dmg:GetAttacker(), dmg:GetInflictor())
	self:OnDeath(dmg)
	if self.NextBotDefaults.RagdollOnDeath then
		self:BecomeRagdoll(dmg)
	else
		SafeRemoveEntityDelayed(self, life.linger)
	end
end

function ENT:Linger(seconds)
	local life = self.state.life
	life.linger = math.max(life.linger, seconds)
end

-- Dying, its body plays sequence once, from the start, as its last (a canned death), and
-- nothing else; the sequence's length in seconds.
function ENT:DeathSequence(sequence)
	self.state.life.deathSequence = sequence
	self:ResetSequence(sequence)
	self:SetCycle(0)
	self:SetPlaybackRate(1)
	return self:SequenceDuration(sequence)
end

-- No longer one of the live bots others' noises reach; what its root holds and its legs end
-- now, while it is whole (the engine's own end comes from its destructor, when an OnEnd could
-- no longer use it). Its root goes with it.
function ENT:OnRemove()
	Bots[self] = nil
	if self.state and self.state.debug then
		nextsoldier.engine.End(self)
		nextsoldier.engine.EndGroup(self)
	end
end

-------------------------------------------------------------------------------
-- The update: no coroutine. The engine's hooks update its components each tick, as TF2's
-- INextBot::Update does: Think its locomotion and senses, BodyUpdate its body, and its
-- intention its behaviour (the root, sv_main) and then its legs.

-- Only CLuaBehaviour calls these: on a bot whose behaviour was refused and is about to go, and
-- each update on one whose class cut its behaviour (ENT.Cut), which drives it here: nothing.
function ENT:BehaveStart() end
function ENT:BehaveUpdate(interval) end

-- How fast it wants to go now: its walk (a class weighs its own state).
function ENT:CalcDesiredSpeed() return self.LocomotionDefaults.WalkSpeed end

function ENT:Think()
	if not self.state then return end
	if self.DebugDrawPath then
		local path = self:GetPath()
		if path and path:IsValid() then path:Draw() end
	end
	if self:IsAlive() then
		local now = CurTime()
		self.state.loco:Update(now)
		self:DrainVision()
		self.state.attention:Update(now)
	end
	self:NextThink(CurTime())
	return true
end

function ENT:BodyUpdate()
	if self.state and self.body then self.body:Tick() end
end

-------------------------------------------------------------------------------
-- Debugging: the generic debug layer's behavior view. What its root holds, as the engine holds
-- it, when it holds anything; else the class's own name for what it does (DebugBehavior).

function ENT:DebugStack()
	local debug = self.state.debug
	if debug and #nextsoldier.engine.Stack(self) > 1 then return debug:Stack() end
	local name = self.DebugBehavior or self:GetClass()
	return self:GetClass(), {
		{
			depth = 0,
			name = name,
			short = name,
		},
	}
end

function ENT:DebugWatch(log)
	local debug = self.state.debug
	if debug then debug:Watch(log) end
	self.DebugBehaviorLog = log
end

function ENT:DebugBehaviorChanged(from, to)
	local log = self.DebugBehaviorLog
	if log and from ~= to then
		log:Event((from or "(none)") .. " -> " .. to)
	end
end

-- Whether its root is still its behaviour: false once something reset its intention, which
-- put a CLuaBehaviour back.
function ENT:IsAdopted() return nextsoldier.engine.Adopted(self) end

-------------------------------------------------------------------------------
-- The hooks' defaults, for a class that does not define one or calls this one through. The
-- ones with work of their own are their component's: OnStartClimbing and CustomClimbing
-- (sv_jumps), OnSound (sv_vision), GetPathGenerator and OnComputePath (sv_locomotion).

-- Its own copy of its profile (self.BodyDefaults and the rest), before anything is built from
-- it: a class changes this bot's (a model drawn at random, a pace varied).
function ENT:OnProfile() end
function ENT:OnNewEnemy(enemy) end
function ENT:OnEnemyChange(old, new) end
function ENT:OnLastEnemy(enemy) end
function ENT:OnFetchEnemy(a, b) return nil end
function ENT:OnSpotted(ent) end
function ENT:OnLost(ent) end
function ENT:OnUpdateAnimation() return nil end
function ENT:OnDeath(dmg) end
