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

CONTINUE, CHANGE_TO, SUSPEND_FOR, DONE, SUSTAIN = 0, 1, 2, 3, 4
RESULT_TRY, RESULT_IMPORTANT, RESULT_CRITICAL = 1, 2, 3
ANSWER_NO, ANSWER_YES, ANSWER_UNDEFINED = 0, 1, 2

local Base = setmetatable ({}, StateChart.Action)
Base.__index = Base

-- The hooks every action inherits from the Lua twin without its class defining them: the
-- engine is told them (engine.SetDefaultHooks), so a class without an Update of its own costs no call
-- into Lua on each of the engine's updates.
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

-- A class of action named for the engine's debug output and stack: registered by that name
-- (action_registry, deriving from base's name, else Action), so a name is one class wherever it
-- is asked for, and a file loaded again refills its classes in place.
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

-- Class:New(fields) makes an instance with fields its own (the chart's New calls Init with
-- what it is given); a class with an Init of its own is made as a chart's state is. A registered
-- class leaving one of its families' responders unanswered (action_registry.Responders) is refused
-- as it is made, not when the event finds it with no answer.
function Base:New (...)
	if Registry and self.ThisClass then Registry.Check (self.ThisClass) end
	return StateChart.Action.New (self, ...)
end

function Base:Init (fields)
	if type (fields) == "table" then
		for key, value in pairs (fields) do self [key] = value end
	end
end

-- A monitor (TF2's CTFBot*Monitor): an action holding the soldier's state and containing one
-- action, which contains(state) gives; its own Update changes what it contains when what it
-- watches changes. Passthrough's is left out of the debug layer's TDBN. A monitor class is not
-- registered (a mode makes them by the side, and sides share names across doctrines): one a
-- mode names registers it with action_registry.Register(name, class).
function Monitor (name, contains)
	local class = Base:Extend (name)
	function class:Init (state) self.state = state end
	function class:InitialContainedAction () return contains (self.state) end
	return class
end

function Passthrough (name, contains)
	local class = Monitor (name, contains)
	class.passthrough = true
	return class
end

-- What a mode's compiled behaviours were, now action_registry's own: Get(name) (an unknown
-- name refused), Has(name), Names(); what wartactics.scenarios' Compile asks Has of.
local REGISTERED = {}
function REGISTERED:Get (name) return Registry.Get (name) end
function REGISTERED:Has (name) return Registry.Exists (name) end
function REGISTERED:Names ()
	local names = {}
	for name in pairs (Registry.GetAll ()) do names [#names + 1] = name end
	sort (names)
	return names
end

function Registered () return REGISTERED end

-- L4D2's SurvivorLegsWait: a main tree's action that moves or holds the body itself (a taunt,
-- tending a building, the flag) holds the legs beside it for its duration, so they do not walk
-- it away (L4D2's DispatchEnemy, whose legs walked off mid-rescue, is why). OnStart calls
-- HoldLegs, OnEnd ReleaseLegs; both are the responders of the legs' family, Legs
-- (action_registry.Responders), so every legs action answers them: LEGS_HOLD by suspending for a
-- LegsWait, which counts its holders and is done once the last lets go
-- (nextsoldier.behavior.gib_behaviors). me is the soldier (its `ent`) or the bot itself.
LEGS_HOLD, LEGS_RELEASE = "OnLegsHold", "OnLegsRelease"

local function BotOf (me) return type (me) == "table" and me.ent or me end

function Base:HoldLegs (me)
	local engine = Engine ()
	if engine and engine.Event then engine.Event (BotOf (me), LEGS_HOLD, self) end
end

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

-- A class that holds the legs while it runs: from its start to its end, let go while something
-- suspends it (what covers it may move the body) and held again as it resumes. Its own OnStart,
-- OnEnd, OnSuspend and OnResume run after, as they would.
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

local function Shape (frames)
	local parts = {}
	for i, frame in ipairs (frames) do
		parts [i] = frame.name .. (frame.suspended and " (suspended)" or "")
	end
	return concat (parts, " > ")
end

-- What the debug layer shows of ent, whose actions the engine runs: stack(ent) gives
-- them (engine.Stack). The engine tells nothing as it changes them, so a watched log
-- hears each change as the layer looks. groupStack(ent), if any: the tree beside them.
function DebugNpc (ent, stack, groupStack)
	local log, shape
	local npc = { variant = { _NAME = ent:GetClass () } }
	function npc:Stack ()
		local frames = stack (ent)
		if groupStack then
			for _, frame in ipairs (groupStack (ent)) do frames [#frames + 1] = frame end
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

-- The paths a bot follows, by convention: its locomotion's (own), then each action's kept as
-- self.path, read from the engine's frames (each carries its action's Lua table), outermost
-- first. Each is { path, owner }, owner "locomotion" or the action's name; a path is a table or
-- the engine's PathFollower (a userdata, whose type GMod's type names "PathFollower"), and
-- anything else, a path not valid, or one already listed, is left out.
local NOT_PATHS = { ["nil"] = true, boolean = true, number = true, string = true, ["function"] = true, thread = true }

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

-- Paths over a bot's frames as the engine holds them, its main stack's and its legs' (Stack,
-- GroupStack); with no engine bound, its own alone.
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

-- A behaviour the engine runs, answering what generator.state_chart's root does, so what
-- was written for the chart runs on it: me is told to its actions, and the bot's start
-- (Start) is the first moment a link under its CLuaBehaviour holds.
local EngineRoot = {}
EngineRoot.__index = EngineRoot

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

-- Its first action into the engine. An NPC enlisted before its root has started (the engine
-- refuses an insert until its BehaveStart) is put in on a later update instead.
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

-- Paced, it runs now, for whoever paces it (the AI war, whose orders run only while it has a
-- field and is not paused); else the engine updates it on its own turn.
function EngineRoot:Update (_, interval)
	if self.pending then self:Start () end
	if self.paced and not self.pending then self.engine.Update (self.ent, interval) end
end
function EngineRoot:Event (_, name, ...) self.engine.Event (self.ent, name, ...) end
function EngineRoot:Query (_, name, ...) return self.engine.Query (self.ent, name, ...) end
function EngineRoot:Destroy () self.engine.End (self.ent) end
function EngineRoot:Watch (log) self.debug:Watch (log) end

function EngineRoot:Stack ()
	local _, frames = self.debug:Stack ()
	return frames
end

-- A bot's stack holds its own CLuaBehaviour under what it runs.
function EngineRoot:IsEmpty () return #self.engine.Stack (self.ent) <= 1 end

function EngineRoot:Describe ()
	local frames = self:Stack ()
	return Shape (frames)
end

-- What Npc.New takes to run a variant on the engine, telling its actions me: nil where the
-- binary is not bound, so the chart runs it.
function EngineBehaviorFor (ent, me, engine, paced)
	if not (engine and engine.Insert) then return nil end
	return function (initial, kind) return EngineBehavior (ent, initial, me, kind, engine, paced) end
end
