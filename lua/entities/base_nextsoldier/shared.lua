-- base_nextsoldier: the soldier (issue #8 L1, docs/base-nextsoldier-plan.md) on
-- base_nextbot2, implementing the interface our code keeps of DrGBase's (nextsoldier.base)
-- from scratch. base_nextbot2 is the bot: its life, locomotion, body, vision and its root in
-- the engine's Behavior; this adds what a soldier is: its relations and factions, whom it
-- fights and how (its intention), what it holds and where it aims. No coroutine runs: TF2
-- runs none per bot.
--
-- A soldier class sets ENT.Base = "base_nextsoldier", the profile values it
-- changes (the *Defaults tables below) and defines the hooks it wants
-- (nextsoldier.base's HOOKS); the base raises them and keeps its own
-- defaults for the ones a class calls through.
--
-- Files: shared.lua (this: the soldier's profile and networked fields), cl_init.lua (its
-- head, drawn), init.lua (the soldier's setup and its update), sv_intention, sv_weapons and
-- sv_aim; base_nextbot2's for the rest.
--
-- Its state lives in self.state, one table per component, each declared whole
-- by its constructor; a class keeps its own fields beside state, never in it.

ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "NextSoldier"
ENT.Spawnable = false
ENT.IsNextSoldier = true

-- The profile's defaults (nextsoldier.base's FIELDS), by component. A class
-- sets only the values it changes, in a table of the same name
-- (ENT.LocomotionDefaults = { WalkSpeed = 75 }); the rest are its base
-- class's. Each bot reads its own copy under the same name
-- (self.LocomotionDefaults: base_nextbot2's SetupProfile), which only it changes.
ENT.NextBotDefaults = {
	SpawnHealth = 100,
	RagdollOnDeath = true,
	Factions = {},
	DefaultRelationship = D_NU,
}
ENT.LocomotionDefaults = {
	-- its paces: CalcDesiredSpeed chooses between them
	WalkSpeed = 90,
	RunSpeed = 220,
	ClimbLedges = false,
	ClimbLedgesMaxHeight = 64,
	DeathDropHeight = 200,
}
-- None by default: BloodColor, CollisionBounds (its half width and height,
-- else a player's hull: _Hull), IdleAnimation, WalkAnimation, RunAnimation
-- (else a player model's acts), OnDamageSounds, OnDeathSounds.
ENT.BodyDefaults = {
	Model = "models/player/kleiner.mdl",
	Weapons = {},
}
ENT.IntentionDefaults = {
	ReachEnemyRange = 600,
	AvoidEnemyRange = 0,
	RangeAttackRange = 1500,
	MeleeAttackRange = 60,
}

-- The profile's tables: base_nextbot2's and the soldier's intention.
ENT.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "BatteryDefaults", "IntentionDefaults" }

local BaseClass = baseclass.Get("base_nextbot2")

-- What the server tells the clients beside base_nextbot2's (its attention's focus), each
-- field an NW2 variable: whether it fights, and the enemy it fights (sv_aim).
local NETWORKED

function ENT:NetworkedFields()
	if not NETWORKED then
		NETWORKED = {
			fighting = self.NetworkedField("Bool", "Fighting", false),
			enemy = self.NetworkedField("Entity", "Enemy", NULL),
		}
		for name, field in pairs(BaseClass.NetworkedFields(self)) do NETWORKED[name] = field end
	end
	return NETWORKED
end

-- What it reads of its model (base_nextbot2's), and of its guns' models: each gun's muzzle
-- attachment (GiveWeapon), found once, built again with the rest.
function ENT:SetupCache()
	BaseClass.SetupCache(self)
	self.state.cache.muzzles = setmetatable({}, { __mode = "k" })
	local body = self.state.body
	if body and body.weapons then
		for _, weapon in pairs(body.weapons) do
			if IsValid(weapon) then self:_CacheMuzzle(weapon) end
		end
	end
end

-- A gun's muzzle attachment, kept in its cache when the gun has one.
function ENT:_CacheMuzzle(weapon)
	local muzzle = weapon:LookupAttachment("muzzle")
	self.state.cache.muzzles[weapon] = muzzle and muzzle > 0 and muzzle or nil
end

