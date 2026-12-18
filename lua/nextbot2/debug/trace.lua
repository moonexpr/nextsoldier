-- NextSoldier's debug operations' rules (nextbot2.debug.trace): select, track, watch and
-- report, over steps. A step is one thing an actor did, as base_nextbot2's ENT:DebugStep reports
-- it: { t, component, kind, detail } (detail a string, or nil), told with the actor
-- ({ index, class }). The console commands are sv_trace.lua's; this file is pure.
local error, floor, format, ipairs, pairs, setmetatable, tonumber, tostring, type =
error, math.floor, string.format, ipairs, pairs, setmetatable, tonumber, tostring, type
local concat, remove, sort = table.concat, table.remove, table.sort
local find, gmatch, gsub, match, sub = string.find, string.gmatch, string.gsub, string.match, string.sub
local Ring = list.ring
module ("nextbot2.debug.trace")

--- The components a step can be of, in order: `"behavior"`, `"vision"`, `"locomotion"`, `"body"`.
---@type table
COMPONENTS = { "behavior", "vision", "locomotion", "body" }
--- How many of one actor's steps are kept while it is tracked, past which the oldest are dropped.
STEP_CAP = 5000
--- How many of its actor's last steps an alert keeps, tracked or not.
RECENT = 20
--- A watch's word for any kind, or any detail.
ANY = "*"

-------------------------------------------------------------------------------
-- Selections

--- A selection read from `nb2_select`'s arguments: nothing for the actor the caller aims at (which the
--- caller resolves to an index), an entity index, a class, or `"all"`.
---@param tokens table The command's arguments, a list of strings.
---@return table? selection `{ kind, index, class }`, `kind` one of `"aimed"`, `"index"`, `"class"`
--- and `"all"`; nil for a number that is no entity index.
---@return string? why Why it was refused.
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

--- Whether a selection includes an actor. No selection includes none, nor does an aimed one not yet
--- resolved.
---@param selection table? A selection.
---@param bot table The actor: `{ index, class }`.
---@return boolean selected
function Selects (selection, bot)
	if selection == nil then return false end
	local kind = selection.kind
	if kind == "all" then return true end
	if kind == "index" then return bot.index == selection.index end
	if kind == "class" then return bot.class == selection.class end
	return false
end

--- A selection as text: `"nothing"`, `"every bot"`, `"#12"`, `"every npc_pathfollower"`, or
--- `"the aimed bot"`.
---@param selection table? A selection.
---@return string text
function DescribeSelection (selection)
	if selection == nil then return "nothing" end
	if selection.kind == "all" then return "every bot" end
	if selection.kind == "index" then return "#" .. selection.index end
	if selection.kind == "class" then return "every " .. selection.class end
	return "the aimed bot"
end

-------------------------------------------------------------------------------
-- Probes (nb2_probe)

--- `nb2_probe`'s usage, which a refusal of its arguments ends with.
PROBE_USAGE = "nb2_probe X Y Z X Y Z [X Y Z...] | path"

--- What a probe walks, read from `nb2_probe`'s arguments: two points or more, each three numbers,
--- or `path`, each selected actor's path.
---@param tokens table The command's arguments, a list of strings.
---@return table? probe `{ kind = "points", points }` or `{ kind = "path" }`; nil where refused.
---@return string? why Why it was refused, ending with `PROBE_USAGE`.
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

--- A set of components read from `nb2_track start`'s arguments: every one where none is named. A
--- token names the first component in `COMPONENTS`' order whose name begins with it, in lower case,
--- so `b` names `behavior` and never `body`.
---@param tokens table The components named, a list of strings.
---@return table? components component -> true; nil where a token names none.
---@return string? token The token that names no component.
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

--- A watch read from `nb2_watch add`'s arguments: a component, named as `ParseComponents` names
--- one, a kind of step or `*`, and a pattern found within a step's detail, `*` matching any run of
--- characters. With no pattern it matches any detail.
---@param tokens table The arguments after `add`, a list of strings.
---@return table? watch `{ component, kind, pattern, glob, text }`; nil where refused.
---@return string? why Why it was refused.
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

--- Whether a step matches a watch: its component, its kind unless the watch takes any, and its
--- detail where the watch has a pattern.
---@param watch table A watch, as `ParseWatch` makes it.
---@param step table A step: `{ component, kind, detail }`.
---@return boolean matches
function Matches (watch, step)
	if step.component ~= watch.component then return false end
	if watch.kind ~= ANY and step.kind ~= watch.kind then return false end
	if watch.pattern == ANY then return true end
	return find (step.detail or "", watch.glob) ~= nil
end

--- A path into an actor's `self.state`, read from `nb2_watch state`'s argument: names joined by dots,
--- as `"loco.motion.climb"`.
---@param text string The path.
---@return table? path `{ text, keys }`, nil where a part is no Lua name.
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

--- The behaviour steps between two action stacks: each action suspended or resumed, each that ended
--- (`"done"`), and each that started (`"enter"`, from the action it replaced at its depth). It stands in
--- for a binary without `engine.SetActionObserver`, and gives no reasons.
---@param before table? The stack before, as an actor's `DebugStack` gives it; nil for none.
---@param after table The stack after.
---@return table steps A new list, each `{ kind, detail }`.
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

--- The behaviour step for what the engine tells `engine.SetActionObserver`'s observer: an action
--- started (`"enter"`, from the action it changed from or covers), ended (`"done"`), suspended or
--- resumed, with the reason its result gave.
---@param event string `"start"`, `"end"`, `"suspend"` or `"resume"`.
---@param name string The action's name.
---@param reason string? The reason its result gave.
---@param other string? The action it changed from, covers, suspended for or resumed after.
---@return table? step `{ kind, detail }`, nil for an event it does not know.
function ObservedStep (event, name, reason, other)
	local Word = OBSERVED [event]
	if not Word then return nil end
	local kind, detail = Word (name, other)
	if reason then detail = format ('%s: "%s"', detail, reason) end
	return { kind = kind, detail = detail }
end

-------------------------------------------------------------------------------
-- Sessions

--- One superadmin's, or the console's, tracing: its selection, what it tracks, its watches and what they
--- recorded. Steps are kept for the selected actors alone: every step of a tracked component, and the
--- last `RECENT` of each actor whatever is tracked, which an alert carries.
---@class nextbot2.debug.trace.Session
---@type nextbot2.debug.trace.Session
Session = {}
Session.__index = Session

--- Makes a session with nothing selected, tracked or watched.
---@param cap number? The steps one actor's buffer keeps, `STEP_CAP` where nil.
---@return nextbot2.debug.trace.Session session
function NewSession (cap)
	return setmetatable (
		{
			cap = cap or STEP_CAP,
			selection = nil,
			-- the components it records, while tracking
			tracking = nil,
			started = nil,
			-- actor index -> its steps (a ring), and its last RECENT whatever is tracked
			buffers = {},
			recent = {},
			watches = {},
			nextWatch = 1,
			-- watch id -> actor index -> { value } last seen (state watches)
			seen = {},
			alerts = {},
			-- each step's order of recording, which breaks ties in time
			sequence = 0
		}, Session)
end

--- Sets its selection.
---@param selection table? A selection, as `ParseSelection` makes one; nil for none.
---@return nil
function Session:Select (selection) self.selection = selection end
--- Whether its selection includes an actor.
---@param bot table The actor: `{ index, class }`.
---@return boolean selected
function Session:Selects (bot) return Selects (self.selection, bot) end

--- Whether an actor's steps are wanted: it is selected, and the session tracks or watches.
---@param bot table The actor: `{ index, class }`.
---@return boolean traces
function Session:Traces (bot)
	return self:Selects (bot) and (self.tracking ~= nil or #self.watches > 0)
end

--- Starts tracking components, or changes which. The recording's start is kept from the first.
---@param components table component -> true, as `ParseComponents` makes it.
---@param now number The time, in seconds.
---@return nil
function Session:Track (components, now)
	self.tracking = components
	self.started = self.started or now
end

--- Stops tracking. What it recorded is kept.
---@return nil
function Session:Stop () self.tracking = nil end

--- Forgets what it recorded, its steps and alerts; where it still tracks, its recording starts again
--- now.
---@param now number The time, in seconds.
---@return nil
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

--- Adds a watch for a kind of step.
---@param watch table A watch, as `ParseWatch` makes it.
---@return number id The watch's id, counted from 1.
function Session:AddWatch (watch) return Add (self, watch) end

--- Adds a watch on a value in an actor's state, which alerts each time the value changes.
---@param path table A path into an actor's state, as `ParseStatePath` makes it.
---@return number id The watch's id.
function Session:AddStateWatch (path)
	return Add (self, { state = path, text = "state " .. path.text })
end

--- Its watches, in the order added.
---@return table watches A new list, each `{ id, text }`.
function Session:Watches ()
	local list = {}
	for i, watch in ipairs (self.watches) do list [i] = { id = watch.id, text = watch.text } end
	return list
end

--- Removes one watch by its id, or every watch where none is given.
---@param id number? The watch's id.
---@return boolean removed Whether any watch was removed.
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

--- Records a step an actor took, where the actor is selected: kept where its component is tracked, and
--- checked against the watches.
---@param bot table The actor: `{ index, class }`.
---@param step table The step: `{ t, component, kind, detail }`.
---@return table alerts The alerts it raised, a new list, each `{ id, bot, t, text, recent }`.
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

--- Reads its state watches against an actor's state, where the actor is selected: an alert for each value
--- changed since the last look, none at the first.
---@param bot table The actor: `{ index, class }`.
---@param state table The actor's `self.state`.
---@param now number The time, in seconds.
---@return table alerts The alerts it raised, a new list.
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

--- Its steps across actors, by time.
---@param seconds number? Only the steps since that long before now; every step where nil.
---@param now number The time, in seconds.
---@return table steps A new list.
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
--- The report's second line, a key to the lines that follow.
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

--- A session's play-by-play, as `nb2_report` prints it: a heading with the map, the time and the
--- actors, `REPORT_KEY`, then each step by time since tracking began with its actor and component, its
--- alerts in their place. A step repeated at once is folded into one line, counted.
---@param session nextbot2.debug.trace.Session The session.
---@param options table `{ map, now, seconds, names }`: `seconds` only the last so many, `names`
--- entity index -> a name to show.
---@return table lines A new list of strings.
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

--- A session's steps, one a line as JSON: `{ t, bot, component, kind, detail }`, `t` in seconds
--- since tracking began.
---@param session nextbot2.debug.trace.Session The session.
---@param options table `{ now, seconds }`, `seconds` only the last so many.
---@return table lines A new list of strings.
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
