-- base_nextsoldier: NextSoldier's own NextBot base (issue #8 L1,
-- docs/base-nextsoldier-plan.md), implementing the interface our code keeps
-- of DrGBase's (nextsoldier.base) from scratch, organised as TF2's NextBot
-- in source-sdk-2013: the bot (life and relations) and its locomotion,
-- body, vision and intention, each a component under self.state, updated every
-- tick from the engine's hooks. No coroutine runs: TF2 runs none per bot.
--
-- A soldier class sets ENT.Base = "base_nextsoldier", the profile values it
-- changes (the *Defaults tables below) and defines the hooks it wants
-- (nextsoldier.base's HOOKS); the base raises them and keeps its own
-- defaults for the ones a class calls through.
--
-- Files: shared.lua (this: the profile and the networked facade),
-- sh_helpers.lua (the base's own helpers), cl_init.lua (its head, drawn),
-- init.lua (the composition root: the bot's life and the hooks' defaults)
-- and one sv_ file per component.
--
-- Its state lives in self.state, one table per component, each declared whole
-- by its constructor; a class keeps its own fields beside state, never in it.

ENT.Base = "base_nextbot"
ENT.Type = "nextbot"
ENT.PrintName = "NextSoldier"
ENT.Spawnable = false
ENT.IsNextSoldier = true

-- The profile's defaults (nextsoldier.base's FIELDS), by component. A class
-- sets only the values it changes, in a table of the same name
-- (ENT.LocomotionDefaults = { WalkSpeed = 75 }); the rest are its base
-- class's. Each bot reads its own copy under the same name
-- (self.LocomotionDefaults: Profile), which only it changes.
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

-- Its hull's height crouching; routes measure it crouched in a crouch area
-- (includes.nav_clearance).
ENT.NSCrouchHeight = 36

include("sh_helpers.lua")

-- The profile's tables.
local PROFILE = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "IntentionDefaults" }

-- Gives a bot its own copy of each profile table, under the same name: a
-- table of its own (a class's OnProfile changes only this bot's) that
-- reads through to its class's, each class's to its base class's.
local function Profile(bot)
	for _, key in ipairs(PROFILE) do
		local nearest, below
		local class = bot:GetClass()
		while class do
			local stored = scripted_ents.GetStored(class)
			if not stored then break end
			local defaults = rawget(stored.t, key)
			if defaults then
				if below then setmetatable(below, { __index = defaults }) end
				nearest, below = nearest or defaults, defaults
			end
			class = stored.t.Base
		end
		bot[key] = setmetatable({}, { __index = nearest })
	end
end

-- What the server tells the clients, each field an NW2 variable: whether it
-- fights, the enemy it fights, and its attention's focus (sv_vision):
-- whether it looks at anything, the entity (else NULL: a place), the point,
-- and whether its head snaps there.
local Entity = FindMetaTable("Entity")

local function Field(kind, key, default)
	return {
		get = Entity["GetNW2" .. kind],
		set = Entity["SetNW2" .. kind],
		key = key,
		default = default,
	}
end

local NETWORKED = {
	fighting = Field("Bool", "NSFighting", false),
	enemy = Field("Entity", "NSEnemy", NULL),
	looking = Field("Bool", "NSLooking", false),
	look = Field("Entity", "NSLook", NULL),
	lookAt = Field("Vector", "NSLookAt", vector_origin),
	urgent = Field("Bool", "NSLookUrgent", false),
}

-- The facade's own key for its entity, apart from every field's name.
local BOT = {}

local function FieldOf(name)
	local field = NETWORKED[name]
	if not field then error("base_nextsoldier: no networked field " .. tostring(name), 3) end
	return field
end

-- Reading a field reads its NW2 variable; writing one sets it, only when it
-- changes.
local NetworkedMeta = {
	__index = function(net, name)
		local field = FieldOf(name)
		return field.get(net[BOT], field.key, field.default)
	end,
	__newindex = function(net, name, value)
		local field, bot = FieldOf(name), net[BOT]
		if field.get(bot, field.key, field.default) ~= value then field.set(bot, field.key, value) end
	end,
}

-- Its networked properties, self.state.net: a facade that is the same on the
-- server and its clients. On the server every property is set back to its
-- default, so a bot begun again (Reset) tells its clients it neither
-- fights nor looks at anything.
function ENT:SetupNWProps()
	local net = setmetatable({ [BOT] = self }, NetworkedMeta)
	self.state.net = net
	if SERVER then
		for name, field in pairs(NETWORKED) do net[name] = field.default end
	end
end

-- The range a model's aim_yaw turns through, in degrees, or nil for a
-- model without one.
local function AimYawRange(bot)
	local pose = bot:LookupPoseParameter("aim_yaw")
	if pose < 0 then return nil end
	local low, high = bot:GetPoseParameterRange(pose)
	return {
		low = low,
		high = high,
	}
end

-- What it reads of its model and its guns' models, found once, in
-- self.state.cache: built again whenever its model changes (the server's
-- Body:Update and a client's Draw compare cache.model each tick), or by
-- whoever changes a model.
function ENT:SetupCache()
	local eyes = self:LookupAttachment("eyes")
	local cache = {
		-- the model it was built for
		model = self:GetModel(),
		-- its eyes attachment, or nil for a model without one
		eyes = eyes and eyes > 0 and eyes or nil,
		aimYaw = AimYawRange(self),
		-- the act it plays for each hold and jump phase, or false for none
		-- (JumpAct), found as each is first asked for
		jumpActs = {},
		-- each gun's muzzle attachment (GiveWeapon)
		muzzles = setmetatable({}, { __mode = "k" }),
	}
	self.state.cache = cache
	local body = self.state.body
	if body then
		for _, weapon in pairs(body.weapons) do
			if IsValid(weapon) then self:_CacheMuzzle(weapon) end
		end
	end
end

-- Whether its model has changed since its cache was built; then it is
-- built again.
function ENT:RefreshCache()
	if self:GetModel() ~= self.state.cache.model then self:SetupCache() end
end

-- A gun's muzzle attachment, kept in its cache when the gun has one.
function ENT:_CacheMuzzle(weapon)
	local muzzle = weapon:LookupAttachment("muzzle")
	self.state.cache.muzzles[weapon] = muzzle and muzzle > 0 and muzzle or nil
end

return Profile
