-- action_registry: the actions a NextBot's engine runs, registered by name as player_manager
-- registers player classes and drive its methods. A class is a table of hooks (OnStart,
-- Update, InitialContainedAction, OnInjured, ShouldHurry, ...), registered once with the name
-- the engine's stack shows and the class it derives from; an entity names the ones it runs
-- (base_nextbot2's ENT.Behavior) and gets an instance of each.
--
-- The registry keeps the metatable formalism and does its wiring: a class is its instances'
-- metatable (its __index itself), reads through to its base, takes its base's metamethods it
-- does not define (__tostring, __eq, ...), and knows its name (name, ThisClass). What the
-- results and answers are (Continue, ChangeTo, ...) is the root class's, Action, which
-- nextbot2.behavior.action registers.
--
-- A class answers a responder by a hook of its own or one it reads through to from a class in the
-- family (the one declaring it, or one deriving from it): a hook above the family, which knows
-- nothing of its state, is no answer. A family's base with no hook of its own makes each class of
-- it answer for itself, and is abstract until it answers: making one is refused, and Check() and
-- Unanswered() leave it out, as no soldier runs it. An action that exists answers its families:
-- New (and the root's New, which nextbot2.behavior.action gives every class) checks a class
-- the first time it is made after any registration or declaration, and NextSoldier's sh_init.lua
-- checks every class once its files are loaded.
--
-- Classes need not be registered in any order, as entities and drive methods need not: a
-- class whose base is not registered yet waits for it, a coroutine resumed as the base is
-- registered, and is registered then (its hooks may be defined on the table Register returns
-- meanwhile; Get and New refuse it until then). A name registered again (a live reload) is
-- refilled in place, so the classes deriving from it read the new one. A name is its file's: one
-- registered again from another file, or from another base, is refused, as two classes claiming
-- one name are (refilled, the second would take the first's place under every entity naming
-- it). A file registering through a helper names itself as owner (Register's fourth argument).
--
-- Loaded with require("action_registry"); a global, as player_manager is.
local error, ipairs, next, pairs = error, ipairs, next, pairs
local getinfo = debug.getinfo
local rawget, setmetatable, tostring, type = rawget, setmetatable, tostring, type
local coroutine = coroutine
local concat, sort = table.concat, table.sort
module ("action_registry")

--- The name of the class every action derives from but itself. NextBot2 registers it
--- (`nextbot2.behavior.action`), and it carries the results and answers (`Continue`, `ChangeTo`, ...).
ROOT = "Action"

-- By name: the class, what it derives from, and whether it is registered; by a base's name, the
-- coroutines of the classes waiting for it.
local Type, Base, Registered, Waiting = {}, {}, {}, {}
-- By name: the file that registered it.
local Owner = {}
-- By a family's name, by the file declaring them: the set of events its classes answer.
local Declared = {}
-- By name: true once the class is found to answer its families' responders; emptied by any
-- registration or declaration, which may change the answer.
local Answering = {}

-- The metamethods a class takes from its base when it has none of its own: all but its
-- __index, which is itself.
local function Inherit (class, base)
	for key, value in pairs (base) do
		if type (key) == "string" and key:sub (1, 2) == "__" and key ~= "__index" and rawget (class, key) == nil then
			class [key] = value
		end
	end
end

-- Its base's: the base's metamethods, read through to it; then registered, and whatever was
-- waiting for it resumed.
local function Wire (name, class, base)
	local parent = base ~= nil and Type [base] or nil
	-- the root keeps the metatable it was given (nextbot2.behavior.action's: the chart's Action)
	-- its base is its metatable, as core.class's Extend makes one (its __index is itself), so
	-- core.class.IsA sees a class's lineage
	if parent then
		Inherit (class, parent)
		setmetatable (class, parent)
	end
	Registered [name] = true
	local waiting = Waiting [name]
	Waiting [name] = nil
	for _, waiter in ipairs (waiting or {}) do coroutine.resume (waiter) end
end

--- Registers a class under a name, deriving from the class named as its base. The class becomes its
--- instances' metatable, reads through to its base, takes the base's metamethods it does not define
--- (`__tostring`, `__eq`, ...), and is given `name` (unless it has one) and `ThisClass`, both the
--- name registered. Registering a name again, as a live reload does, refills the table the name
--- already keeps, so the classes deriving from it and the bots running it read the new hooks. A class
--- whose base is not registered yet waits for it: hooks may be defined on the table returned, but
--- `Get` and `New` refuse the name until the base arrives. It raises an error where the name is no
--- string or empty, the class is no table, the class would derive from itself, the name is another
--- file's, or the name is registered already with another base.
---@param name string The class's name, which the engine's stack shows.
---@param class table The class's hooks. It may be empty, the hooks then defined on what is returned.
---@param base string? The name of the class it derives from, `ROOT` where it is nil.
---@param owner string? The file the name belongs to, the calling file where it is nil. A helper that
--- registers for other files passes its caller's file.
---@return table class The one table the name keeps, which differs from `class` on a reload.
function Register (name, class, base, owner)
	if type (name) ~= "string" or name == "" then error ("action_registry.Register: a name is a string", 2) end
	owner = owner or getinfo (2, "S").short_src
	if type (class) ~= "table" then error ("action_registry.Register: " .. name .. "'s class is a table", 2) end
	if base == nil and name ~= ROOT then base = ROOT end
	if base == name then error ("action_registry.Register: " .. name .. " derives from itself", 2) end
	-- the table the name already has (the class before a reload) is refilled
	local target = Type [name]
	if target and Owner [name] ~= owner then
		error ("action_registry.Register: " .. name .. " is " .. tostring (Owner [name]) .. "'s, not "
			.. owner .. "'s", 2)
	end
	if target and Base [name] ~= base then
		error ("action_registry.Register: " .. name .. " is registered already, deriving from "
			.. tostring (Base [name]) .. ", not " .. tostring (base), 2)
	end
	Owner [name] = owner
	if target and target ~= class then
		for key in pairs (target) do target [key] = nil end
		for key, value in pairs (class) do target [key] = value end
	else
		target = class
	end
	target.__index = target
	if rawget (target, "name") == nil then target.name = name end
	target.ThisClass = name
	Type [name], Base [name] = target, base
	Answering = {}
	if base == nil or Registered [base] then
		Wire (name, target, base)
	else
		-- registered as its base is
		Registered [name] = nil
		local waiter = coroutine.create (function ()
			coroutine.yield ()
			if Type [name] == target and Base [name] == base then Wire (name, target, base) end
		end)
		coroutine.resume (waiter)
		Waiting [base] = Waiting [base] or {}
		Waiting [base] [#Waiting [base] + 1] = waiter
	end
	return target
end

--- The classes waiting for a base that is not registered yet. It is empty when everything is wired,
--- and tells why `New` fails with "no action" for a name that was registered.
---@return table pending Each waiting class's name to the name of its base.
function Pending ()
	local pending = {}
	for name, base in next, Base do
		if not Registered [name] then pending [name] = base end
	end
	return pending
end

--- The class registered under a name. A name not registered, or one still waiting for its base, is
--- refused with an error.
---@param name string The class's name.
---@return table class The class.
function Get (name)
	if not Registered [name] then error ("action_registry: no action " .. tostring (name), 2) end
	return Type [name]
end

-- A responder's name: an event's, or a contextual query's, as NextBot names them.
local RESPONDER = { "^On%u", "^Should%u", "^Select%u" }

local function IsResponder (name)
	if type (name) ~= "string" then return false end
	for _, pattern in ipairs (RESPONDER) do
		if name:find (pattern) then return true end
	end
	return false
end

--- Declares the events and queries that a class, and every class deriving from it, must answer,
--- beyond those any action may answer. Each file's declaration for a family replaces that file's
--- last one and adds to other files'; declaring `{}` takes a file's declaration back. It raises an
--- error where the name is no string or empty, the events are no table, or a name among them is
--- shaped as neither an event nor a query.
---@param name string The family's base class.
---@param events table The hooks' names, each an event's (`On...`) or a query's (`Should...`,
--- `Select...`).
---@param owner string? The file declaring them, the calling file where it is nil.
---@return nil
function Responders (name, events, owner)
	if type (name) ~= "string" or name == "" then error ("action_registry.Responders: a name is a string", 2) end
	if type (events) ~= "table" then
		error ("action_registry.Responders: " .. name .. "'s responders are a list of events", 2)
	end
	owner = owner or getinfo (2, "S").short_src
	local set
	for _, event in ipairs (events) do
		if not IsResponder (event) then
			error ("action_registry.Responders: " .. name .. "'s " .. tostring (event)
				.. " is not an event (On...) or a query (Should..., Select...)", 2)
		end
		set = set or {}
		set [event] = true
	end
	Declared [name] = Declared [name] or {}
	Declared [name] [owner] = set
	Answering = {}
end

-- Whether name answers event by a hook of its own or of a class between it and family.
local function AnsweredWithin (name, family, event)
	local at = name
	while true do
		if type (rawget (Type [at], event)) == "function" then return true end
		if at == family then return false end
		at = Base [at]
	end
end

-- The responders a registered class leaves unanswered, sorted, each with the family requiring it;
-- abstract, those of the family it is the base of left out.
local function Missing (name, abstract)
	local missing, family = {}, {}
	local at = name
	while at do
		for _, set in next, (not (abstract and at == name) and Declared [at]) or {} do
			for event in next, set do
				if not family [event] and not AnsweredWithin (name, at, event) then
					missing [#missing + 1] = event
					family [event] = at
				end
			end
		end
		at = Base [at]
	end
	sort (missing)
	return missing, family
end

-- "Duck does not answer OnA, OnB (Crouch's)", its events grouped by the family requiring them.
local function Describe (name, missing, family)
	local families, byFamily = {}, {}
	for _, event in ipairs (missing) do
		local of = family [event]
		if not byFamily [of] then
			byFamily [of] = {}
			families [#families + 1] = of
		end
		byFamily [of] [#byFamily [of] + 1] = event
	end
	local parts = {}
	for i, of in ipairs (families) do parts [i] = concat (byFamily [of], ", ") .. " (" .. of .. "'s)" end
	return name .. " does not answer " .. concat (parts, "; ")
end

--- The registered classes that leave one of their families' responders unanswered, as data: the
--- same finding as `Check ()`. A family's abstract base is left out.
---@return table unanswered Each such class's name to a sorted list of the hooks it leaves
--- unanswered. It is empty where every class answers.
function Unanswered ()
	local unanswered = {}
	for name in next, Registered do
		local missing = Missing (name, true)
		if #missing > 0 then unanswered [name] = missing end
	end
	return unanswered
end

--- Checks that classes answer their families' responders. Given a name, it checks that class, and
--- raises an error where it is not registered or leaves a responder unanswered, naming each hook and
--- the family requiring it. Given none, it checks every registered class but a family's abstract
--- base, and raises one error listing every class that falls short.
---@param name string? The class to check, or nil for every class.
---@return table? class The class checked, or nil where every class was.
function Check (name)
	if name == nil then
		local refused = {}
		for each in next, Registered do
			local missing, family = Missing (each, true)
			if #missing > 0 then refused [#refused + 1] = Describe (each, missing, family) end
		end
		if #refused > 0 then
			sort (refused)
			error ("action_registry: " .. concat (refused, "\n"), 2)
		end
		return
	end
	if not Registered [name] then error ("action_registry: no action " .. tostring (name), 2) end
	if not Answering [name] then
		local missing, family = Missing (name)
		if #missing > 0 then error ("action_registry: " .. Describe (name, missing, family), 2) end
		Answering [name] = true
	end
	return Type [name]
end

--- Makes an instance of a registered class, its fields the instance itself. It does not call the
--- class's `Init`, which the class's own `Class:New (fields)` does. A name not registered, or a class
--- leaving a responder unanswered, is refused with an error.
---@param name string The class's name.
---@param fields table? The instance, whose metatable becomes the class.
---@return table instance The instance.
function New (name, fields)
	if not Registered [name] then error ("action_registry: no action " .. tostring (name), 2) end
	if not Answering [name] then Check (name) end
	return setmetatable (fields or {}, Type [name])
end

--- Whether a class is registered under a name.
---@param name string The class's name.
---@return boolean registered True where one is, and false for one still waiting for its base.
function Exists (name) return Registered [name] == true end
--- The name of the class a class derives from, as `Register` was given it. A class still waiting
--- for its base, which `Exists` calls not registered, has its base's name already.
---@param name string The class's name.
---@return string? base The base's name, or nil for the root or a name `Register` was never given.
function BaseOf (name) return Base [name] end

--- Every registered class.
---@return table classes A new table of each class's name to the class.
function GetAll ()
	local all = {}
	for name in next, Registered do all [name] = Type [name] end
	return all
end
