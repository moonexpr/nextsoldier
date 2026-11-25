-- Which of a bot's components base_nextbot2 builds: its behaviour (the root in the engine's
-- Behavior), its locomotion (the path followed, scrambles, jumps), its body (CLuaNextBotBody:
-- hull, posture, animation, its head) and its vision (CLuaNextBotVision: what it sees and
-- hears). A class cuts what it does without (ENT.Cut = { vision = true }); the base builds each
-- cut component's stand-in, which answers what the others ask of it and does nothing (a bot cut
-- blind sees no one; a bot with no locomotion follows no path), and leaves the engine's own
-- in place of the native one.
--
-- Parts is the one parse of a class's cut: a kept set comes back only when every kept component
-- has what it needs (NEEDS) and the class has what it needs, else a refusal that says why.
local error, ipairs, pairs, setmetatable, tostring, type =
	error, ipairs, pairs, setmetatable, tostring, type
local concat = table.concat

module("nextsoldier.components")

BEHAVIOR, LOCOMOTION, BODY, VISION = "behavior", "locomotion", "body", "vision"

-- Every component, in the order a refusal lists them.
NAMES = { BEHAVIOR, LOCOMOTION, BODY, VISION }

local KNOWN = {}
for _, name in ipairs(NAMES) do KNOWN[name] = true end

-- What each component needs kept beside it. Locomotion needs a body: its paths are priced for
-- a hull that crouches where the mesh says (Host's PathClearance), and a ladder into a crouch
-- area crouches it; with no body to crouch, it would be routed where it cannot fit.
local NEEDS = {
	[LOCOMOTION] = { BODY },
}

local function Listed()
	return concat(NAMES, ", ")
end

-- A kept set, read-only: each component's name answers whether it is kept; any other key, or
-- any write, is an error (a misspelt name is a bug, never a component cut).
local function Frozen(kept)
	return setmetatable({}, {
		__index = function(_, name)
			if not KNOWN[name] then error("no component " .. tostring(name) .. " (" .. Listed() .. ")", 2) end
			return kept[name]
		end,
		__newindex = function() error("a bot's kept components do not change once built", 2) end,
		__metatable = false,
	})
end

-- The components kept, from cut (ENT.Cut: nil, or a table whose keys are components' names and
-- whose values are true to cut it, false to keep it) and needed (the class's list of names it
-- cannot run without): a read-only kept set, or nil and why it is refused.
function Parts(cut, needed)
	if cut ~= nil and type(cut) ~= "table" then
		return nil, "ENT.Cut is a " .. type(cut) .. ", not a table of components to cut"
	end
	local kept = {}
	for _, name in ipairs(NAMES) do kept[name] = true end
	for name, value in pairs(cut or {}) do
		if not KNOWN[name] then
			return nil, "ENT.Cut names " .. tostring(name) .. ", no component (" .. Listed() .. ")"
		end
		if type(value) ~= "boolean" then
			return nil, "ENT.Cut." .. name .. " is a " .. type(value) .. ", not true (cut) or false (kept)"
		end
		kept[name] = not value
	end
	for _, name in ipairs(NAMES) do
		if kept[name] then
			for _, need in ipairs(NEEDS[name] or {}) do
				if not kept[need] then return nil, name .. " needs " .. need .. ", which is cut" end
			end
		end
	end
	for _, need in ipairs(needed) do
		if not KNOWN[need] then
			return nil, "its class needs " .. tostring(need) .. ", no component (" .. Listed() .. ")"
		end
		if not kept[need] then return nil, "its class needs " .. need .. ", which is cut" end
	end
	return Frozen(kept)
end
