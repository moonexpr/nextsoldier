-- TF2's response rules (the Source engine's AI_ResponseSystem, documented
-- in TF2's scripts/talker/response_rules.txt): a speaker asked to speak a
-- concept gathers its criteria set (key -> value: its team role, class,
-- health, a random number, the contexts rules gave it), every rule is scored
-- by the criteria it matches, and the best rule's response group says one
-- of its lines. Game-agnostic: the content comes from script files
-- (responserules_script parses them into the defs System takes; the
-- addon's autorun loads them), and what a line does (speak a sound, print)
-- is the caller's. GMod's require("responserules") loads it.
local error, format, ipairs, pairs, setmetatable = error, string.format, ipairs, pairs, setmetatable
local lower, match, sort, tonumber, tostring, type = string.lower, string.match, table.sort, tonumber, tostring, type
module ("responserules")

--- The weight of the concept in a speaker's criteria set, so a rule that matches the concept outranks
--- one that matches only other criteria.
-- CAI_Expresser's
CONCEPT_WEIGHT = 5
-- FindBestMatchingRule's floor: a rule must score above it.
local MIN_SCORE = 0.001
-- Groups naming groups, and criteria holding criteria, this deep at most.
local MAX_DEPTH = 8

--- The kinds of line a response group holds, by name: `speak`, a sound to speak; `sentence`, a sentence
--- group of `scripts/sentences.txt` one of whose sentences is said; `print`, text to print, a
--- placeholder; and `response`, another group by name. TF2's `scene` is not played here.
-- response_rules.txt's responsetype; the sentences are nextbot2.body.sentences'
---@type table
KINDS = { speak = true, sentence = true, print = true, response = true }

--- Sound levels by Source's names, `SNDLVL_NONE` to `SNDLVL_GUNFIRE`, in decibels.
-- soundflags.h's soundlevel_t names
---@type table
SOUND_LEVELS =
{
	SNDLVL_NONE = 0, SNDLVL_IDLE = 60, SNDLVL_STATIC = 66, SNDLVL_NORM = 75,
	SNDLVL_TALKING = 80, SNDLVL_GUNFIRE = 140
}
-- A line's default (response_rules.txt: soundlevel, "default SNDLVL_TALKING").
local DEFAULT_SOUND_LEVEL = SOUND_LEVELS.SNDLVL_TALKING

local function Refuse (text, ...) error ("response: " .. format (text, ...), 3) end

--- A sound level by name: one of `SOUND_LEVELS`, or `SNDLVL_<n>dB`, which is n.
---@param name string The level's name.
---@return number? level The level in decibels, or nil for a name it does not know.
function SoundLevel (name)
	return SOUND_LEVELS [name] or tonumber (match (name, "^SNDLVL_(%d+)dB$"))
end

-- Criteria ---------------------------------------------------------------------

--- A match of one key of a speaker's criteria set against a value.
---@class responserules.Criterion
local Criterion_ = {}
Criterion_.__index = Criterion_

-- ResolveToken: "[enumeration::member]" is the member's number.
local function Resolve (token, enumerations)
	if token:sub (1, 1) ~= "[" then return token end
	local value = enumerations [lower (token)]
	if value == nil then Refuse ("no enumeration member %s", token) end
	return tostring (value)
end

-- ComputeMatcher: ">" and "<" bound a number, with "=" inclusive (in either
-- order: TF2 writes "=>98"), "!" negates, a comma joins two bounds; anything
-- else is a number or a word to equal.
local function Matcher (text, enumerations)
	local m = {}
	for part in (text .. ","):gmatch ("([^,]*),") do
		local gt, lt, eq, nt = part:find (">", 1, true), part:find ("<", 1, true), part:find ("=", 1, true), part:find ("!", 1, true)
		local token = Resolve ((part:gsub ("[<>=!]", "")), enumerations)
		if gt then
			m.min, m.minEquals = tonumber (token), eq ~= nil
		elseif lt then
			m.max, m.maxEquals = tonumber (token), eq ~= nil
		else
			m.notEqual, m.token, m.number = nt ~= nil, lower (token), tonumber (token)
		end
	end
	return m
end

--- Makes a match of a key against a value, as `response_rules.txt` writes a criterion. A value
--- `>n` or `<n` bounds a number, with `=` making the bound inclusive in either order, `!` negates it, a
--- comma joins two bounds, and `[enumeration::member]` is that member's number; anything else is a
--- number or a word to equal. A key or value that is no string, or is empty, is refused with an error.
---@param key string The key of the speaker's criteria set it matches, in any case.
---@param value string What the key's value must match.
---@param options? table `{ weight, required }`: its weight, 1 when unset, and whether a rule fails
--- when it does not match.
---@param enumerations? table The enumerations' members, `"[name::member]"` to a number, in lower case.
---@return responserules.Criterion criterion The criterion.
function Criterion (key, value, options, enumerations)
	if type (key) ~= "string" or key == "" then Refuse ("a criterion needs a key") end
	if type (value) ~= "string" or value == "" then Refuse ("criterion %s needs a value to match", key) end
	options = options or {}
	return setmetatable (
		{
			key = lower (key),
			matcher = Matcher (value, enumerations or {}),
			weight = options.weight or 1,
			required = options.required == true
		}, Criterion_)
end

--- Whether a value of the speaker's criteria set matches.
-- CompareUsingMatcher
---@param value any What the speaker's set holds for the key, or nil where it lacks it.
---@return boolean matches True where it matches.
function Criterion_:Matches (value)
	local m = self.matcher
	local text = value == nil and "" or lower (tostring (value))
	local number = tonumber (text) or 0
	if m.min or m.max then
		if m.min and (m.minEquals and number < m.min or not m.minEquals and number <= m.min) then return false end
		if m.max and (m.maxEquals and number > m.max or not m.maxEquals and number >= m.max) then return false end
		return true
	end
	if m.notEqual then
		if m.number then return number ~= m.number end
		return text ~= m.token
	end
	if m.number then return text ~= "" and number == m.number end
	return text == m.token
end

-- Contexts -----------------------------------------------------------------------

--- Parses a context a rule applies to its speaker. Text of no such shape, or seconds that are no number,
--- are refused with an error.
-- a rule's ApplyContext
---@param text string `"key:value"`, or `"key:value:seconds"` for one that lasts that long.
---@return table context `{ key, value, duration }`, the key in lower case and `duration` nil for one
--- that lasts.
function Context (text)
	local key, value, rest = match (text, "^([^:]+):([^:]+):?(.*)$")
	if not key then Refuse ("context %q is not key:value[:seconds]", text) end
	local duration = nil
	if rest ~= "" then
		duration = tonumber (rest)
		if not duration then Refuse ("context %q lasts %q, no number of seconds", text, rest) end
	end
	return { key = lower (key), value = value, duration = duration }
end

--- Parses a rule's contexts, written as TF2 joins them, comma separated.
---@param text string The contexts, each as `Context` takes one.
---@return table contexts A list of them, in order.
function ContextList (text)
	local list = {}
	for part in text:gmatch ("[^,]+") do list [#list + 1] = Context (part) end
	return list
end

--- The contexts a speaker holds, each kept until it expires.
---@class responserules.Contexts
local Contexts_ = {}
Contexts_.__index = Contexts_

--- Makes a speaker's contexts, holding none.
---@return responserules.Contexts contexts The contexts.
function Contexts ()
	return setmetatable ({ held = {} }, Contexts_)
end

--- Holds contexts, each in place of any of its key, until its duration from now has passed.
---@param contexts table A list of contexts, as `Context` gives them.
---@param now number The time, in seconds.
---@return nil
function Contexts_:Apply (contexts, now)
	for _, c in ipairs (contexts) do
		self.held [c.key] = { value = c.value, expires = c.duration and now + c.duration or nil }
	end
end

--- The contexts it holds that have not expired.
---@param now number The time, in seconds.
---@return table active Each one's key to its value.
function Contexts_:Active (now)
	local active = {}
	for key, c in pairs (self.held) do
		if c.expires == nil or now < c.expires then active [key] = c.value end
	end
	return active
end

-- Response groups ------------------------------------------------------------------

--- Makes what a set of speakers remembers of the response groups: the lines said since a group last
--- started over, a sequential group's next line, the groups gone silent, when a group may speak again,
--- and the rules spent. Speakers that share a memory share their groups' repeats, as TF2's players do.
-- norepeat and speakonce silence a group, respeakdelay waits, matchonce spends a rule
---@return table memory The memory, empty.
function Memory ()
	return { used = {}, cursor = {}, silent = {}, respeakAt = {}, spent = {} }
end

local function Line (name, i, entry)
	local kind, value = entry [1], entry [2]
	if not KINDS [kind] then Refuse ("group %s line %d is a %s, which is not played here", name, i, tostring (kind)) end
	if type (value) ~= "string" or value == "" then Refuse ("group %s line %d has no value", name, i) end
	return { kind = kind, value = value, weight = entry.weight or 1 }
end

-- An interval { min, max } in seconds.
local function Interval (name, what, interval)
	if interval == nil then return nil end
	if type (interval [1]) ~= "number" or type (interval [2]) ~= "number" or interval [2] < interval [1] then
		Refuse ("group %s has a %s that is no interval of seconds", name, what)
	end
	return interval
end

-- The group's AI_ResponseParams: delay after speaking, odds out of 100 that
-- it says anything, soundlevel, respeakdelay, speakonce.
local function Params (name, params)
	params = params or {}
	local level = DEFAULT_SOUND_LEVEL
	if params.soundlevel ~= nil then
		level = SoundLevel (params.soundlevel) or Refuse ("group %s has a sound level %s that is not named", name, tostring (params.soundlevel))
	end
	return
	{
		delay = Interval (name, "delay", params.delay),
		odds = params.odds,
		soundLevel = level,
		respeakDelay = Interval (name, "respeakdelay", params.respeakdelay),
		speakOnce = params.speakonce == true
	}
end

local function Group (name, def)
	local group = { name = name, lines = {}, permitRepeats = def.permitrepeats == true,
		sequential = def.sequential == true, noRepeat = def.norepeat == true, params = Params (name, def.params) }
	for i, entry in ipairs (def) do group.lines [i] = Line (name, i, entry) end
	if #group.lines == 0 then Refuse ("group %s has no lines", name) end
	return group
end

local function Draw (interval, random)
	if not interval then return 0 end
	return interval [1] + random () * (interval [2] - interval [1])
end

-- SelectWeightedResponseFromResponseGroup: a line not said since the group
-- last started over (any line when it permits repeats), by weight, or the
-- next in order; once every line is said it starts over, or a norepeat
-- group falls silent.
local function Pick (group, memory, random)
	local used = memory.used [group.name] or {}
	memory.used [group.name] = used
	local lines = group.lines
	local fresh = 0
	for i = 1, #lines do if not used [i] then fresh = fresh + 1 end end
	if fresh == 0 then
		if group.noRepeat then
			memory.silent [group.name] = true
			return nil
		end
		used = {}
		memory.used [group.name] = used
	end
	local pick
	if group.sequential then
		local cursor = memory.cursor [group.name] or 1
		pick = cursor
		memory.cursor [group.name] = cursor % #lines + 1
	else
		local total = 0
		for i, line in ipairs (lines) do
			if group.permitRepeats or not used [i] then total = total + line.weight end
		end
		local at = random () * total
		for i, line in ipairs (lines) do
			if group.permitRepeats or not used [i] then
				pick = i
				at = at - line.weight
				if at < 0 then break end
			end
		end
	end
	used [pick] = true
	return lines [pick]
end

-- The group's line, if it may speak now (not silent, its respeakdelay past,
-- its odds met), its params applied to the memory.
local function Say (group, memory, random, now)
	if memory.silent [group.name] or now < (memory.respeakAt [group.name] or now) then return nil end
	local params = group.params
	if params.odds and random () * 100 >= params.odds then return nil end
	local line = Pick (group, memory, random)
	if not line then return nil end
	if params.speakOnce then memory.silent [group.name] = true end
	if params.respeakDelay then memory.respeakAt [group.name] = now + Draw (params.respeakDelay, random) end
	return line
end

-- Systems ---------------------------------------------------------------------------

--- A set of rules built once from their definitions, which speakers speak by.
---@class responserules.System
local System_ = {}
System_.__index = System_

local function Criteria (defs)
	local enumerations = defs.enumerations or {}
	local criteria = {}
	for name, def in pairs (defs.criteria or {}) do
		if def.subcriteria then
			criteria [name] = { subcriteria = def.subcriteria, weight = def.weight or 1, required = def.required == true }
		else
			criteria [name] = Criterion (def [1], def [2], def, enumerations)
		end
	end
	-- a criterion of criteria holds them, but none comes back round to itself
	local function Link (name, depth)
		local c = criteria [name]
		if not c.subcriteria or c.held then return end
		if depth > MAX_DEPTH then Refuse ("criterion %s holds criteria more than %d deep, or itself", name, MAX_DEPTH) end
		local held = {}
		for i, sub in ipairs (c.subcriteria) do
			held [i] = criteria [sub] or Refuse ("criterion %s holds criterion %s, which is not defined", name, sub)
			Link (sub, depth + 1)
		end
		c.held = held
	end
	for name in pairs (criteria) do Link (name, 1) end
	return criteria
end

--- Builds the rules once from their definitions. A definition that names something the definitions
--- lack, a group or criterion that comes back round to itself or nests more than eight deep, a line of
--- a kind not in `KINDS` and a group with no lines are each refused with an error naming it.
---@param defs table The definitions, as `responserules_script.Load` gives them: `{ enumerations,
--- criteria, responses, rules }`. `enumerations` maps `"[name::member]"` to a number; `criteria` maps a
--- name to `{ key, value, weight, required }` or `{ subcriteria = { names }, weight, required }`;
--- `responses` maps a name to a group, `{ [i] = { kind, value, weight }, permitrepeats, sequential,
--- norepeat, params = { delay, odds, soundlevel, respeakdelay, speakonce } }`; and `rules` maps a name
--- to `{ criteria = { names }, responses = { names }, applyContext = { "key:value[:seconds],..." },
--- matchonce }`.
---@return responserules.System system The rules.
function System (defs)
	local criteria, groups, rules = Criteria (defs), {}, {}
	for name, def in pairs (defs.responses or {}) do groups [name] = Group (name, def) end
	-- a group may name another, but no group may come back round to itself
	local function Check (name, depth, seen)
		if seen [name] then Refuse ("group %s names itself, through the groups it names", name) end
		if depth > MAX_DEPTH then Refuse ("group %s names groups more than %d deep", name, MAX_DEPTH) end
		seen [name] = true
		for _, line in ipairs (groups [name].lines) do
			if line.kind == "response" then
				if not groups [line.value] then Refuse ("group %s names group %s, which is not defined", name, line.value) end
				Check (line.value, depth + 1, seen)
			end
		end
		seen [name] = nil
	end
	for name in pairs (groups) do Check (name, 1, {}) end
	for name, def in pairs (defs.rules or {}) do
		local rule = { name = name, criteria = {}, groups = {}, contexts = {}, matchOnce = def.matchonce == true }
		for i, c in ipairs (def.criteria or {}) do
			rule.criteria [i] = criteria [c] or Refuse ("rule %s names criterion %s, which is not defined", name, c)
		end
		for i, g in ipairs (def.responses or {}) do
			rule.groups [i] = groups [g] or Refuse ("rule %s names group %s, which is not defined", name, g)
		end
		if #rule.groups == 0 then Refuse ("rule %s names no group", name) end
		for _, text in ipairs (def.applyContext or {}) do
			for _, c in ipairs (ContextList (text)) do rule.contexts [#rule.contexts + 1] = c end
		end
		rules [#rules + 1] = rule
	end
	-- by name, so a tie is broken the same way for the same random draw
	sort (rules, function (a, b) return a.name < b.name end)
	return setmetatable ({ rules = rules, groups = groups }, System_)
end

--- How many rules and groups the system holds.
---@return number rules How many rules.
---@return number groups How many response groups.
function System_:Counts ()
	local groups = 0
	for _ in pairs (self.groups) do groups = groups + 1 end
	return #self.rules, groups
end

-- ScoreCriteriaAgainstRuleCriteria: a criterion's score (its weight times
-- the set's weight for its key) when it matches, else 0; and whether a
-- required one failed. A criterion of criteria scores theirs, times its
-- weight, and fails required when they score nothing.
local function ScoreOne (c, set, weights)
	if c.held then
		local score = 0
		for _, sub in ipairs (c.held) do score = score + (ScoreOne (sub, set, weights)) end
		return score * c.weight, c.required and score == 0
	end
	if c:Matches (set [c.key]) then return c.weight * (weights [c.key] or 1), false end
	return 0, c.required
end

-- ScoreCriteriaAgainstRule: the criteria's scores, or nil when a required
-- one fails.
local function Score (rule, set, weights)
	local score = 0
	for _, c in ipairs (rule.criteria) do
		local s, failed = ScoreOne (c, set, weights)
		if failed then return nil end
		score = score + s
	end
	return score
end

-- The speaker's set: its criteria (keys in any case), its contexts, and
-- the concept.
local function CriteriaSet (concept, criteria, contexts)
	local set = {}
	for key, value in pairs (criteria) do set [lower (key)] = value end
	for key, value in pairs (contexts) do set [key] = value end
	set.concept = concept
	return set
end

--- The rule that best matches a criteria set, of those its memory has not spent. A rule matches when no
--- required criterion fails and it scores above a floor, and a tie is broken at random.
-- FindBestMatchingRule
---@param set table The criteria set, each key in lower case to its value, the concept included.
---@param memory table The speakers' memory, as `Memory` makes it.
---@param random function A draw of `math.random`'s shape: `random (n)` a whole number from 1 to n.
---@return table? rule The rule, or nil where none matches.
function System_:Best (set, memory, random)
	local weights = { concept = CONCEPT_WEIGHT }
	local best, bestScore = {}, MIN_SCORE
	for _, rule in ipairs (self.rules) do
		local score = not memory.spent [rule.name] and Score (rule, set, weights) or nil
		if score and score >= bestScore then
			if score > bestScore then best, bestScore = {}, score end
			best [#best + 1] = rule
		end
	end
	if #best == 0 then return nil end
	return best [#best == 1 and 1 or random (#best)]
end

--- Has a speaker speak a concept: the best rule's line, from one of its groups at random, a group naming
--- another saying one of that one's. The rule's contexts are applied to the speaker.
---@param speaker table `{ memory, contexts }`, as `Memory` and `Contexts` make them.
---@param concept string The concept.
---@param criteria table The speaker's criteria, each key in any case to its value.
---@param random function A draw of `math.random`'s shape: `random ()` from 0 up to 1, `random (n)` a
--- whole number from 1 to n.
---@param now number The time, in seconds.
---@return table? said `{ rule, response = { kind, value }, delay, soundLevel }`: the rule's name, the
--- line, the seconds the speaker waits after it, drawn from its group's interval, and how loud it is.
--- Nil where no rule matches or its group says nothing.
function System_:Speak (speaker, concept, criteria, random, now)
	local set = CriteriaSet (concept, criteria, speaker.contexts:Active (now))
	local memory = speaker.memory
	local rule = self:Best (set, memory, random)
	if not rule then return nil end
	if rule.matchOnce then memory.spent [rule.name] = true end
	speaker.contexts:Apply (rule.contexts, now)
	local group = rule.groups [#rule.groups == 1 and 1 or random (#rule.groups)]
	local line = Say (group, memory, random, now)
	while line and line.kind == "response" do
		group = self.groups [line.value]
		line = Say (group, memory, random, now)
	end
	if not line then return nil end
	return
	{
		rule = rule.name,
		response = { kind = line.kind, value = line.value },
		delay = Draw (group.params.delay, random),
		soundLevel = group.params.soundLevel
	}
end
