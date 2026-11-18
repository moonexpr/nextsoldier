-- base_nextsoldier, server side: the composition root. It builds the bot's
-- components into self.state and owns its life; each component's state and
-- update are its own file's:
--   net        shared.lua      what the clients are told
--   loco       sv_locomotion   the path followed, scrambles, jumps (sv_jumps)
--   body       sv_body         hull, posture, animation, aim, weapons (sv_weapons)
--   senses     sv_vision       what it sees and hears, its enemy, its attention
--   intention  sv_intention    whom it fights and how, AI on or off
--   life       here            alive, lingering, its death sequence
AddCSLuaFile("cl_init.lua")
AddCSLuaFile("shared.lua")
AddCSLuaFile("sh_helpers.lua")
local Profile = include("shared.lua")
local Loco = include("sv_locomotion.lua")
include("sv_jumps.lua")
local Body = include("sv_body.lua")
include("sv_weapons.lua")
local Senses = include("sv_vision.lua")
local Intention = include("sv_intention.lua")

local Action = nextsoldier.behavior.action
local Locomotion = nextsoldier.locomotion
-- The mode hosting the soldier gives what NextSoldier does not read for itself.
local Host = nextsoldier.host
-- The live bots on this base, which others' noises reach (DrGBase keeps
-- its own: DrGBase.GetNextbots).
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

-------------------------------------------------------------------------------
-- The bot: setup, life

-- Its profile first, which the class has its say over (OnProfile); then the
-- bot itself, and each component made from its part of the profile.
function ENT:Initialize()
	Profile(self)
	self:OnProfile()
	local nextbot = self.NextBotDefaults
	self:SetHealth(nextbot.SpawnHealth)
	self:SetMaxHealth(nextbot.SpawnHealth)
	-- what it walks on: under the engine's NPC mask a body on a map built for
	-- players walks a stair's bare treads, not the clip laid over them
	self:SetSolidMask(Host.current:SolidMask())
	-- an NPC to the map: a trigger flagged for NPCs (a spawn door's, which
	-- the AI war flags) sees it only so
	self:AddFlags(FL_NPC)
	self.state = {}
	self:SetupNWProps()
	local state = self.state
	state.body = Body.Initialize(self)
	-- after the body, which sets its model
	self:SetupCache()
	state.intention = Intention.New(self)
	state.life = Life()
	state.loco = Loco.Initialize(self)
	state.senses = Senses.New(self)
	-- its engine components as GMod gives it loco: self.body, self.vision and
	-- self.intention (addons/nextsoldier/native), where the binary bound them
	if nextsoldier.engine.Components then nextsoldier.engine.Components(self) end
	Bots[self] = true
	self:ReadRanges()
	local weapons = self.BodyDefaults.Weapons
	if #weapons > 0 then self:SelectWeapon(self:GiveWeapon(weapons[math.random(#weapons)])) end
	self:CustomInitialize()
end

-- Begins again (TF2's INextBot::Reset): a new life, its senses, path,
-- scramble and jumps afresh, and its networked properties at their
-- defaults. What it holds and how it stands are kept.
function ENT:Reset()
	local state = self.state
	state.life = Life()
	state.loco = Loco.New(self)
	state.senses = Senses.New(self)
	self:SetupNWProps()
end

function ENT:IsAlive() return self.state.life.alive end
function ENT:IsDead() return not self:IsAlive() end
function ENT:IsDown() return false end

-- The team it fights for: the one its host set (its ws_team), read through
-- Team as a player's is.
function ENT:Team() return self:GetNW2Int("ws_team", TEAM_UNASSIGNED) end

-- Hurt (the engine raises this before the damage is taken): whoever did it
-- is noticed at the next look, wherever it stands, and its head turns to
-- them at once (its attention's "hurt" request).
function ENT:OnInjured(dmg)
	local attacker = dmg:GetAttacker()
	if IsValid(attacker) and attacker ~= self then
		self.state.senses.attacker = attacker
		self:AttendAs("hurt", attacker)
		self:Refocus()
	end
end

-- Dead: the class's OnDeath, then the body: a ragdoll (RagdollOnDeath), or
-- removed once it has lingered (Linger: the clients' ragdoll handoff), with
-- no coroutine to pause, as TF2 keeps none.
function ENT:OnKilled(dmg)
	local life = self.state.life
	if not life.alive then return end
	life.alive, life.linger = false, 0
	self.state.senses.enemy = nil
	self.state.loco.scramble = nil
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

-- Dying, its body plays sequence once, from the start, as its last (a canned
-- death), and nothing else; the sequence's length in seconds.
function ENT:DeathSequence(sequence)
	self.state.life.deathSequence = sequence
	self:ResetSequence(sequence)
	self:SetCycle(0)
	self:SetPlaybackRate(1)
	return self:SequenceDuration(sequence)
end

-- No longer one of the live bots others' noises reach.
function ENT:OnRemove() Bots[self] = nil end

-------------------------------------------------------------------------------
-- The update: no coroutine. BehaveStart (the engine's, once at spawn) resets
-- the bot, and the engine's hooks update its components each tick, as TF2's
-- INextBot::Update does: Think its locomotion, BodyUpdate its body,
-- BehaveUpdate its intention (which looks, through its senses).

function ENT:BehaveStart()
	self:Reset()
	local action = self:NSInitialAction()
	if action then
		nextsoldier.engine.Insert(self, action)
		self.state.intention.engineDebug = Action.DebugNpc(self, nextsoldier.engine.Stack, nextsoldier.engine.GroupStack)
	end
end

-- The first of this class's behaviours as the engine's own Actions (a table of
-- hooks, addons/nextsoldier/native), which needs the binary; none by default.
function ENT:NSInitialAction() end

-- Whether an engine action may steer its body: the engine updates one whatever the body
-- is doing, where BehaveUpdate waits.
function ENT:NSMayAct()
	return self:IsAlive() and not self:IsScrambling() and not self:IsAIDisabled()
end

function ENT:BehaveUpdate(interval)
	if not self:IsAlive() then return end
	self:CustomThink()
	if self:IsScrambling() or self:IsAIDisabled() then return end
	-- the class's pace, slowed while it recovers from a hard landing
	local speed = self:CalcDesiredSpeed()
	self.loco:SetDesiredSpeed(Locomotion.Recovering(speed, CurTime(), self.state.loco.impactUntil))
	self:IntentionUpdate(interval)
end

function ENT:Think()
	if self.NSDebugDrawPath then
		local path = self:GetPath()
		if path and path:IsValid() then path:Draw() end
	end
	if self:IsAlive() then
		local now = CurTime()
		self.state.loco:Update(now)
		self.state.senses:Update(now)
	end
	self:NextThink(CurTime())
	return true
end

function ENT:BodyUpdate() self.state.body:Update(CurTime()) end

-------------------------------------------------------------------------------
-- Debugging: the generic debug layer's behavior view. Classes with their own
-- behavior state expose it through NSBehavior; AI-war soldiers supply their
-- richer action stack through WSNbDebugNpcs instead.

function ENT:NSDebugStack()
	local engineDebug = self.state.intention.engineDebug
	if engineDebug then return engineDebug:Stack() end
	local name = self.NSBehavior or self:GetClass()
	return self:GetClass(), {
		{
			depth = 0,
			name = name,
			short = name,
		},
	}
end

function ENT:NSDebugWatch(log)
	local engineDebug = self.state.intention.engineDebug
	if engineDebug then engineDebug:Watch(log) end
	self.NSDebugBehaviorLog = log
end

function ENT:NSDebugBehaviorChanged(from, to)
	local log = self.NSDebugBehaviorLog
	if log and from ~= to then
		log:Event((from or "(none)") .. " -> " .. to)
	end
end

-------------------------------------------------------------------------------
-- The hooks' defaults (nextsoldier.base's HOOKS), for a class that does not
-- define one or calls this one through. The ones with work of their own are
-- their component's: OnStartClimbing and CustomClimbing (sv_jumps), OnSound
-- (sv_vision), GetPathGenerator (sv_locomotion), CalcDesiredSpeed
-- (sv_intention).

-- Its own copy of its profile (self.BodyDefaults and the rest), before
-- anything is built from it: a class changes this bot's (a model drawn at
-- random, a pace varied).
function ENT:OnProfile() end
function ENT:CustomInitialize() end
function ENT:CustomThink() end
function ENT:OnIdle() end
function ENT:OnNewEnemy(enemy) end
function ENT:OnEnemyChange(old, new) end
function ENT:OnLastEnemy(enemy) end
function ENT:OnFetchEnemy(a, b) return nil end
function ENT:OnChaseEnemy(enemy) return false end
function ENT:OnAvoidEnemy(enemy) return false end
function ENT:OnIdleEnemy(enemy) return false end
function ENT:OnRangeAttack(enemy) return false end
function ENT:OnMeleeAttack(enemy, weapon) return false end
function ENT:OnSpotted(ent) end
function ENT:OnLost(ent) end
function ENT:OnComputePath(from, to, ladder) return nil end
function ENT:OnWeaponChange(old, new) end
function ENT:OnUpdateAnimation() return nil end
function ENT:OnAnimEvent(event, ...) end
function ENT:OnTakeDamage(dmg, hitgroup) return nil end
function ENT:OnTraceAttack(dmg, dir, trace) end
function ENT:OnDealtDamage(victim, dmg) end
function ENT:OnDeath(dmg) end

-- What a soldier deals, scaled by its class's OnDealtDamage (a number, else
-- as dealt).
hook.Add("EntityTakeDamage", "base_nextsoldier_dealt", function(victim, dmg)
	local attacker = dmg:GetAttacker()
	if not (IsValid(attacker) and attacker.IsNextSoldier) then return end
	local scale = attacker:OnDealtDamage(victim, dmg)
	if isnumber(scale) then dmg:ScaleDamage(scale) end
end)
