-- The haunted doll's rules: whether it is looked at, what each phase does next, and what the
-- server makes of a player's report that it sees the doll. Plain Lua with no GMod in it, so it
-- runs under LuaJIT alone (tests/lua/haunted_doll_rules_test.lua) and on both realms. A
-- position is anything with x, y and z: a Vector, or a plain table.
local Rules = {}

-------------------------------------------------------------------------------
-- Tunables

-- Stalking: how far from its prey it hides, and how long a new hiding place has to be noticed.
Rules.STALK_MIN, Rules.STALK_MAX = 1000, 2500
Rules.NOTICE_WINDOW = 8

-- Watched, it holds still this long (drawn between the two) before it vanishes.
Rules.WATCHED_COOLDOWN_MIN, Rules.WATCHED_COOLDOWN_MAX = 4, 9

-- Approaching: how fast its bursts are, in units a second, and how often it is heard.
Rules.APPROACH_SPEED = 420
Rules.WALK_SOUND_MIN, Rules.WALK_SOUND_MAX = 2, 4

-- The critical step: from CRITICAL_RANGE in it must not be noticed; at ATTACK_RANGE it strikes.
Rules.CRITICAL_RANGE, Rules.ATTACK_RANGE = 100, 50

-- Its blow takes this share of the health its prey has, and it gloats this long after.
Rules.ATTACK_SHARE = 0.5
Rules.ATTACK_PAUSE = 1

-- Retreating: how long it stays away before it stalks again.
Rules.RETREAT_COOLDOWN_MIN, Rules.RETREAT_COOLDOWN_MAX = 6, 12

-- Looked at: degrees added round a view, so the doll stops just before it comes on screen.
Rules.VIEW_MARGIN = 8
-- The server does not know a player's screen: it takes the widest common one.
Rules.SERVER_ASPECT = 16 / 9

-- Latency. The server keeps HISTORY_SPAN seconds of where the doll was; a player sees the
-- doll DRAW_DELAY behind what its client last heard (base_nextbot2's smoothing: DELAY in its
-- body/cl_smooth.lua); a doll found to have moved more than REWIND_TOLERANCE since a player
-- began seeing it is put back; and a player's claim to see it is believed when the server's own
-- test agrees within CLAIM_MARGIN degrees more.
Rules.HISTORY_SPAN = 1
Rules.DRAW_DELAY = 0.15
Rules.REWIND_TOLERANCE = 16
Rules.CLAIM_MARGIN = 15

-- Reports: a client sends two at least REPORT_SPACING apart, and says "I see it" again every
-- REPORT_REPEAT while it does, so one refused or lost is made good; the server hears up to
-- REPORTS_A_SECOND from one player, more than that sends, since a network bunches them.
Rules.REPORT_SPACING = 0.05
Rules.REPORT_REPEAT = 0.25
Rules.REPORTS_A_SECOND = 40

Rules.PHASE =
{
	STALKING = "stalking",
	APPROACHING = "approaching",
	RETREATING = "retreating",
	ATTACKING = "attacking"
}
local PHASE = Rules.PHASE

-------------------------------------------------------------------------------
-- Looked at

function Rules.Distance (a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return math.sqrt (dx * dx + dy * dy + dz * dz)
end

-- Whether point lies within halfAngle degrees of the way forward (a unit vector) looks from
-- eye. This is half of "looked at": the other half, a clear line to it, is a trace.
function Rules.InView (eye, forward, point, halfAngle)
	local dx, dy, dz = point.x - eye.x, point.y - eye.y, point.z - eye.z
	local length = math.sqrt (dx * dx + dy * dy + dz * dz)
	if length == 0 then return true end
	local dot = (dx * forward.x + dy * forward.y + dz * forward.z) / length
	return dot >= math.cos (math.rad (halfAngle))
end

-- The half angle of the cone round a whole view: out to its corners, which lie farther from
-- its centre than its sides, plus a margin. horizontalFov is the view's true width in degrees
-- and aspect its width over its height.
function Rules.ViewHalfAngle (horizontalFov, aspect, margin)
	local across = math.tan (math.rad (horizontalFov) / 2)
	local up = across / aspect
	return math.deg (math.atan (math.sqrt (across * across + up * up))) + margin
end

-- A player's fov setting (Player:GetFOV, which is for a 4:3 screen) as the true width of its
-- view on a screen of this aspect.
function Rules.WidescreenFov (fov, aspect)
	return math.deg (2 * math.atan (math.tan (math.rad (fov) / 2) * aspect / (4 / 3)))
end

-------------------------------------------------------------------------------
-- Bands, cooldowns, damage

function Rules.InStalkBand (distance)
	return distance >= Rules.STALK_MIN and distance <= Rules.STALK_MAX
end

-- A cooldown between low and high, by a draw r from 0 to 1.
function Rules.Cooldown (low, high, r) return low + (high - low) * r end

function Rules.AttackDamage (health)
	return math.max (1, health * Rules.ATTACK_SHARE)
end

-------------------------------------------------------------------------------
-- Phases

local NEXT =
{
	-- a hiding place nobody noticed in time: it comes
	[PHASE.STALKING] = function (situation)
		if situation.unnoticed then return PHASE.APPROACHING end
	end,
	-- noticed inside the gap, it flees; through the gap unnoticed, it strikes
	[PHASE.APPROACHING] = function (situation)
		if situation.watched then
			if situation.distance <= Rules.CRITICAL_RANGE then return PHASE.RETREATING end
		elseif situation.distance <= Rules.ATTACK_RANGE then
			return PHASE.ATTACKING
		end
	end,
	[PHASE.ATTACKING] = function (situation)
		if situation.struck then return PHASE.RETREATING end
	end,
	[PHASE.RETREATING] = function (situation)
		if situation.rested then return PHASE.STALKING end
	end
}

-- The phase that follows `phase` in this situation, or nil to stay in it.
function Rules.Next (phase, situation)
	local rule = NEXT [phase]
	if not rule then error ("the doll has no phase " .. tostring (phase), 2) end
	return rule (situation)
end

-- It moves only to approach, and only unwatched.
function Rules.MayMove (phase, watched)
	return phase == PHASE.APPROACHING and not watched
end

-- It teleports unwatched, or once it has been watched for its cooldown (now at vanishAt).
function Rules.MayTeleport (watched, now, vanishAt)
	return not watched or now >= vanishAt
end

-------------------------------------------------------------------------------
-- The server's history of where the doll was, by the server's own time

local History = {}
History.__index = History

function Rules.NewHistory (span)
	return setmetatable ({ span = span, times = {}, positions = {} }, History)
end

-- Where it is now; what is older than the span before this is let go.
function History:Record (now, position)
	local times, positions = self.times, self.positions
	times [#times + 1] = now
	positions [#positions + 1] = { x = position.x, y = position.y, z = position.z }
	while times [1] < now - self.span do
		table.remove (times,     1)
		table.remove (positions, 1)
	end
end

-- Where it was at a time: on the line between the two samples round it, the oldest held for a
-- time before that, the newest for one after; nil while nothing is held.
function History:At (time)
	local times, positions = self.times, self.positions
	local count = #times
	if count == 0 then return nil end
	if time <= times [1] then return positions [1] end
	if time >= times [count] then return positions [count] end
	for i = 2, count do
		if time <= times [i] then
			local a, b = positions [i - 1], positions [i]
			local t = (time - times [i - 1]) / (times [i] - times [i - 1])
			return { x = a.x + (b.x - a.x) * t, y = a.y + (b.y - a.y) * t, z = a.z + (b.z - a.z) * t }
		end
	end
end

-- Where it was from one time to another: at each end, and at every sample between.
function History:Between (from, to)
	local found = {}
	local first = self:At (from)
	if not first then return found end
	found [1] = first
	for i, time in ipairs (self.times) do
		if time > from and time < to then found [#found + 1] = self.positions [i] end
	end
	found [#found + 1] = self:At (to)
	return found
end

-------------------------------------------------------------------------------
-- A player's report that it sees the doll

-- When a player whose report arrives now began seeing what it reports: its latency ago, and
-- the delay its client draws the doll behind.
function Rules.SeenSince (now, latency, delay) return now - latency - delay end

-- Where the doll must be put back to, for a player seeing it since `since`: where it was then,
-- when it has moved more than tolerance from there to current; nil when it has not (it only
-- stops), or nothing is held.
function Rules.Rewind (history, since, current, tolerance)
	local held = history:At (since)
	if not held then return nil end
	if Rules.Distance (held, current) <= tolerance then return nil end
	return held
end

-- With several watchers, the one seeing it longest decides: every later one saw it there too.
function Rules.Earliest (sinces)
	local earliest
	for _, since in ipairs (sinces) do
		if not earliest or since < earliest then earliest = since end
	end
	return earliest
end

-- Whether a player's claim to see the doll is one the server's own view test supports: one of
-- the positions it held (its history's, over the time the claim covers) lies within the
-- player's view widened by margin degrees, with a clear line to it (clear (position): a trace).
function Rules.ClaimHolds (eye, forward, halfAngle, margin, positions, clear)
	for _, position in ipairs (positions) do
		if Rules.InView (eye, forward, position, halfAngle + margin) and clear (position) then return true end
	end
	return false
end

-- One player's reports, counted a second at a time: Admit (now) is false past REPORTS_A_SECOND.
local ReportCount = {}
ReportCount.__index = ReportCount

function Rules.NewReportCount (now)
	return setmetatable ({ from = now, heard = 0 }, ReportCount)
end

function ReportCount:Admit (now)
	if now - self.from >= 1 then self.from, self.heard = now, 0 end
	self.heard = self.heard + 1
	return self.heard <= Rules.REPORTS_A_SECOND
end

-------------------------------------------------------------------------------
-- A vanishing in plain view

-- Whether a doll a client holds frozen at `held` has vanished: the server's count of its
-- vanishings has changed, and its new place has arrived too (the two may come apart).
function Rules.HasVanished (countThen, countNow, held, current)
	return countNow ~= countThen and Rules.Distance (held, current) > Rules.REWIND_TOLERANCE
end

return Rules
