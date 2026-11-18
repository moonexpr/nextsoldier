-- An action the engine runs (addons/nextsoldier/native's Action<CLuaNextBot>): a class of
-- hooks, which the engine calls with the action, then the soldier and what the hook
-- is told. OnStart, Update, OnSuspend and OnResume answer a result, an event's hook
-- (OnInjured) a Try result, a query's (ShouldHurry) an answer. NextBotBehavior.h's.
local ipairs, setmetatable = ipairs, setmetatable
local concat = table.concat
local Registry = action_registry
module ("nextsoldier.behavior.action")

CONTINUE, CHANGE_TO, SUSPEND_FOR, DONE = 0, 1, 2, 3
RESULT_TRY, RESULT_IMPORTANT, RESULT_CRITICAL = 1, 2, 3
ANSWER_NO, ANSWER_YES, ANSWER_UNDEFINED = 0, 1, 2

local Base = {}
Base.__index = Base

-- The root class of action_registry's, which every registered action derives from: its
-- results and answers below. Where the registry is not loaded (a test of this file alone),
-- only Extend's classes have them.
if Registry then Registry.Register (Registry.ROOT, Base) end

-- A class of action named for the engine's debug output and stack: registered by that name
-- (action_registry, deriving from Action), so a name is one class wherever it is asked for,
-- and a file loaded again refills its classes in place.
function Extend (name)
	if Registry then return Registry.Register (name, {}) end
	local class = setmetatable ({ name = name }, Base)
	class.__index = class
	return class
end

function Base:New (fields)
	return setmetatable (fields or {}, self)
end

function Base:Continue () return { type = CONTINUE } end
function Base:ChangeTo (action, reason) return { type = CHANGE_TO, action = action, reason = reason } end
function Base:SuspendFor (action, reason) return { type = SUSPEND_FOR, action = action, reason = reason } end
function Base:Done (reason) return { type = DONE, reason = reason } end

function Base:TryContinue () return { type = CONTINUE } end
function Base:TryChangeTo (action, priority, reason)
	return { type = CHANGE_TO, action = action, priority = priority, reason = reason }
end
function Base:TrySuspendFor (action, priority, reason)
	return { type = SUSPEND_FOR, action = action, priority = priority, reason = reason }
end
function Base:TryDone (priority, reason) return { type = DONE, priority = priority, reason = reason } end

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

function EngineRoot:Start ()
	self.engine.Insert (self.ent, self.initial, self.me)
	if self.paced then self.engine.Pace (self.ent) end
end

-- Paced, it runs now, for whoever paces it (the AI war, whose orders run only while it has a
-- field and is not paused); else the engine updates it on its own turn.
function EngineRoot:Update (_, interval)
	if self.paced then self.engine.Update (self.ent, interval) end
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
