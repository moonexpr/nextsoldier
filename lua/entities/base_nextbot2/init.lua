-- base_nextbot2, server side: the composition root. It builds the bot's components into
-- self.state, puts its root in the engine's Behavior and owns its life; each component's
-- state and update are its own file's:
--   net     shared.lua      what the clients are told
--   loco    locomotion/sv_locomotion   the path followed, climbs, jumps (sv_jumps)
--   body    body/sv_body               self.body, its CLuaNextBotBody: hull, posture, animation
--   vision  vision/sv_vision           self.vision, its CLuaNextBotVision: what it sees and
--                                      hears, its enemy; and its attention, what its head
--                                      looks at
--   speech  body/sv_speech             what it says by the response rules (ENT:Speak), and
--                                      the line played
--   melee   body/sv_melee              what it measures of a victim for a swing's blow
--                                      (MeleeInterval)
--   root    behavior/sv_main           its behaviour, at its Behavior's top (ENT.Behavior),
--                                      and its legs beside it (ENT.Legs)
--   life    here            alive, lingering, its death sequence
AddCSLuaFile("cl_init.lua")
AddCSLuaFile("shared.lua")
AddCSLuaFile("sh_helpers.lua")
AddCSLuaFile("body/cl_smooth.lua")
include("shared.lua")
local Loco = include("locomotion/sv_locomotion.lua")
include("locomotion/sv_jumps.lua")
local Body = include("body/sv_body.lua")
local Attending = include("vision/sv_vision.lua")
local Speech = include("body/sv_speech.lua")
include("body/sv_melee.lua")
include("behavior/sv_main.lua")

local Action = nextsoldier.behavior.action
local Battery = nextsoldier.behavior.battery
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
	-- the engine's components (self.loco is GMod's own; self.body, self.vision and
	-- self.intention are made over them: the first two are ours below)
	if engine.Components then engine.Components(self) end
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
	-- whether a player could see it, and when that is asked again (BodyShown)
	self.state.shown = { seen = false, next = 0 }
	self:SetupNWProps()
	local state = self.state
	-- its body and its vision, in Rust: refused where the binary has none
	local made, why = pcall(function()
		state.body = Body.Initialize(self)
		-- after the body, which sets its model
		self:SetupCache()
		state.life = Life()
		state.loco = Loco.Initialize(self)
		state.battery = NewBattery(self)
		self:SetupVision()
		state.attention = Attending.New(self)
		state.speech = Speech.New()
	end)
	if not made then
		Refuse(self, "its components were refused: " .. tostring(why))
		return
	end
	Bots[self] = true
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

-- Begins again (TF2's INextBot::Reset): a new life, its senses, path, climb and jumps
-- afresh, and its networked properties at their defaults. What it holds and how it stands are
-- kept.
function ENT:Reset()
	local state = self.state
	state.life = Life()
	state.loco = Loco.New(self)
	state.battery = NewBattery(self)
	self.vision:Reset()
	self.body:Reset()
	state.attention = Attending.New(self)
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
	self.state.loco:EndClimb()
	hook.Run("OnNPCKilled", self, dmg:GetAttacker(), dmg:GetInflictor())
	self:OnDeath(dmg)
	if self.NextBotDefaults.RagdollOnDeath then
		self:BecomeRagdoll(dmg)
		-- its ragdoll has its pose; until the engine removes it, it is drawn no more, nor what
		-- it holds, so its body does not stand a moment over its ragdoll
		self:SetNoDraw(true)
		for _, child in ipairs(self:GetChildren()) do
			if IsValid(child) then child:SetNoDraw(true) end
		end
	else
		SafeRemoveEntityDelayed(self, life.linger)
	end
end

-- How often whether a player could see it is asked again.
local SHOWN_EVERY = 0.25

-- Whether a player could see it: it is in a player's PVS, asked again every SHOWN_EVERY.
function ENT:BodyShown(now)
	local shown = self.state.shown
	if now >= shown.next then
		shown.next, shown.seen = now + SHOWN_EVERY, false
		for _, ply in player.Iterator() do
			if ply:TestPVS(self) then
				shown.seen = true
				break
			end
		end
	end
	return shown.seen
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

-- Only CLuaBehaviour calls these, on a bot whose behaviour was refused and is about to go:
-- nothing.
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
	-- its body every tick, as a player's animates, while a player could see it (BodyShown):
	-- its animation, its aim's pan (a tick's worth each) and its pose. Out of every view,
	-- the engine's BodyUpdate ticks it at the NextBot update's pace (nb_update_frequency, a
	-- tenth of a second); a tick at a game time it already ticked at does nothing.
	if self.body and self:BodyShown(CurTime()) then self.body:Tick() end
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

-- One thing it did, a step for the debug operations (nextsoldier/debug/sv_trace: nb2_track,
-- nb2_watch): its component ("behavior", "vision", "locomotion" or "body"), the kind of step
-- and what of it (a string, or nil). Nothing unless a session traces it (DebugTraced, which
-- sv_trace sets), so a seam that words its detail asks DebugTraced first.
function ENT:DebugStep(component, kind, detail)
	if not self.DebugTraced then return end
	hook.Run("NextBot2DebugStep", self, component, kind, detail)
end

function ENT:DebugBehaviorChanged(from, to)
	local log = self.DebugBehaviorLog
	if log and from ~= to then
		log:Event((from or "(none)") .. " -> " .. to)
	end
	if self.DebugTraced and from ~= to then self:DebugStep("behavior", "changes", (from or "(none)") .. " -> " .. to) end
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
