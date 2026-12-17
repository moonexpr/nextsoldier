-- A base_nextbot2 bot's components, and which implementation of each its base builds: its
-- behaviour (the root in the engine's Behavior), its locomotion (the path followed, scrambles),
-- its body (hull, posture, animation, its head) and its vision (what it sees and hears).
--
-- Each component but behaviour is an object the bot holds and asks through its interface
-- (INTERFACES): the methods the bot calls, and the only ones. No component calls another: each
-- asks the bot, which asks the other, so any implementation that answers the interface can stand
-- in any bot. A component has three kinds of implementation, each a spec { make = function(bot)
-- -> the object, needs = { names of the components it cannot run without } }:
--   native    the base's own (CLuaNextBotVision, CLuaNextBotBody, the Lua locomotion)
--   stand-in  what one turned off is built as (nextbot2.components.standins): answers every
--             method and does nothing
--   given     a class's own (ENT.NextBotOverrideComponents = { vision = { make = MyVision } })
-- Behaviour has none: it is the root the bot adopts, or not (off), and a class swaps it by name
-- (ENT.Behavior).
--
-- Parts is the one parse of what a class declares: a parts value comes back only when every
-- kept component's implementation has what it needs and the class has what it needs, else a
-- refusal that says why. What it makes is checked against its interface as it is made.
local error, ipairs, pairs, pcall, setmetatable, tostring, type =
	error, ipairs, pairs, pcall, setmetatable, tostring, type
local concat = table.concat

module("nextbot2.components")

BEHAVIOR, LOCOMOTION, BODY, VISION = "behavior", "locomotion", "body", "vision"

-- Every component, in the order a refusal lists them.
NAMES = { BEHAVIOR, LOCOMOTION, BODY, VISION }

-- What the bot asks of each component it holds: self.state.loco, self.body, self.vision.
INTERFACES = {
	[LOCOMOTION] = {
		-- each tick: the climb under way (Begin) stepped, else its path or its approach
		"Update",
		-- the climb under way, or nil; whether one may begin; one begun; none (dead)
		"Climb", "CanClimb", "Begin", "EndClimb",
		-- its intention's ways to move, each "unreachable", "reached", "obstacle" or "moving";
		-- a path planned only; the path it follows, or nil; its path planned again; whether
		-- it has come to a goal
		"Chase", "Follow", "Precise", "PlanFollow", "Path", "Repath", "Arrived",
		-- its pace; a hard landing it recovers from; standing still a while
		"Pace", "Land", "Hold",
	},
	[BODY] = {
		"Tick", "Reset", "IsCrouching", "SetCrouching",
	},
	[VISION] = {
		"Look", "Events", "Enemy", "Visible", "Recognized", "Estimate", "Stress",
		"Hurt", "Hear", "Reset",
		-- its attention: what its head is asked to look at, under a key; a key let go (its
		-- focus changing comes back among its Events)
		"Attend", "Unattend",
		-- its relations, which its looks read: toward an entity, toward a faction; the factions
		-- it is in, joined and left; how it regards another (a disposition and its priority)
		"SetRelation", "SetFactionRelation", "Join", "Leave", "Factions", "Disposition",
		-- how urgently it looks (once a think); the threat its orders keep to, ranked first
		"SetUrgency", "Pin",
	},
}

local KNOWN, MADE = {}, {}
for _, name in ipairs(NAMES) do KNOWN[name] = true end
for name in pairs(INTERFACES) do MADE[name] = true end

local function Listed()
	return concat(NAMES, ", ")
end

local function Frozen(fields, methods)
	return setmetatable({}, {
		__index = function(_, key)
			local method = methods[key]
			if method then return method end
			local value = fields[key]
			if value == nil then error("no field " .. tostring(key), 2) end
			return value
		end,
		__newindex = function() error("a bot's parts do not change once built", 2) end,
		__metatable = false,
	})
end

-- Whether object answers every method of name's interface: true, or nil and the first it lacks.
-- A native handle raises for a key it lacks, rather than answering nil: that is a lack too.
function Conforms(name, object)
	if object == nil then return nil, name .. " is nothing" end
	for _, method in ipairs(INTERFACES[name]) do
		local ok, value = pcall(function() return object[method] end)
		if not (ok and type(value) == "function") then return nil, name .. " has no " .. method end
	end
	return true
end

-- A list of components' names, from where: a copy, or nil and why not.
local function NamesFrom(list, where, owner)
	if type(list) ~= "table" then return nil, where .. " is a " .. type(list) .. ", not a list of components" end
	local names = {}
	for i, name in ipairs(list) do
		if not KNOWN[name] then return nil, where .. " names " .. tostring(name) .. ", no component (" .. Listed() .. ")" end
		if name == owner then return nil, where .. " names " .. owner .. " itself" end
		names[i] = name
	end
	return names
end

-- An implementation of name from spec ({ make, needs }), copied: or nil and why not.
local function Implementation(name, spec, where)
	if type(spec) ~= "table" then
		return nil, where .. " is a " .. type(spec) .. ", not { make = function(bot), needs = { ... } }"
	end
	if type(spec.make) ~= "function" then return nil, where .. ".make is not a function(bot)" end
	local needs, why = {}, nil
	if spec.needs ~= nil then
		needs, why = NamesFrom(spec.needs, where .. ".needs", name)
		if not needs then return nil, why end
	end
	return {
		make = spec.make,
		needs = needs,
	}
end

-- The features (ENT.NextBotFeatures: nil, or name -> true for one it has, false for one it has
-- not; one not named it has): name -> whether it has it, for every component, or nil and why not.
local function FeaturesFrom(features)
	local has = {}
	for _, name in ipairs(NAMES) do has[name] = true end
	if features == nil then return has end
	if type(features) ~= "table" then
		return nil, "ENT.NextBotFeatures is a " .. type(features) .. ", not a table of components"
	end
	for name, value in pairs(features) do
		if not KNOWN[name] then
			return nil, "ENT.NextBotFeatures names " .. tostring(name) .. ", no component (" .. Listed() .. ")"
		end
		if type(value) ~= "boolean" then
			return nil, "ENT.NextBotFeatures." .. name .. " is a " .. type(value) .. ", not true (on) or false (off)"
		end
		has[name] = value
	end
	return has
end

-- What a class gives (ENT.NextBotOverrideComponents: nil, or name -> spec): each implementation, or nil and why.
local function GivenFrom(given)
	if given == nil then return {} end
	if type(given) ~= "table" then return nil, "ENT.NextBotOverrideComponents is a " .. type(given) .. ", not a table of implementations" end
	local made = {}
	for name, spec in pairs(given) do
		if name == BEHAVIOR then return nil, "ENT.NextBotOverrideComponents cannot give behavior: name its root in ENT.Behavior" end
		if not MADE[name] then return nil, "ENT.NextBotOverrideComponents names " .. tostring(name) .. ", no component (" .. Listed() .. ")" end
		local implementation, why = Implementation(name, spec, "ENT.NextBotOverrideComponents." .. name)
		if not implementation then return nil, why end
		made[name] = implementation
	end
	return made
end

local PartsMethods = {}

-- Whether name is kept (not turned off).
function PartsMethods:Kept(name)
	if not KNOWN[name] then error("no component " .. tostring(name) .. " (" .. Listed() .. ")", 2) end
	return self.kept[name]
end

-- Name's object for bot, made by its implementation: an error where it does not answer its
-- interface (its implementation's fault, found at the spawn rather than at the first call).
function PartsMethods:Make(name, bot)
	local implementation = self.chosen[name]
	if not implementation then error("no implementation makes " .. tostring(name), 2) end
	local object = implementation.make(bot)
	local ok, why = Conforms(name, object)
	if not ok then error(why, 2) end
	return object
end

-- What a bot is built of, from declared:
--   features ENT.NextBotFeatures
--   given    ENT.NextBotOverrideComponents
--   needed   the class's list of components it cannot run without (NeededComponents)
--   native   the base's implementations, by name
--   standin  the stand-ins, by name
-- The parts (Kept, Make), or nil and why they are refused.
function Parts(declared)
	local kept, why = FeaturesFrom(declared.features)
	if not kept then return nil, why end
	local given
	given, why = GivenFrom(declared.given)
	if not given then return nil, why end
	local chosen = {}
	for _, name in ipairs(NAMES) do
		if given[name] and not kept[name] then
			return nil, name .. " is both off (ENT.NextBotFeatures) and given (ENT.NextBotOverrideComponents)"
		end
		if MADE[name] and given[name] then
			chosen[name] = given[name]
		elseif MADE[name] then
			-- the base's own: malformed, it is our bug, raised, never a class's refusal
			local own = kept[name] and "native" or "standin"
			local implementation, wrong = Implementation(name, declared[own][name], own .. "." .. name)
			if not implementation then error(wrong, 2) end
			chosen[name] = implementation
		end
	end
	for _, name in ipairs(NAMES) do
		local implementation = chosen[name]
		if kept[name] and implementation then
			for _, need in ipairs(implementation.needs) do
				if not kept[need] then return nil, name .. " needs " .. need .. ", which is off" end
			end
		end
	end
	local needed
	needed, why = NamesFrom(declared.needed, "its class's NeededComponents")
	if not needed then return nil, why end
	for _, need in ipairs(needed) do
		if not kept[need] then return nil, "its class needs " .. need .. ", which is off" end
	end
	return Frozen({
		kept = kept,
		chosen = chosen,
	}, PartsMethods)
end
