-- What a head attends to, the Lua twin of native/src/nb_attention/attention.rs: a
-- server with NextSoldier's binary has the native one at this global, which
-- keeps this contract, and this file is not loaded there (sh_init.lua).
--
-- Every caller that wants a bot to look at something passes a point with a
-- lifetime and a priority, keyed by what it is (an entity's index); tracking
-- an entity is passing its point again while it is wanted. The head keeps its
-- focus for that focus's lifetime, renewed or not, and only something more
-- pressing (a higher priority) takes it before then: equals wait their turn,
-- so the head never flickers between them. A focus that lapses goes to the
-- most pressing request left, the one waiting longest first (then the
-- lowest key). It decides only where to look; the clients turn the head.
--
--   New() -> attention
--   attention:Track(now, key, x, y, z, priority, seconds): key a whole number
--     from 0, priority a whole number, seconds more than 0; a key asked again
--     takes its new point, priority and lifetime and keeps how long it waited
--   attention:Forget(key): dropped at once (it is gone)
--   attention:Focus(now) -> key, x, y, z, or nothing
local error, floor, pairs, setmetatable, tostring, type = error, math.floor, pairs, setmetatable, tostring, type
module ("nextbot2.body.attention")

local Attention = {}
Attention.__index = Attention

function New ()
	return setmetatable ({ requests = {}, focus = nil }, Attention)
end

local function Number (value, what)
	if type (value) ~= "number" then error ("attention: " .. what .. " is a number", 3) end
	return value
end

local function Key (value)
	local key = Number (value, "a key")
	if key ~= floor (key) or key < 0 or key > 4294967295 then
		error ("attention: a key is a whole number from 0, not " .. tostring (key), 3)
	end
	return key
end

function Attention:Track (now, key, x, y, z, priority, seconds)
	Number (now, "now")
	key = Key (key)
	Number (x, "x") Number (y, "y") Number (z, "z")
	Number (priority, "a priority")
	if priority ~= floor (priority) then error ("attention: a priority is a whole number, not " .. tostring (priority), 2) end
	Number (seconds, "a lifetime")
	if not (seconds > 0) then error ("attention: a lifetime is more than 0 seconds, not " .. tostring (seconds), 2) end
	local request = self.requests [key]
	if request then
		request.x, request.y, request.z = x, y, z
		request.priority, request.until_ = priority, now + seconds
	else
		self.requests [key] = { key = key, x = x, y = y, z = z, priority = priority, until_ = now + seconds, since = now }
	end
end

function Attention:Forget (key)
	key = Key (key)
	self.requests [key] = nil
	if self.focus == key then self.focus = nil end
end

function Attention:Focus (now)
	Number (now, "now")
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
	if not chosen then return end
	return chosen.key, chosen.x, chosen.y, chosen.z
end
