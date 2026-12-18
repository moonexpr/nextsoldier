-- base_nextbot2: a NextBot base for GMod on NextSoldier's technology, in place of GMod's
-- base_nextbot. Organised as TF2's NextBot in source-sdk-2013: the bot (its life) and its
-- locomotion, body, vision and intention, each a component under self.state. No coroutine
-- runs (TF2 runs none per bot): no RunBehaviour, no MoveToPos.
--
-- What it has that base_nextbot does not:
--   its root      the engine's own Behavior holds an Action of ours at its root, in place of
--                 GMod's CLuaBehaviour (nextbot2.engine.SetupNextBot2, addons/nextsoldier/native's
--                 root.rs), so its behaviours are engine Actions all the way up: the engine
--                 starts, updates, suspends and ends them, walks its queries through them and
--                 hands them events. The NEXTBOT hooks (OnInjured, OnKilled, OnContact, ...)
--                 still fire; BehaveStart and BehaveUpdate are called only where GMod's
--                 CLuaBehaviour stays, the behaviour refused or turned off (init.lua)
--   locomotion    three ways to move (ChasePath, FollowPath, PrecisePath), each a pursuit
--                 mode with TF2's repath guards; ledges, gaps, vaults and ladders climbed as
--                 climbs; a path priced by its host's hull clearance (sv_locomotion,
--                 sv_jumps)
--   vision        what it sees and hears, recognized and remembered, ranked by danger, and
--                 the contact it settles on; its attention, what its head looks at
--                 (sv_vision)
--   body          its hull and posture, its animation by hold type and jump phase, its eyes
--                 (sv_body)
--
-- It needs NextSoldier's binary (nextbot2.engine): a bot spawned without it says so and is
-- removed. It reads its host (nextbot2.host) for how a body steps and jumps, the clearance
-- a path is priced by, and what it collides with.
--
-- A class sets ENT.Base = "base_nextbot2", the profile values it changes (the *Defaults
-- tables below), its first behaviour (GetInitialAction: an engine action, contained under its
-- root) and the hooks it wants. base_nextsoldier is the soldier on it.

--- `"base_entity"`, GMod's base for a scripted entity.
ENT.Base = "base_entity"
--- `"nextbot"`: a NextBot.
ENT.Type = "nextbot"
--- Its name, `"NextBot2 Base Entity"`.
ENT.PrintName = "NextBot2 Base Entity"
--- False: the base is not in the spawn menu. A class on it may be.
ENT.Spawnable = false
--- True: it marks an entity as a bot on this base, so `if ent.IsNextBot2 then` tells one apart.
ENT.IsNextBot2 = true

-- The profile's defaults, by component. A class sets only the values it changes, in a table
-- of the same name (ENT.LocomotionDefaults = { WalkSpeed = 75 }); the rest are its base
-- class's. Each bot reads its own copy under the same name (self.LocomotionDefaults:
-- SetupProfile), which only it changes.
--- Its profile's values for the bot as a whole: `SpawnHealth`, its health as it spawns, 100, and
--- `RagdollOnDeath`, true, whether its body becomes a ragdoll when it dies, where it is removed
--- otherwise.
---@type table
ENT.NextBotDefaults = {
	SpawnHealth = 100,
	RagdollOnDeath = true,
}
--- Its profile's locomotion: its two paces, `WalkSpeed` 90 and `RunSpeed` 220 units a second;
--- `ClimbLedges`, true, whether it climbs the ledges its path asks for, and `ClimbLedgesMaxHeight`,
--- 64, how high; `DeathDropHeight`, 200, how far it will drop; `SprintJumps`, true, whether it makes
--- the sprint jumps laid on the nav mesh; and `PassBeside`, true, whether it goes round a small
--- obstacle's top its path would climb.
---@type table
ENT.LocomotionDefaults = {
	-- its paces: GetDesiredSpeed chooses between them
	WalkSpeed = 90,
	RunSpeed = 220,
	-- it climbs what its path prices as a climb, and what stands across its way no higher
	ClimbLedges = true,
	ClimbLedgesMaxHeight = 64,
	DeathDropHeight = 200,
	-- whether it makes the sprint jumps the mesh lays (sv_jumps), as its run and jump allow
	SprintJumps = true,
	-- whether it goes round a small obstacle's top its path would climb past its jump, on the
	-- side its hull clears (sv_jumps' Jumps.PassBesidePathGoal, sv_model's PassBeside): where the
	-- mesh joins two floors only over a pillar's top
	PassBeside = true,
}
-- None by default: BloodColor, CollisionBounds (its half width and height, else a player's
-- hull: _Hull), IdleAnimation, WalkAnimation, RunAnimation (else a player model's acts).
--- Its profile's body: its model, `"models/player/kleiner.mdl"`. `BloodColor`, `CollisionBounds` (a
--- Vector of its half width and its height, else a player's hull), `IdleAnimation`, `WalkAnimation`
--- and `RunAnimation` (else a player model's activities) are unset, and a class may set them.
---@type table
ENT.BodyDefaults = {
	Model = "models/player/kleiner.mdl",
}

-- Its battery (nextbot2.behavior.battery: its fatigue, and the budget of its costly work):
-- its capacity, recharge a second, the charge it is spent at and the one it recovers at; what
-- its actions cost (a sprint a second above its walk, a look at the shortest interval, a path
-- computed, a climb) and what clever play gives back (a manoeuvre made unseen, an ambush).
--- Its profile's battery (nextbot2.behavior.battery): `Capacity` 100, `Recharge` 8 a second, `Empty`
--- 5, the charge it is spent at, and `Recovered` 50, the one it recovers at; what its actions cost,
--- `SprintCost` 10, `ScanCost` 1 with `ScanCurve` 1, `RepathCost` 3, `ClimbCost` 8 and `SprintJumpCost`
--- 6; and what clever play gives back, `ManeuverReward` 12 and `AmbushReward` 25.
---@type table
ENT.BatteryDefaults = {
	Capacity = 100,
	Recharge = 8,
	Empty = 5,
	Recovered = 50,
	SprintCost = 10,
	ScanCost = 1,
	-- how much cheaper a longer look is: a look costs ScanCost x (0.2 s / its interval) ^ this,
	-- so a second costs ScanCost x 5 x that; at 1, the 1 s look spends 25 times less a second
	ScanCurve = 1,
	RepathCost = 3,
	ClimbCost = 8,
	SprintJumpCost = 6,
	ManeuverReward = 12,
	AmbushReward = 25,
}

--- The names of the profile's tables, the four above. A class that adds a table lists all of them.
---@type table
ENT.ProfileTables = { "NextBotDefaults", "LocomotionDefaults", "BodyDefaults", "BatteryDefaults" }

--- Its hull's height crouching, 36 units. Its routes measure it crouched in a crouch area.
ENT.CrouchHeight = 36

include("sh_helpers.lua")

--- Gives the bot its own copy of each profile table, under the same name: a table of its own, which
--- a class's `OnProfile` changes for this bot alone, reading through to its class's, and each
--- class's to its base class's. `Initialize` calls it.
---@return nil
-- The walk ends at a class that is its own base, as GMod's base_entity is (scripted_ents.IsBasedOn
-- stops there too), or at any class seen already.
function ENT:SetupProfile()
	for _, key in ipairs(self.ProfileTables) do
		local nearest, below
		local class, seen = self:GetClass(), {}
		while class and not seen[class] do
			seen[class] = true
			local stored = scripted_ents.GetStored(class)
			if not stored then break end
			local defaults = rawget(stored.t, key)
			if defaults and defaults ~= below then
				if below then setmetatable(below, { __index = defaults }) end
				nearest, below = nearest or defaults, defaults
			end
			class = stored.t.Base
		end
		self[key] = setmetatable({}, { __index = nearest })
	end
end

-- What the server tells the clients, each field an NW2 variable: its attention's focus
-- (sv_vision): whether it looks at anything, the entity (else NULL: a place), the point, and
-- whether its head snaps there.
local Entity = FindMetaTable("Entity")

--- Makes a networked field, an NW2 variable. It is called with a dot, not a colon. A class with
--- fields of its own makes them with it, as `base_nextsoldier` does.
---@param kind string Its NW2 type: `"Bool"`, `"Entity"`, `"Vector"`, `"String"` and the like.
---@param key string Its NW2 name.
---@param default boolean|number|string|Entity|Vector|Angle Its value until one is set, of its kind.
---@return table field The field, `{ get, set, key, default }`.
function ENT.NetworkedField(kind, key, default)
	return {
		get = Entity["GetNW2" .. kind],
		set = Entity["SetNW2" .. kind],
		key = key,
		default = default,
	}
end

local NETWORKED = {
	looking = ENT.NetworkedField("Bool", "Looking", false),
	look = ENT.NetworkedField("Entity", "Look", NULL),
	lookAt = ENT.NetworkedField("Vector", "LookAt", vector_origin),
	urgent = ENT.NetworkedField("Bool", "LookUrgent", false),
}

--- Its networked fields, by name: the base's own, its attention's focus. A class with more returns
--- the base's and its own.
---@return table fields Each field by name.
function ENT:NetworkedFields() return NETWORKED end

-- The facade's own keys for its entity and its fields, apart from every field's name.
local BOT, FIELDS = {}, {}

local function FieldOf(net, name)
	local field = net[FIELDS][name]
	if not field then error(net[BOT]:GetClass() .. ": no networked field " .. tostring(name), 3) end
	return field
end

-- Reading a field reads its NW2 variable; writing one sets it, only when it changes.
local NetworkedMeta = {
	__index = function(net, name)
		local field = FieldOf(net, name)
		return field.get(net[BOT], field.key, field.default)
	end,
	__newindex = function(net, name, value)
		local field, bot = FieldOf(net, name), net[BOT]
		if field.get(bot, field.key, field.default) ~= value then field.set(bot, field.key, value) end
	end,
}

--- Builds its networked properties, `self.state.net`, which read and write the same on the server
--- and its clients. On the server it sets each one to its default, so a bot begun again (`Reset`)
--- tells its clients it looks at nothing.
---@return nil
function ENT:SetupNWProps()
	local fields = self:NetworkedFields()
	local net = setmetatable({ [BOT] = self, [FIELDS] = fields }, NetworkedMeta)
	self.state.net = net
	if SERVER then
		for name, field in pairs(fields) do net[name] = field.default end
	end
end

-- The range a model's aim_yaw turns through, in degrees, or nil for a model without one.
local function AimYawRange(bot)
	local pose = bot:LookupPoseParameter("aim_yaw")
	if pose < 0 then return nil end
	local low, high = bot:GetPoseParameterRange(pose)
	return {
		low = low,
		high = high,
	}
end

--- Builds `self.state.cache`, what it reads of its model once: its eyes attachment, the range its
--- aim turns through, and the activities its jumps play. A class adds its own and calls it through.
---@return nil
-- Built again whenever its model changes (the server's Body:Update and a client's Draw compare
-- cache.model each tick), or by whoever changes a model.
function ENT:SetupCache()
	local eyes = self:LookupAttachment("eyes")
	self.state.cache = {
		-- the model it was built for
		model = self:GetModel(),
		-- its eyes attachment, or nil for a model without one
		eyes = eyes and eyes > 0 and eyes or nil,
		aimYaw = AimYawRange(self),
		-- the act it plays for each hold and jump phase, or false for none (GetJumpAct), found
		-- as each is first asked for
		jumpActs = {},
	}
end

--- Builds its cache again where its model has changed since the cache was built.
---@return nil
function ENT:RefreshCache()
	if self:GetModel() ~= self.state.cache.model then self:SetupCache() end
end
