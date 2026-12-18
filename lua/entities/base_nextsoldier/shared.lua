-- base_nextsoldier: the soldier (issue #8 L1, docs/base-nextsoldier-plan.md) on
-- base_nextbot2, implementing what our code kept of DrGBase's interface
-- from scratch. base_nextbot2 is the bot: its life, locomotion, body, vision and its root in
-- the engine's Behavior; this adds what a soldier is: its relations and factions, whom it
-- fights and how (its intention), what it holds and where it aims. No coroutine runs: TF2
-- runs none per bot.
--
-- A soldier class sets ENT.Base = "base_nextsoldier", the profile values it
-- changes (the *Defaults tables below) and defines the hooks it wants
-- (its own hooks); the base raises them and keeps its own
-- defaults for the ones a class calls through.
--
-- Files: shared.lua (this: the soldier's profile and networked fields), cl_init.lua (its
-- head, drawn), init.lua (the soldier's setup and its update), sv_intention, sv_weapons and
-- sv_aim; base_nextbot2's for the rest.
--
-- Its state lives in self.state, one table per component, each declared whole
-- by its constructor; a class keeps its own fields beside state, never in it.

--- `"base_nextbot2"`, the NextBot base it is built on.
ENT.Base = "base_nextbot2"
--- `"nextbot"`: a NextBot.
ENT.Type = "nextbot"
--- Its name, `"NextSoldier"`.
ENT.PrintName = "NextSoldier"
--- False: the base is not in the spawn menu. A class on it may be.
ENT.Spawnable = false
--- True: it marks an entity as a soldier on this base.
ENT.IsNextSoldier = true

-- The profile's defaults (the base's fields), by component. A class
-- sets only the values it changes, in a table of the same name
-- (ENT.LocomotionDefaults = { WalkSpeed = 75 }); the rest are its base
-- class's. Each bot reads its own copy under the same name
-- (self.LocomotionDefaults: base_nextbot2's SetupProfile), which only it changes.
--- Its profile's NextBot values: 100 health, a ragdoll on death, no factions and no feeling toward
--- anyone by default. `Factions` lists the factions it joins as it is made, and it hates each one's
--- enemy, as the host names it.
---@type table
ENT.NextBotDefaults =
{
	SpawnHealth = 100,
	RagdollOnDeath = true,
	Factions = {},
	DefaultRelationship = D_NU
}
--- Its profile's locomotion: a walk of 90 units a second, a run of 220, and a death drop of 200 units.
--- `GetDesiredSpeed` chooses between the walk and the run.
---@type table
ENT.LocomotionDefaults =
{
	-- its paces: GetDesiredSpeed chooses between them
	WalkSpeed = 90,
	RunSpeed = 220,
	DeathDropHeight = 200
}
-- None by default: BloodColor, CollisionBounds (its half width and height,
-- else a player's hull: _Hull), IdleAnimation, WalkAnimation, RunAnimation
-- (else a player model's acts), OnDamageSounds, OnDeathSounds.
--- Its profile's body: its model, and `Weapons`, the weapon classes one of which it is given at random
--- as it spawns, none by default. `BloodColor`, `CollisionBounds`, `IdleAnimation`, `WalkAnimation`,
--- `RunAnimation`, `OnDamageSounds` and `OnDeathSounds` are unset, and a class may set them.
---@type table
ENT.BodyDefaults =
{
	Model = "models/player/kleiner.mdl",
	Weapons = {}
}
--- Its profile's ranges, in units: beyond `ReachEnemyRange`, 600, it chases its enemy; nearer than
--- `AvoidEnemyRange`, 0, it backs away; it fires within `RangeAttackRange`, 1500, and strikes within
--- `MeleeAttackRange`, 60.
---@type table
ENT.IntentionDefaults =
{
	ReachEnemyRange = 600,
	AvoidEnemyRange = 0,
	RangeAttackRange = 1500,
	MeleeAttackRange = 60
}

--- The profile's tables, `base_nextbot2`'s four and the soldier's `IntentionDefaults`.
---@type table
ENT.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "BatteryDefaults", "IntentionDefaults" }

local BaseClass = baseclass.Get ("base_nextbot2")

local NETWORKED

--- What the server tells the clients, each an NW2 variable: `base_nextbot2`'s fields, its attention's
--- focus, with `fighting`, whether it fights, and `enemy`, the enemy it fights, which its aim sets.
---@return table fields Each field by name, the same table at every call.
function ENT:NetworkedFields ()
	if not NETWORKED then
		NETWORKED =
		{
			fighting = self.NetworkedField ("Bool", "Fighting", false),
			enemy = self.NetworkedField ("Entity", "Enemy", NULL)
		}
		for name, field in pairs (BaseClass.NetworkedFields (self)) do NETWORKED [name] = field end
	end
	return NETWORKED
end

--- Reads what it needs of its model, as `base_nextbot2` does, and of its guns' models: each gun's
--- muzzle attachment, found once and built again with the rest.
---@return nil
function ENT:SetupCache ()
	BaseClass.SetupCache (self)
	self.state.cache.muzzles = setmetatable ({}, { __mode = "k" })
	local body = self.state.body
	if body and body.weapons then
		for _, weapon in pairs (body.weapons) do
			if IsValid (weapon) then self:_CacheMuzzle (weapon) end
		end
	end
end

-- A gun's muzzle attachment, kept in its cache when the gun has one.
function ENT:_CacheMuzzle (weapon)
	local muzzle = weapon:LookupAttachment ("muzzle")
	self.state.cache.muzzles [weapon] = muzzle and muzzle > 0 and muzzle or nil
end
