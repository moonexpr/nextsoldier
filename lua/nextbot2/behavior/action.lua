-- An action the engine runs (addons/nextsoldier/native's Action<CLuaNextBot>): a class of
-- hooks, which the engine calls with the action, then the soldier and what the hook
-- is told. OnStart, Update, OnSuspend and OnResume answer a result, an event's hook
-- (OnInjured) a Try result, a query's (ShouldHurry) an answer. NextBotBehavior.h's.
--
-- Its root class derives from foundation's generator.state_chart Action, the engine's Lua
-- twin: what the engine runs on a server, generator.state_chart's Behavior runs where there
-- is no engine (the tests), the same classes either way. Its results are that Action's.
local error, ipairs, pairs, pcall, setmetatable, tostring, type = error, ipairs, pairs, pcall, setmetatable, tostring, type
local StateChart = generator.state_chart
local concat, sort = table.concat, table.sort
local getinfo = debug.getinfo
local globals = _G
local Registry = action_registry
-- read when asked: the binary publishes it after this file loads
local function Engine () return nextbot2.engine end
module ("nextbot2.behavior.action")

--- The kinds of result a hook returns, as numbers: continue, change to, suspend for, done and
--- sustain. An action makes one with its methods (`self:Continue ()`), which read better than the
--- numbers.
CONTINUE, CHANGE_TO, SUSPEND_FOR, DONE, SUSTAIN = 0, 1, 2, 3, 4
--- The priorities of a Try result, lowest first. When several actions answer one event, the higher
--- priority wins.
RESULT_TRY, RESULT_IMPORTANT, RESULT_CRITICAL = 1, 2, 3
--- A query's answers: no, yes, and no answer, which is the same as returning nothing.
ANSWER_NO, ANSWER_YES, ANSWER_UNDEFINED = 0, 1, 2

--- The root class every action derives from, registered as `action_registry.ROOT`. It carries the
--- results, the Try results and the answers of foundation's `generator.state_chart` `Action`, and
--- the methods below.
---@class nextbot2.behavior.action.Action
local Base = setmetatable ({}, StateChart.Action)
Base.__index = Base

--- The hooks every action inherits without its class defining them: `OnStart`, `Update`, `OnEnd`,
--- `OnSuspend`, `OnResume` and `InitialContainedAction`. The engine is told these defaults, so a
--- class that defines no `Update` of its own costs no call into Lua on each of the engine's updates.
---@type table
-- engine.SetDefaultHooks tells the engine; the defaults are the Lua twin's.
INHERITED_HOOKS = { "OnStart", "Update", "OnEnd", "OnSuspend", "OnResume", "InitialContainedAction" }
do
	local engine = Engine ()
	if engine and engine.SetDefaultHooks then
		local defaults = {}
		for _, name in ipairs (INHERITED_HOOKS) do defaults [name] = StateChart.Action [name] end
		engine.SetDefaultHooks (defaults)
	end
end

-- Classes by name: each one Action has looked up, and where the registry is not loaded every one
-- Extend made. The registry refills a class in place and never lets one go, so a class kept here
-- is always the one its name has.
local Classes = {}

--- Makes a class of action and registers it in `action_registry` by its name, so a name is one class
--- wherever it is asked for. The class belongs to the file that called `Extend`, and that file loaded
--- again refills the same class in place, so live actors take the new hooks. A name already registered
--- from another file, or with another base, is refused with an error.
---@param name string The class's name, which the engine's stack and the debug layer show. One name
--- is one class, server-wide.
---@param base string? The name of the class it derives from, the root `"Action"` where it is nil.
---@return nextbot2.behavior.action.Action class The class, on which its hooks are defined.
-- Where the registry is not loaded (a test of this file alone), the class is kept here instead.
function Extend (name, base)
	-- the name is its caller's file's, not this one's (action_registry refuses a name two files claim)
	if Registry then return Registry.Register (name, {}, base, getinfo (2, "S").short_src) end
	local class = setmetatable ({ name = name }, base and Classes [base] or Base)
	class.__index = class
	Classes [name] = class
	return class
end

-- The global Action is this module, and calling it finds or makes a class by name:
--   Action ("GuardPatrol")               the class registered by that name; none is the caller's error
--   Action ("GuardPatrol", "NextBot2")   a new class of that name deriving from NextBot2's: Extend,
--                                        with its base always named ("Action" is the root)
-- A name once found costs one table read, so it may be called wherever a class is wanted.
local function FindOrExtend (_, name, derived)
	if derived ~= nil then
		if Registry then return Registry.Register (name, {}, derived, getinfo (2, "S").short_src) end
		return Extend (name, derived)
	end
	local class = Classes [name]
	if class then return class end
	if not (Registry and Registry.Exists (name)) then error ("Action: no action " .. tostring (name), 2) end
	class = Registry.Get (name)
	Classes [name] = class
	return class
end
setmetatable (_M, { __call = FindOrExtend })
globals.Action = _M

--- Makes an instance of the class, calling its `Init` with what it is given. A registered class that
--- leaves one of its families' responders unanswered (`action_registry.Responders`) is refused with
--- an error as it is made, rather than when an event finds it with no answer.
---@param ... any What the class's `Init` takes: by default, a table of fields.
---@return nextbot2.behavior.action.Action action The instance.
-- The chart's New calls Init.
function Base:New (...)
	if Registry and self.ThisClass then Registry.Check (self.ThisClass) end
	return StateChart.Action.New (self, ...)
end

--- Copies a table of fields into the instance, as its own. A class may define its own `Init` to do
--- more.
---@param fields table? The instance's fields. Anything but a table is ignored.
---@return nil
function Base:Init (fields)
	if type (fields) == "table" then
		for key, value in pairs (fields) do self [key] = value end
	end
end

--- Makes a monitor: an action that holds a state and contains one child action, chosen from that
--- state. Its instances are made with `Class:New (state)`, which keeps the state as `self.state`, and
--- its own `Update` is where it changes what it contains when the state changes. A monitor class is
--- not registered in `action_registry`, and one that something must find by name is registered with
--- `action_registry.Register (name, class)`.
---@param name string The class's name.
---@param contains function `contains (state)`, which returns the action it contains.
---@return nextbot2.behavior.action.Action class The class.
-- TF2's CTFBot*Monitor. Monitors go unregistered because a mode makes them by the side, and sides
-- share names across doctrines.
function Monitor (name, contains)
	local class = Base:Extend (name)
	function class:Init (state) self.state = state end
	function class:InitialContainedAction () return contains (self.state) end
	return class
end

--- Makes a monitor, as `Monitor` does, whose class has its `passthrough` field set to true. The debug
--- layer reads that field to leave the monitor out of its display.
---@param name string The class's name.
---@param contains function `contains (state)`, which returns the action it contains.
---@return nextbot2.behavior.action.Action class The class.
function Passthrough (name, contains)
	local class = Monitor (name, contains)
	class.passthrough = true
	return class
end

--- The registered actions as one value, for code that is handed the set of behaviours an actor may run.
---@class nextbot2.behavior.action.Registered
-- What a mode's compiled behaviours were, now action_registry's own; wartactics.scenarios' Compile
-- asks Has of it.
local REGISTERED = {}
--- The class registered under a name. An unknown name is refused with an error.
---@param name string The class's name.
---@return nextbot2.behavior.action.Action class The class.
function REGISTERED:Get (name) return Registry.Get (name) end
--- Whether a class is registered under a name.
---@param name string The class's name.
---@return boolean registered True where one is.
function REGISTERED:Has (name) return Registry.Exists (name) end
--- The names of every registered class.
---@return table names The names, sorted.
function REGISTERED:Names ()
	local names = {}
	for name in pairs (Registry.GetAll ()) do names [#names + 1] = name end
	sort (names)
	return names
end

--- The registered actions as one value, over `action_registry`.
---@return nextbot2.behavior.action.Registered registered The registered actions.
function Registered () return REGISTERED end

--- The events a main tree's action sends its actor's legs, in this order: to hold them still, and to
--- let them go. Every action of the legs' family answers both.
-- L4D2's SurvivorLegsWait: a main tree's action that moves or holds the body itself (a taunt,
-- tending a building, the flag) holds the legs beside it for its duration, so they do not walk
-- it away (L4D2's DispatchEnemy, whose legs walked off mid-rescue, is why). OnStart calls
-- HoldLegs, OnEnd ReleaseLegs; both are the responders of the legs' family, Legs
-- (action_registry.Responders), so every legs action answers them: LEGS_HOLD by suspending for a
-- LegsWait, which counts its holders and is done once the last lets go
-- (nextsoldier.behavior.gib_behaviors). me is the soldier (its `ent`) or the actor itself.
LEGS_HOLD, LEGS_RELEASE = "OnLegsHold", "OnLegsRelease"

local function BotOf (me) return type (me) == "table" and me.ent or me end

--- Sends the actor's legs `LEGS_HOLD`, so they hold the body still. With no engine bound it does
--- nothing.
---@param me any The actor, or a soldier whose `ent` is the actor.
---@return nil
function Base:HoldLegs (me)
	local engine = Engine ()
	if engine and engine.Event then engine.Event (BotOf (me), LEGS_HOLD, self) end
end

--- Sends the actor's legs `LEGS_RELEASE`, so they let the body go. With no engine bound it does
--- nothing.
---@param me any The actor, or a soldier whose `ent` is the actor.
---@return nil
function Base:ReleaseLegs (me)
	local engine = Engine ()
	if engine and engine.Event then engine.Event (BotOf (me), LEGS_RELEASE, self) end
end

-- The root class of action_registry's, which every registered action derives from: its
-- results and answers above. Registered once whole: loaded again, the registry refills the root
-- from this Base, and what a method defined after it would leave out every action loses (New's
-- fields). Where the registry is not loaded (a test of this file alone), only Extend's classes
-- have them.
if Registry then Registry.Register (Registry.ROOT, Base) end

--- Makes a class hold the actor's legs still while it runs, so the legs do not walk the body away from
--- a main-tree action that moves or poses it itself, such as a taunt. It holds them from its start to
--- its end, lets them go while something suspends it, since what covers it may move the body, and
--- holds them again as it resumes. The class's own `OnStart`, `OnEnd`, `OnSuspend` and `OnResume` run
--- after.
---@param class nextbot2.behavior.action.Action The class, whose four hooks are wrapped in place.
---@return nextbot2.behavior.action.Action class The same class.
function HoldsLegs (class)
	local onStart, onEnd, onSuspend, onResume = class.OnStart, class.OnEnd, class.OnSuspend, class.OnResume
	function class:OnStart (me, ...)
		self:HoldLegs (me)
		if onStart then return onStart (self, me, ...) end
		return self:Continue ()
	end
	function class:OnEnd (me, ...)
		self:ReleaseLegs (me)
		if onEnd then return onEnd (self, me, ...) end
	end
	function class:OnSuspend (me, ...)
		self:ReleaseLegs (me)
		if onSuspend then return onSuspend (self, me, ...) end
		return self:Continue ()
	end
	function class:OnResume (me, ...)
		self:HoldLegs (me)
		if onResume then return onResume (self, me, ...) end
		return self:Continue ()
	end
	return class
end

-- What the legs' tree is named where it begins in an actor's stack: a root of its own, after its
-- main tree's (nextbot2.debug.model's notations and lines read the frame's `root`).
local LEGS_ROOT = "Legs"

local function Shape (frames)
	local parts = {}
	for i, frame in ipairs (frames) do
		local root = frame.root and frame.root .. ": " or ""
		parts [i] = root .. frame.name .. (frame.suspended and " (suspended)" or "")
	end
	return concat (parts, " > ")
end

--- Makes the object the debug layer reads an actor's running actions through. It has two methods:
--- `Stack ()`, which returns the actor's class name and its frames, its main tree's and then its
--- legs', the first of those marked `root = "Legs"` as the root of a tree of its own; and
--- `Watch (log)`, after which `log:Event (text)` is told each time the stack's shape changes. The
--- engine announces nothing as it changes the stack, so a change is noticed when `Stack` is next
--- called.
---@param ent Entity The actor.
---@param stack function `stack (ent)`, which returns its actions' frames (`nextbot2.engine.Stack`).
---@param groupStack function? `groupStack (ent)`, which returns the frames of its legs' tree
--- (`nextbot2.engine.GroupStack`), or nil for an actor with none.
---@return table npc The object.
function DebugNpc (ent, stack, groupStack)
	local log, shape
	local npc = { variant = { _NAME = ent:GetClass () } }
	function npc:Stack ()
		local frames = stack (ent)
		if groupStack then
			for i, frame in ipairs (groupStack (ent)) do
				if i == 1 then frame.root = LEGS_ROOT end
				frames [#frames + 1] = frame
			end
		end
		local now = Shape (frames)
		if log and now ~= shape then log:Event (now) end
		shape = now
		return ent:GetClass (), frames
	end
	function npc:Watch (watching)
		log, shape = watching, nil
	end
	return npc
end

-- What a path cannot be: a path is a table or the engine's PathFollower, a userdata.
local NOT_PATHS = { ["nil"] = true, boolean = true, number = true, string = true, ["function"] = true, thread = true }

--- The paths an actor follows, by convention: its locomotion's first, then each action's kept as
--- `self.path`, outermost first. A path is a table or the engine's `PathFollower`, which GMod's
--- `type` names `"PathFollower"`. Any other value, a path that is not valid, or one listed already
--- is left out.
---@param frames table The frames of the actor's actions, as `nextbot2.engine.Stack` gives them. Each
--- carries its action's Lua table.
---@param own (table|PathFollower)? The locomotion's path, listed first with the owner `"locomotion"`.
---@return table paths The paths, each `{ path, owner }`, its owner the name of its action's frame.
function Paths (frames, own)
	local paths, seen = {}, {}
	local function Add (path, owner)
		if NOT_PATHS [type (path)] or seen [path] or not path.IsValid or not path:IsValid () then return end
		seen [path] = true
		paths [#paths + 1] = { path = path, owner = owner }
	end
	Add (own, "locomotion")
	for _, frame in ipairs (frames) do
		if type (frame.action) == "table" then Add (frame.action.path, frame.name) end
	end
	return paths
end

--- The paths an actor follows, as `Paths` finds them over its main stack and its legs' stack. With no
--- engine bound it lists `own` alone. It is what `ENT:GetPaths` and `BOT:GetPaths` return.
---@param bot Entity The actor.
---@param own (table|PathFollower)? The locomotion's path, listed first.
---@return table paths The paths, each `{ path, owner }`.
-- engine.Stack and engine.GroupStack give the frames.
function PathsOf (bot, own)
	local engine, frames = Engine (), {}
	if engine and engine.Stack then
		frames = engine.Stack (bot)
		if engine.GroupStack then
			for _, frame in ipairs (engine.GroupStack (bot)) do frames [#frames + 1] = frame end
		end
	end
	return Paths (frames, own)
end

--- A behaviour the engine runs for an actor, answering the methods foundation's `generator.state_chart`
--- root answers, so code written for that chart runs on the engine unchanged.
---@class nextbot2.behavior.action.EngineBehavior
-- me is told to its actions, and the actor's start (Start) is the first moment a link under its
-- CLuaBehaviour holds.
local EngineRoot = {}
EngineRoot.__index = EngineRoot

--- Makes a behaviour that runs an action on the engine for an actor.
---@param ent Entity The actor.
---@param initial nextbot2.behavior.action.Action Its first action.
---@param me any What its actions are handed as `me`.
---@param kind string A name for it.
---@param engine table `nextbot2.engine`.
---@param paced boolean? True where its main tree runs only when `Update` is called
--- (`engine.SetManualUpdate`), and false or nil where it runs on the engine's own turn.
---@return nextbot2.behavior.action.EngineBehavior behavior The behaviour, not yet started.
function EngineBehavior (ent, initial, me, kind, engine, paced)
	return setmetatable (
		{
			paced = paced,
			ent = ent,
			initial = initial,
			me = me,
			name = kind,
			engine = engine,
			debug = DebugNpc (ent, engine.Stack, engine.GroupStack)
		}, EngineRoot)
end

--- Puts its first action into the engine. An actor enlisted before its root has started has it put in
--- on a later update instead.
---@return nil
-- The engine refuses an insert until its BehaveStart.
function EngineRoot:Start ()
	local ok, why = pcall (self.engine.Insert, self.ent, self.initial, self.me)
	if not ok then
		if not tostring (why):find ("has not started", 1, true) then error (why, 2) end
		self.pending = true
		return
	end
	self.pending = nil
	if self.paced then self.engine.SetManualUpdate (self.ent) end
end

--- Puts its first action in, where that waited for the actor's root to start, and runs its main tree
--- now where it is paced. Where it is not paced, the engine updates it on its own turn.
---@param _ any Unused: the chart's actor.
---@param interval number The seconds since the last update.
---@return nil
-- The AI war paces it: its orders run only while it has a field and is not paused.
function EngineRoot:Update (_, interval)
	if self.pending then self:Start () end
	if self.paced and not self.pending then self.engine.Update (self.ent, interval) end
end
--- Sends its actions an event, through `nextbot2.engine.Event`.
---@param _ any Unused: the chart's actor.
---@param name string The event.
---@param ... any What the event's hooks are told after `me`.
---@return nil
function EngineRoot:Event (_, name, ...) self.engine.Event (self.ent, name, ...) end
--- Asks its actions a query, through `nextbot2.engine.Query`.
---@param _ any Unused: the chart's actor.
---@param name string The query.
---@param ... any What the query's hooks are told after `me`.
---@return any answer The first answer, from the innermost action out: whatever its hook returns, a
--- number such as `ANSWER_YES` for a yes-or-no query and an entity for `ThreatToKeep`. It is nil
--- where no action answers, as a hook returning nil or `ANSWER_UNDEFINED` gives no answer.
function EngineRoot:Query (_, name, ...) return self.engine.Query (self.ent, name, ...) end
--- Ends every action the engine runs for the actor.
---@return nil
function EngineRoot:Destroy () self.engine.End (self.ent) end
--- Has a log told each time its stack's shape changes, as `DebugNpc`'s `Watch` does.
---@param log table What is told, by `log:Event (text)`.
---@return nil
function EngineRoot:Watch (log) self.debug:Watch (log) end

--- The frames of its actions, its legs' after its main tree's.
---@return table frames The frames.
function EngineRoot:Stack ()
	local _, frames = self.debug:Stack ()
	return frames
end

--- Whether the engine runs no action of its own for the actor.
---@return boolean empty True where the stack holds only the actor's own root.
-- An actor's stack holds its own CLuaBehaviour under what it runs.
function EngineRoot:IsEmpty () return #self.engine.Stack (self.ent) <= 1 end

--- Its stack as one line of text, each action's name, outermost first.
---@return string shape The names joined by `" > "`, a suspended action marked `(suspended)`.
function EngineRoot:Describe ()
	local frames = self:Stack ()
	return Shape (frames)
end

--- A maker of `EngineBehavior`s for an actor, which a body hands what runs its behaviour.
---@param ent Entity The actor.
---@param me any What its actions are handed as `me`.
---@param engine table? `nextbot2.engine`.
---@param paced boolean? True where its main tree runs only when `Update` is called, and false or
--- nil where it runs on the engine's own turn.
---@return function? make `make (initial, kind)`, which returns an `EngineBehavior`, or nil where
--- the engine is not bound, so the chart runs the behaviour instead.
-- What Npc.New takes to run a variant on the engine.
function EngineBehaviorFor (ent, me, engine, paced)
	if not (engine and engine.Insert) then return nil end
	return function (initial, kind) return EngineBehavior (ent, initial, me, kind, engine, paced) end
end
