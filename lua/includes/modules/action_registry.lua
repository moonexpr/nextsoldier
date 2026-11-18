-- action_registry: the actions a NextBot's engine runs, registered by name as player_manager
-- registers player classes and drive its methods. A class is a table of hooks (OnStart,
-- Update, InitialContainedAction, OnInjured, ShouldHurry, ...), registered once with the name
-- the engine's stack shows and the class it derives from; an entity names the ones it runs
-- (base_nextbot2's ENT.Behavior and ENT.Legs) and gets an instance of each.
--
-- The registry keeps the metatable formalism and does its wiring: a class is its instances'
-- metatable (its __index itself), reads through to its base, takes its base's metamethods it
-- does not define (__tostring, __eq, ...), and knows its name (name, ThisClass). What the
-- results and answers are (Continue, ChangeTo, ...) is the root class's, Action, which
-- nextsoldier.behavior.action registers.
--
--   Register(name, class, base)  class derives from base (by name: Action, unless it is
--                                Action). Returns the class: the one table the name keeps,
--                                so register first, then define its hooks on what it returns
--   Get(name)                    the class, or an error naming the unknown name
--   New(name[, fields])          an instance: fields, read through the class
--   Exists(name), GetAll()       whether one is registered; name -> class, a copy
--   BaseOf(name)                 the name its class derives from, or nil
--
-- Classes need not be registered in any order, as entities and drive methods need not: a base
-- named before it is registered is kept as an empty table its registration fills in place.
-- A name registered again (a live reload) is refilled in place too, so the classes deriving
-- from it read the new one. A base's metamethods are taken as a class is registered.
--
-- Loaded with require("action_registry"); a global, as player_manager is.
local error, next, pairs, rawget, setmetatable, tostring, type = error, next, pairs, rawget, setmetatable, tostring,
	type
module ("action_registry")

-- Every action derives from this one unless it is it.
ROOT = "Action"

-- By name: the class (or the placeholder a derived class named), what it derives from, and
-- whether it is registered.
local Type, Base, Registered = {}, {}, {}

-- The metamethods a class takes from its base when it has none of its own: all but its
-- __index, which is itself.
local function Inherit (class, base)
	for key, value in pairs (base) do
		if type (key) == "string" and key:sub (1, 2) == "__" and key ~= "__index" and rawget (class, key) == nil then
			class [key] = value
		end
	end
end

function Register (name, class, base)
	if type (name) ~= "string" or name == "" then error ("action_registry.Register: a name is a string", 2) end
	if type (class) ~= "table" then error ("action_registry.Register: " .. name .. "'s class is a table", 2) end
	if base == nil and name ~= ROOT then base = ROOT end
	if base == name then error ("action_registry.Register: " .. name .. " derives from itself", 2) end
	local parent = nil
	if base ~= nil then
		parent = Type [base]
		if not parent then
			parent = {}
			Type [base] = parent
		end
		Inherit (class, parent)
	end
	-- the table the name already has (a placeholder, or the class before a reload) is refilled
	local target = Type [name]
	if target and target ~= class then
		for key in pairs (target) do target [key] = nil end
		for key, value in pairs (class) do target [key] = value end
	else
		target = class
	end
	target.__index = target
	if rawget (target, "name") == nil then target.name = name end
	target.ThisClass = name
	setmetatable (target, parent and { __index = parent } or nil)
	Type [name], Base [name], Registered [name] = target, base, true
	return target
end

function Get (name)
	if not Registered [name] then error ("action_registry: no action " .. tostring (name), 2) end
	return Type [name]
end

function New (name, fields)
	if not Registered [name] then error ("action_registry: no action " .. tostring (name), 2) end
	return setmetatable (fields or {}, Type [name])
end

function Exists (name) return Registered [name] == true end
function BaseOf (name) return Base [name] end

function GetAll ()
	local all = {}
	for name in next, Registered do all [name] = Type [name] end
	return all
end
