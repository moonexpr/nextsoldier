-- What a head attends to, the Lua twin of native/src/nb_attention/attention.rs: a
-- server with NextSoldier's binary has the native one at this global, which
-- keeps this contract, and this file is not loaded there (sh_init.lua).
--
-- Every caller that wants an actor to look at something passes a point with a
-- lifetime and a priority, keyed by what it is (an entity's index); tracking
-- an entity is passing its point again while it is wanted. The head keeps its
-- focus for that focus's lifetime, renewed or not, and only something more
-- pressing (a higher priority) takes it before then: equals wait their turn,
-- so the head never flickers between them. A focus that lapses goes to the
-- most pressing request left, the one waiting longest first (then the
-- lowest key). It decides only where to look; the clients turn the head.
--
-- Track, Forget and Focus are its primitives. Valve's IAttention verbs
-- (NextBotAttentionInterface.h) stand on them: AttendTo is a request with no
-- lifetime, pressing by its SIGNIFICANCE, and Disregard lets it go.
--
-- It ranks; it does not turn the head. The head's one arbiter is the binary's
-- nb_body::look, which takes what LookRequest hands it: the focus's point with
-- one of look's own priorities.
local error, pairs, setmetatable, tostring, type = error, pairs, setmetatable, tostring, type
local floor, huge = math.floor, math.huge
local Enum = core.enum
module ("nextbot2.body.attention")

--- How much a thing draws the head, as IAttention's `SignificanceLevel` numbers them: `BORING` (0),
--- `INTERESTING` (1), `COMPELLING` (2) and `IRRESISTIBLE` (3), a `core.enum`.
---@type table
SIGNIFICANCE = Enum.New ("AttentionSignificance", 0, { "BORING", "INTERESTING", "COMPELLING", "IRRESISTIBLE" })

-- nb_body::look's priority for each significance, by name as look's config reads one
-- (IBody's LookAtPriorityType). MANDATORY is look's own: nothing attended to asks it.
local LOOK_PRIORITIES =
{
	[SIGNIFICANCE.BORING]       = "BORING",
	[SIGNIFICANCE.INTERESTING]  = "INTERESTING",
	[SIGNIFICANCE.COMPELLING]   = "IMPORTANT",
	[SIGNIFICANCE.IRRESISTIBLE] = "CRITICAL"
}

-- The level, from the method's caller, that an argument's refusal blames.
local CALLER = 3

--- What a head is asked to look at, and the one request it looks at.
---@class nextbot2.body.attention.Attention
local Attention = {}
Attention.__index = Attention

--- Makes an attention with nothing asked of it.
---@return nextbot2.body.attention.Attention attention
function New ()
	return setmetatable ({ requests = {}, focus = nil }, Attention)
end

local function CheckNumber (value, what, level)
	if type (value) ~= "number" then error ("attention: " .. what .. " is a number", level or CALLER) end

	return value
end

local function CheckKey (value)
	local key = CheckNumber (value, "a key", CALLER + 1)
	if key ~= floor (key) or key < 0 or key > 4294967295 then
		error ("attention: a key is a whole number from 0, not " .. tostring (key), CALLER)
	end

	return key
end

local function CheckPoint (x, y, z)
	CheckNumber (x, "x", CALLER + 1)
	CheckNumber (y, "y", CALLER + 1)
	CheckNumber (z, "z", CALLER + 1)
end

-- A request made or renewed: a key asked again takes all but how long it has waited. One
-- whose lifetime was over is gone, looked at since or not: asked again it starts anew, its
-- wait from now and the head no longer its own.
local function AskRequest (self, now, key, x, y, z, priority, expires, reason)
	local request = self.requests [key]
	if request and now >= request.until_ then
		request = nil
		if self.focus == key then self.focus = nil end
	end
	if not request then
		request = { key = key, since = now }
		self.requests [key] = request
	end
	request.x, request.y, request.z = x, y, z
	request.priority, request.until_, request.reason = priority, expires, reason
end

-- The live request under a key, one whose lifetime is not over at `now`.
local function FindRequest (self, now, key)
	local request = self.requests [key]
	if request and now < request.until_ then return request end
end

-- The request the head looks at: its focus while that lives and nothing more pressing is
-- asked, else the most pressing, the longest waiting first, then the lowest key.
local function PickFocus (self, now)
	local pressing
	for key, request in pairs (self.requests) do
		if now >= request.until_ then
			self.requests [key] = nil
		elseif not pressing or request.priority > pressing.priority
		or (request.priority == pressing.priority and (request.since < pressing.since
			or (request.since == pressing.since and request.key < pressing.key))) then
				pressing = request
			end
	end
	local held = self.focus and self.requests [self.focus]
	local chosen = pressing
	if held and pressing.priority <= held.priority then chosen = held end
	self.focus = chosen and chosen.key

	return chosen
end

--- Asks the head to look at a point for a time. A key asked again takes its new point,
--- priority and lifetime, loses its reason, and keeps how long it has waited; one whose
--- lifetime was over starts anew.
---@param now number The time, in seconds.
---@param key number What is looked at, a whole number from 0 (an entity's index).
---@param x number The point's x.
---@param y number The point's y.
---@param z number The point's z.
---@param priority number How pressing it is, a whole number; the higher takes the head.
---@param seconds number How long the request holds, more than 0.
---@return nil
function Attention:Track (now, key, x, y, z, priority, seconds)
	CheckNumber (now, "now")
	key = CheckKey (key)
	CheckPoint (x, y, z)
	CheckNumber (priority, "a priority")
	if priority ~= floor (priority) then
		error ("attention: a priority is a whole number, not " .. tostring (priority), 2)
	end
	CheckNumber (seconds, "a lifetime")
	if not (seconds > 0) then error ("attention: a lifetime is more than 0 seconds, not " .. tostring (seconds), 2) end
	AskRequest (self, now, key, x, y, z, priority, now + seconds, nil)
end

--- Drops a key's request at once, tracked or attended to.
---@param key number What was looked at.
---@return nil
function Attention:Forget (key)
	key = CheckKey (key)
	self.requests [key] = nil
	if self.focus == key then self.focus = nil end
end

--- What the head looks at now. It keeps its focus while that lives and nothing more
--- pressing is asked; else it takes the most pressing request, the longest waiting first.
---@param now number The time, in seconds.
---@return number? key What it looks at, or nothing with no request live.
---@return number? x The point's x.
---@return number? y The point's y.
---@return number? z The point's z.
function Attention:Focus (now)
	CheckNumber (now, "now")
	local chosen = PickFocus (self, now)
	if not chosen then return end

	return chosen.key, chosen.x, chosen.y, chosen.z
end

--- Makes the head aware of a thing until it is disregarded. It is a request with no
--- lifetime, as pressing as its significance; attending to a key again moves its point and
--- keeps how long the head has been aware of it.
---@param now number The time, in seconds.
---@param key number What is attended to, a whole number from 0 (an entity's index).
---@param x number The point's x.
---@param y number The point's y.
---@param z number The point's z.
---@param significance number One of `SIGNIFICANCE`.
---@param reason? string Why, which `LookRequest` hands on byte for byte.
---@return nil
function Attention:AttendTo (now, key, x, y, z, significance, reason)
	CheckNumber (now, "now")
	key = CheckKey (key)
	CheckPoint (x, y, z)
	CheckNumber (significance, "a significance")
	if not SIGNIFICANCE [significance] then
		error ("attention: a significance is one of SIGNIFICANCE, not " .. tostring (significance), 2)
	end
	if reason ~= nil and type (reason) ~= "string" then error ("attention: a reason is a string", 2) end
	AskRequest (self, now, key, x, y, z, significance, huge, reason)
end

--- Lets go of a thing the head attended to, at once.
---@param key number What was attended to.
---@return nil
function Attention:Disregard (key)
	self:Forget (CheckKey (key))
end

--- Whether the head is aware of a thing: it was attended to and not disregarded, or it is
--- tracked and its lifetime is not over.
---@param now number The time, in seconds.
---@param key number What is asked about.
---@return boolean aware
function Attention:IsAwareOf (now, key)
	CheckNumber (now, "now")

	return FindRequest (self, now, CheckKey (key)) ~= nil
end

--- How long the head has been aware of a thing.
---@param now number The time, in seconds.
---@param key number What is asked about.
---@return number? seconds Since it was first attended to or tracked, with no lapse since; nil when unaware.
function Attention:AwareFor (now, key)
	CheckNumber (now, "now")
	local request = FindRequest (self, now, CheckKey (key))
	if not request then return end

	return now - request.since
end

--- The focus as the head's arbiter takes it. Attention ranks as `Focus` does and hands
--- over a point with one of look's own priorities; it turns nothing itself.
---@param now number The time, in seconds.
---@return number? x The point's x, or nothing with no request live.
---@return number? y The point's y.
---@return number? z The point's z.
---@return string? priority Look's priority: `BORING`, `INTERESTING`, `IMPORTANT` or `CRITICAL`.
---@return string? reason Why it was attended to, or nil for a tracked request.
function Attention:LookRequest (now)
	CheckNumber (now, "now")
	local chosen = PickFocus (self, now)
	if not chosen then return end
	local significance = chosen.priority
	if significance < SIGNIFICANCE.BORING then significance = SIGNIFICANCE.BORING end
	if significance > SIGNIFICANCE.IRRESISTIBLE then significance = SIGNIFICANCE.IRRESISTIBLE end

	return chosen.x, chosen.y, chosen.z, LOOK_PRIORITIES [significance], chosen.reason
end
