-- A base_nextbot2 NPC's components, and which implementation of each its base builds: its
-- behaviour (the root in the engine's Behavior), its locomotion (the path followed, scrambles),
-- its body (hull, posture, animation, its head) and its vision (what it sees and hears).
--
-- Each component but behaviour is an object the NPC holds and asks through its interface
-- (INTERFACES): the methods the NPC calls, and the only ones. No component calls another: each
-- asks the NPC, which asks the other, so any implementation that answers the interface can stand
-- in any NPC. The native implementations are CLuaNextBotVision, CLuaNextBotBody and the Lua
-- locomotion.
--
-- Parts is the one parse of what a class declares: a parts value comes back only when every
-- kept component's implementation has what it needs and the class has what it needs, else a
-- refusal that says why. What it makes is checked against its interface as it is made.
local error, ipairs, pairs, pcall, setmetatable, tostring, type =
error, ipairs, pairs, pcall, setmetatable, tostring, type
local concat = table.concat

module ("nextbot2.components")

--- A component's name, as `ENT.NextBotFeatures` keys it and a refusal names it.
BEHAVIOR, LOCOMOTION, BODY, VISION = "behavior", "locomotion", "body", "vision"

--- Every component's name, in the order a refusal lists them.
---@type string[]
NAMES = { BEHAVIOR, LOCOMOTION, BODY, VISION }

--- By component, the methods the NPC asks of the object it holds (`self.state.loco`, `self.body`,
--- `self.vision`), and the only ones. Behaviour has no object, so it has no entry.
---@type table<string, string[]>
INTERFACES =
{
	[LOCOMOTION] =
	{
		-- each tick: the climb under way (Begin) stepped, else its path or its approach
		"Update",
		-- the climb under way, or nil; whether one may begin; one begun; none (dead)
		"Climb", "CanClimb", "Begin", "EndClimb",
		-- its intention's ways to move, each "unreachable", "reached", "obstacle" or "moving";
		-- a path planned only; the path it follows, or nil; its path planned again; whether
		-- it has come to a goal
		"Chase", "Follow", "Precise", "PlanFollow", "Path", "Repath", "Arrived",
		-- its pace; a hard landing it recovers from; standing still a while
		"Pace", "Land", "Hold"
	},
	[BODY] =
	{
		"Tick", "Reset", "IsCrouching", "SetCrouching"
	},
	[VISION] =
	{
		"Look", "Events", "Enemy", "Visible", "Recognized", "Estimate", "Stress",
		"Hurt", "Hear", "Reset",
		-- its attention: what its head is asked to look at, under a key; a key let go (its
		-- focus changing comes back among its Events)
		"Attend", "Unattend",
		-- its relations, which its looks read: toward an entity, toward a faction; the factions
		-- it is in, joined and left; how it regards another (a disposition and its priority)
		"SetRelation", "SetFactionRelation", "Join", "Leave", "Factions", "Disposition",
		-- how urgently it looks (once a think); the threat its orders keep to, ranked first
		"SetUrgency", "Pin"
	}
}

local KNOWN, MADE = {}, {}
for _, name in ipairs (NAMES) do KNOWN [name] = true end
for name in pairs (INTERFACES) do MADE [name] = true end

local function Listed ()
	return concat (NAMES, ", ")
end

local function Frozen (fields, methods)
	return setmetatable ({},
		{
			__index = function (_, key)
				local method = methods [key]
				if method then return method end
				local value = fields [key]
				if value == nil then error ("no field " .. tostring (key), 2) end
				return value
			end,
			__newindex = function () error ("a bot's parts do not change once built", 2) end,
			__metatable = false
		}
	)
end

-- A native handle raises for a key it lacks, rather than answering nil: that is a lack too.
--- Whether an object answers every method of a component's interface.
---@param name string The component, one of `LOCOMOTION`, `BODY` and `VISION`.
---@param object any The object.
---@return boolean? conforms True where it answers every method, else nil.
---@return string? why Where it does not, the first method it lacks, or that the object is nothing
--- where it is nil.
function Conforms (name, object)
	if object == nil then return nil, name .. " is nothing" end
	for _, method in ipairs (INTERFACES [name]) do
		local ok, value = pcall (function () return object [method] end)
		if not (ok and type (value) == "function") then return nil, name .. " has no " .. method end
	end
	return true
end

-- A list of components' names, from where: a copy, or nil and why not.
local function NamesFrom (list, where, owner)
	if type (list) ~= "table" then return nil, where .. " is a " .. type (list) .. ", not a list of components" end
	local names = {}
	for i, name in ipairs (list) do
		if not KNOWN [name] then return nil, where .. " names " .. tostring (name) .. ", no component (" .. Listed () .. ")" end
		if name == owner then return nil, where .. " names " .. owner .. " itself" end
		names [i] = name
	end
	return names
end

-- An implementation of name from spec ({ make, needs }), copied: or nil and why not.
local function Implementation (name, spec, where)
	if type (spec) ~= "table" then
		return nil, where .. " is a " .. type (spec) .. ", not { make = function(bot), needs = { ... } }"
	end
	if type (spec.make) ~= "function" then return nil, where .. ".make is not a function(bot)" end
	local needs, why = {}, nil
	if spec.needs ~= nil then
		needs, why = NamesFrom (spec.needs, where .. ".needs", name)
		if not needs then return nil, why end
	end
	return
	{
		make = spec.make,
		needs = needs
	}
end

-- The features (ENT.NextBotFeatures: nil, or name -> true for one it has, false for one it has
-- not; one not named it has): name -> whether it has it, for every component, or nil and why not.
local function FeaturesFrom (features)
	local has = {}
	for _, name in ipairs (NAMES) do has [name] = true end
	if features == nil then return has end
	if type (features) ~= "table" then
		return nil, "ENT.NextBotFeatures is a " .. type (features) .. ", not a table of components"
	end
	for name, value in pairs (features) do
		if not KNOWN [name] then
			return nil, "ENT.NextBotFeatures names " .. tostring (name) .. ", no component (" .. Listed () .. ")"
		end
		if type (value) ~= "boolean" then
			return nil, "ENT.NextBotFeatures." .. name .. " is a " .. type (value) .. ", not true (on) or false (off)"
		end
		has [name] = value
	end
	return has
end

-- What a class gives (ENT.NextBotOverrideComponents: nil, or name -> spec): each implementation, or nil and why.
local function GivenFrom (given)
	if given == nil then return {} end
	if type (given) ~= "table" then
		return nil, "ENT.NextBotOverrideComponents is a " .. type (given) .. ", not a table of implementations"
	end
	local made = {}
	for name, spec in pairs (given) do
		if name == BEHAVIOR then
			return nil, "ENT.NextBotOverrideComponents cannot give behavior: name its root in ENT.Behavior"
		end
		if not MADE [name] then
			local why = "ENT.NextBotOverrideComponents names " .. tostring (name)
			return nil, why .. ", no component (" .. Listed () .. ")"
		end
		local implementation, why = Implementation (name, spec, "ENT.NextBotOverrideComponents." .. name)
		if not implementation then return nil, why end
		made [name] = implementation
	end
	return made
end

--- What an NPC is built of, as `Parts` works it out: which components it keeps, and the
--- implementation that makes each.
---@class nextbot2.components.BotParts
local PartsMethods = {}

--- Whether a component is kept, not turned off. A name that is no component is an error.
---@param name string The component, one of `NAMES`.
---@return boolean kept True where the NPC has it.
function PartsMethods:Kept (name)
	if not KNOWN [name] then error ("no component " .. tostring (name) .. " (" .. Listed () .. ")", 2) end
	return self.kept [name]
end

--- Makes a component's object for an NPC by its implementation. An object that does not answer its
--- interface is an error, the implementation's fault, found as the NPC spawns rather than at the
--- first call.
---@param name string The component, one of `LOCOMOTION`, `BODY` and `VISION`.
---@param bot NextBot The NPC.
---@return table object The component's object.
function PartsMethods:Make (name, bot)
	local implementation = self.chosen [name]
	if not implementation then error ("no implementation makes " .. tostring (name), 2) end
	local object = implementation.make (bot)
	local ok, why = Conforms (name, object)
	if not ok then error (why, 2) end
	return object
end

--- Works out what an NPC is built of from what its class declares. The parts come back only where every
--- kept component's implementation has the components it needs and the class has the ones it needs;
--- else they are refused, with why. A malformed native or stand-in implementation is the base's bug
--- and an error.
---@param declared table `{ features, given, needed, native, standin }`: `features` is
--- `ENT.NextBotFeatures`, `given` is `ENT.NextBotOverrideComponents`, `needed` is the list of
--- components the class cannot run without (`ENT:NeededComponents`), and `native` and `standin` are
--- the base's implementations and the stand-ins, by component.
---@return nextbot2.components.BotParts? parts The parts, or nil where they are refused.
---@return string? why Why they are refused.
function Parts (declared)
	local kept, why = FeaturesFrom (declared.features)
	if not kept then return nil, why end
	local given
	given, why = GivenFrom (declared.given)
	if not given then return nil, why end
	local chosen = {}
	for _, name in ipairs (NAMES) do
		if given [name] and not kept [name] then
			return nil, name .. " is both off (ENT.NextBotFeatures) and given (ENT.NextBotOverrideComponents)"
		end
		if MADE [name] and given [name] then
			chosen [name] = given [name]
		elseif MADE [name] then
			-- the base's own: malformed, it is our bug, raised, never a class's refusal
			local own = kept [name] and "native" or "standin"
			local implementation, wrong = Implementation (name, declared [own] [name], own .. "." .. name)
			if not implementation then error (wrong, 2) end
			chosen [name] = implementation
		end
	end
	for _, name in ipairs (NAMES) do
		local implementation = chosen [name]
		if kept [name] and implementation then
			for _, need in ipairs (implementation.needs) do
				if not kept [need] then return nil, name .. " needs " .. need .. ", which is off" end
			end
		end
	end
	local needed
	needed, why = NamesFrom (declared.needed, "its class's NeededComponents")
	if not needed then return nil, why end
	for _, need in ipairs (needed) do
		if not kept [need] then return nil, "its class needs " .. need .. ", which is off" end
	end
	return Frozen (
		{
			kept = kept,
			chosen = chosen
		}, PartsMethods)
end
