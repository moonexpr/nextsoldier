-- NextSoldier's debug operations' rules (nextbot2.debug.trace): select, track, watch and
-- report, over steps. A step is one thing a bot did, as base_nextbot2's ENT:DebugStep reports
-- it: { t, component, kind, detail } (detail a string, or nil), told with the bot
-- ({ index, class }). The console commands are sv_trace.lua's; this file is pure.
--
--   ParseSelection(tokens) -> a selection, or nil and why: nothing (the aimed bot's, which
--     the caller resolves to an index), an entity index, a class, or "all"
--   Selects(selection, bot), DescribeSelection(selection)
--   ParseComponents(tokens) -> a set of COMPONENTS (all when none is named; a prefix
--     names one), or nil and the token it does not know
--   ParseWatch(tokens) -> { component, kind ("*": any), pattern (a glob found within the
--     detail, "*" any) }, or nil and why; Matches(watch, step)
--   ParseStatePath(text) -> a path into a bot's self.state ("loco.motion.climb"), or nil
--   ObservedStep(event, name, reason, other) -> the behaviour step for what the engine tells
--     engine.SetActionObserver's observer (with the reason the action's result gave)
--   StackSteps(before, after) -> the behaviour steps between two action stacks, where the
--     binary has no engine.SetActionObserver (no reasons)
--   NewSession(cap) -> a session: one admin's (or the console's) selection, tracking,
--     watches and what they recorded (see Session below)
--   Report(session, options), ReportJson(session, options) -> lines
local error, floor, format, ipairs, pairs, setmetatable, tonumber, tostring, type =
error, math.floor, string.format, ipairs, pairs, setmetatable, tonumber, tostring, type
local concat, remove, sort = table.concat, table.remove, table.sort
local find, gmatch, gsub, match, sub = string.find, string.gmatch, string.gsub, string.match, string.sub
local Ring = list.ring
module ("nextbot2.debug.trace")

COMPONENTS = { "behavior", "vision", "locomotion", "body" }
-- The steps one bot's buffer keeps (the oldest dropped past it), and the last steps an alert
-- keeps of its bot.
STEP_CAP, RECENT = 5000, 20
ANY = "*"

-------------------------------------------------------------------------------
-- Selections

function ParseSelection (tokens)
	local token = tokens [1]
	if token == nil then return { kind = "aimed" } end
	if token == "all" then return { kind = "all" } end
	local index = tonumber (token)
	if index ~= nil then
		if index < 0 or index ~= floor (index) then return nil, "'" .. token .. "' is no entity index" end
		return { kind = "index", index = index }
	end
	return { kind = "class", class = token }
end

function Selects (selection, bot)
	if selection == nil then return false end
	local kind = selection.kind
	if kind == "all" then return true end
	if kind == "index" then return bot.index == selection.index end
	if kind == "class" then return bot.class == selection.class end
	return false
end

function DescribeSelection (selection)
	if selection == nil then return "nothing" end
	if selection.kind == "all" then return "every bot" end
	if selection.kind == "index" then return "#" .. selection.index end
	if selection.kind == "class" then return "every " .. selection.class end
	return "the aimed bot"
end

-------------------------------------------------------------------------------
-- Probes (nb2_probe)

PROBE_USAGE = "nb2_probe X Y Z X Y Z [X Y Z...] | path"

-- What a probe walks: { kind = "points", points } (at least two, each three numbers), or
-- { kind = "path" }, each selected bot's path; else nil and why.
function ParseProbe (tokens)
	if tokens [1] == "path" and tokens [2] == nil then return { kind = "path" } end
	if #tokens < 6 or #tokens % 3 ~= 0 then return nil, "two points or more, three numbers each: " .. PROBE_USAGE end
	local points = {}
	for i = 1, #tokens, 3 do
		local x, y, z = tonumber (tokens [i]), tonumber (tokens [i + 1]), tonumber (tokens [i + 2])
		if not (x and y and z) then
			local bad = x == nil and tokens [i] or y == nil and tokens [i + 1] or tokens [i + 2]
			return nil, "'" .. bad .. "' is no number: " .. PROBE_USAGE
		end
		points [#points + 1] = { x = x, y = y, z = z }
	end
	return { kind = "points", points = points }
end

-------------------------------------------------------------------------------
-- Components and watches

local function ComponentOf (token)
	for _, name in ipairs (COMPONENTS) do
		if sub (name, 1, #token) == token then return name end
	end
	return nil
end

function ParseComponents (tokens)
	local set = {}
	if #tokens == 0 then
		for _, name in ipairs (COMPONENTS) do set [name] = true end
		return set
	end
	for _, token in ipairs (tokens) do
		local name = ComponentOf (token)
		if not name then return nil, token end
		set [name] = true
	end
	return set
end

-- A glob as a Lua pattern found anywhere in the text: "*" any run, all else plain.
local function GlobPattern (glob)
	local escaped = gsub (glob, "[%^%$%(%)%%%.%[%]%+%-%?]", "%%%0")
	return (gsub (escaped, "%*", ".*"))
end

local function WatchText (watch)
	local text = watch.component .. " " .. watch.kind
	if watch.pattern ~= ANY then text = text .. " " .. watch.pattern end
	return text
end

function ParseWatch (tokens)
	local component = tokens [1] and ComponentOf (tokens [1])
	if not component then return nil, "a watch names a component: " .. concat (COMPONENTS, ", ") end
	local kind = tokens [2]
	if not kind then return nil, "a watch names a kind of step, or *" end
	local rest = {}
	for i = 3, #tokens do rest [#rest + 1] = tokens [i] end
	local pattern = #rest > 0 and concat (rest, " ") or ANY
	local watch = { component = component, kind = kind, pattern = pattern, glob = GlobPattern (pattern) }
	watch.text = WatchText (watch)
	return watch
end

function Matches (watch, step)
	if step.component ~= watch.component then return false end
	if watch.kind ~= ANY and step.kind ~= watch.kind then return false end
	if watch.pattern == ANY then return true end
	return find (step.detail or "", watch.glob) ~= nil
end

function ParseStatePath (text)
	local keys = {}
	for key in gmatch (text .. ".", "([^%.]*)%.") do
		if not match (key, "^[%a_][%w_]*$") then return nil end
		keys [#keys + 1] = key
	end
	if #keys == 0 then return nil end
	return { text = text, keys = keys }
end

local function Resolve (state, path)
	local value = state
	for _, key in ipairs (path.keys) do
		if type (value) ~= "table" then return nil end
		value = value [key]
	end
	return value
end

local function Describe (value)
	if type (value) == "table" then return "table" end
	if type (value) == "string" then return format ("%q", value) end
	return tostring (value)
end

-------------------------------------------------------------------------------
-- Behaviour steps from the action stack (the engine tells nothing as it changes it)

local function Same (a, b) return a.name == b.name and a.depth == b.depth end

function StackSteps (before, after)
	before = before or {}
	local steps, i = {}, 1
	while before [i] and after [i] and Same (before [i], after [i]) do
		if after [i].suspended and not before [i].suspended then
			steps [#steps + 1] = { kind = "suspend", detail = after [i].name }
		elseif before [i].suspended and not after [i].suspended then
			steps [#steps + 1] = { kind = "resume", detail = after [i].name }
		end
		i = i + 1
	end
	local left, replaced = {}, {}
	for k = i, #before do left [#left + 1] = before [k] end
	local entered = {}
	for k = i, #after do
		local frame, from = after [k], nil
		for _, gone in ipairs (left) do
			if not replaced [gone] and gone.depth == frame.depth then
				from = gone
				replaced [gone] = true
				break
			end
		end
		entered [#entered + 1] = { kind = "enter", detail = from and from.name .. " -> " .. frame.name or frame.name }
	end
	for k = #left, 1, -1 do
		if not replaced [left [k]] then steps [#steps + 1] = { kind = "done", detail = left [k].name } end
	end
	for _, step in ipairs (entered) do steps [#steps + 1] = step end
	return steps
end

-- What the engine tells engine.SetActionObserver's observer, as a behaviour step: an action started
-- ("enter", from the action it changed from or covers), ended ("done"), suspended or resumed,
-- with the reason its result gave; nil for an event it does not know.
local OBSERVED =
{
	start = function (name, other) return "enter", other and other .. " -> " .. name or name end,
	["end"] = function (name) return "done", name end,
	suspend = function (name, other) return "suspend", other and name .. " for " .. other or name end,
	resume = function (name, other) return "resume", other and name .. " after " .. other or name end
}

function ObservedStep (event, name, reason, other)
	local Word = OBSERVED [event]
	if not Word then return nil end
	local kind, detail = Word (name, other)
	if reason then detail = format ('%s: "%s"', detail, reason) end
	return { kind = kind, detail = detail }
end

-------------------------------------------------------------------------------
-- Sessions

Session = {}
Session.__index = Session

function NewSession (cap)
	return setmetatable (
		{
			cap = cap or STEP_CAP,
			selection = nil,
			-- the components it records, while tracking
			tracking = nil,
			started = nil,
			-- bot index -> its steps (a ring), and its last RECENT whatever is tracked
			buffers = {},
			recent = {},
			watches = {},
			nextWatch = 1,
			-- watch id -> bot index -> { value } last seen (state watches)
			seen = {},
			alerts = {},
			-- each step's order of recording, which breaks ties in time
			sequence = 0
		}, Session)
end

function Session:Select (selection) self.selection = selection end
function Session:Selects (bot) return Selects (self.selection, bot) end

function Session:Traces (bot)
	return self:Selects (bot) and (self.tracking ~= nil or #self.watches > 0)
end

function Session:Track (components, now)
	self.tracking = components
	self.started = self.started or now
end

function Session:Stop () self.tracking = nil end

-- What it recorded forgotten; tracking still, it starts again now.
function Session:Clear (now)
	self.buffers, self.recent, self.alerts = {}, {}, {}
	self.started = self.tracking and now or nil
end

local function Add (self, watch)
	watch.id = self.nextWatch
	self.nextWatch = self.nextWatch + 1
	self.watches [#self.watches + 1] = watch
	return watch.id
end

function Session:AddWatch (watch) return Add (self, watch) end

function Session:AddStateWatch (path)
	return Add (self, { state = path, text = "state " .. path.text })
end

function Session:Watches ()
	local list = {}
	for i, watch in ipairs (self.watches) do list [i] = { id = watch.id, text = watch.text } end
	return list
end

-- One watch by its id, or all with none given; whether any was.
function Session:ClearWatch (id)
	if id == nil then
		local any = #self.watches > 0
		self.watches, self.seen = {}, {}
		return any
	end
	for i, watch in ipairs (self.watches) do
		if watch.id == id then
			remove (self.watches, i)
			self.seen [id] = nil
			return true
		end
	end
	return false
end

local function RingOf (rings, index, capacity)
	local ring = rings [index]
	if not ring then
		ring = Ring.New (capacity)
		rings [index] = ring
	end
	return ring
end

local function Alert (self, watch, bot, t, text)
	local recent = RingOf (self.recent, bot.index, RECENT):Ordered ()
	local alert = { id = watch.id, bot = bot.index, t = t, text = text, recent = recent }
	self.alerts [#self.alerts + 1] = alert
	return alert
end

-- A step a bot took: kept if it is selected and its component tracked, and checked against
-- the watches; the alerts it raised.
function Session:Record (bot, step)
	local alerts = {}
	if not self:Selects (bot) then return alerts end
	self.sequence = self.sequence + 1
	local kept =
	{
		t = step.t,
		bot = bot.index,
		class = bot.class,
		component = step.component,
		kind = step.kind,
		detail = step.detail,
		sequence = self.sequence
	}
	RingOf (self.recent, bot.index, RECENT):Push (kept)
	if self.tracking and self.tracking [step.component] then RingOf (self.buffers, bot.index, self.cap):Push (kept) end
	for _, watch in ipairs (self.watches) do
		if watch.component and Matches (watch, kept) then
			alerts [#alerts + 1] = Alert (self, watch, bot, step.t, watch.text)
		end
	end
	return alerts
end

-- Its state watches read against a bot's state (self.state); an alert for each value changed
-- since the last look (none at the first).
function Session:CheckState (bot, state, now)
	local alerts = {}
	if not self:Selects (bot) then return alerts end
	for _, watch in ipairs (self.watches) do
		if watch.state then
			local seen = self.seen [watch.id] or {}
			self.seen [watch.id] = seen
			local value, last = Resolve (state, watch.state), seen [bot.index]
			if last and last.value ~= value then
				local text = format ("%s: %s -> %s", watch.text, Describe (last.value), Describe (value))
				alerts [#alerts + 1] = Alert (self, watch, bot, now, text)
			end
			seen [bot.index] = { value = value }
		end
	end
	return alerts
end

local function Earlier (a, b)
	if a.t ~= b.t then return a.t < b.t end
	return (a.sequence or 0) < (b.sequence or 0)
end

-- Its steps across bots, by time; with seconds, only those since that long before now.
function Session:Steps (seconds, now)
	local steps = {}
	for _, ring in pairs (self.buffers) do
		for _, step in ipairs (ring:Ordered ()) do
			if not seconds or step.t >= now - seconds then steps [#steps + 1] = step end
		end
	end
	sort (steps, Earlier)
	return steps
end

-------------------------------------------------------------------------------
-- Reports

local COMPONENT_WIDTH = 10
REPORT_KEY = "key: seconds since tracking began · [entity index] · component · what it did; ALERT: a watch fired"

local function StepText (step)
	if step.detail then return step.kind .. " " .. step.detail end
	return step.kind
end

local function SameStep (a, b)
	return a.bot == b.bot and a.component == b.component and a.kind == b.kind and a.detail == b.detail
end

local function Bots (steps, names)
	local classes, indexes = {}, {}
	for _, step in ipairs (steps) do
		if not classes [step.bot] then
			classes [step.bot] = step.class
			indexes [#indexes + 1] = step.bot
		end
	end
	sort (indexes)
	local parts = {}
	for i, index in ipairs (indexes) do
		local name = names and names [index]
		parts [i] = format ("[%d] %s", index, classes [index]) .. (name and format (' "%s"', name) or "")
	end
	return concat (parts, ", ")
end

-- The play-by-play: options { map, now, seconds (only the last), names (index -> a name) }.
function Report (session, options)
	local started, now = session.started or options.now, options.now
	local steps = session:Steps (options.seconds, now)
	local lines =
	{
		format ("map %s · %.1f s · bots: %s", options.map, now - started, Bots (steps, options.names)),
		REPORT_KEY
	}
	local alerts = {}
	for _, alert in ipairs (session.alerts) do
		if not options.seconds or alert.t >= now - options.seconds then alerts [#alerts + 1] = alert end
	end
	sort (alerts, Earlier)
	local a, i = 1, 1
	local function Alerts (before)
		while alerts [a] and (before == nil or alerts [a].t < before) do
			local alert = alerts [a]
			lines [#lines + 1] = format ("ALERT %5.2f watch #%d %s, [%d]", alert.t - started, alert.id, alert.text, alert.bot)
			a = a + 1
		end
	end
	while steps [i] do
		local step, count = steps [i], 1
		Alerts (step.t)
		-- a repeat folds in, unless an alert falls between
		local function Folds (next)
			return next and SameStep (next, step) and not (alerts [a] and alerts [a].t < next.t)
		end
		while Folds (steps [i + count]) do count = count + 1 end
		local text = StepText (step) .. (count > 1 and " ×" .. count or "")
		local at = step.t - started
		lines [#lines + 1] = format ("%5.2f [%d] %-" .. COMPONENT_WIDTH .. "s %s", at, step.bot, step.component, text)
		Alerts (step.t + 1e-9)
		i = i + count
	end
	Alerts (nil)
	return lines
end

local ESCAPES = { ['"'] = '\\"', ["\\"] = "\\\\", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t" }

local function JsonString (text)
	return '"' .. gsub (text, '[%c"\\]', function (c) return ESCAPES [c] or format ("\\u%04x", c:byte ()) end) .. '"'
end

local function Milliseconds (seconds) return format ("%.14g", floor (seconds * 1000 + 0.5) / 1000) end

-- One step a line, as JSON: { t, bot, component, kind, detail }; options { now, seconds }.
function ReportJson (session, options)
	local started = session.started or 0
	local lines = {}
	for i, step in ipairs (session:Steps (options.seconds, options.now)) do
		local fields =
		{
			'"t":' .. Milliseconds (step.t - started),
			'"bot":' .. step.bot,
			'"component":' .. JsonString (step.component),
			'"kind":' .. JsonString (step.kind)
		}
		if step.detail then fields [#fields + 1] = '"detail":' .. JsonString (step.detail) end
		lines [i] = "{" .. concat (fields, ",") .. "}"
	end
	return lines
end
