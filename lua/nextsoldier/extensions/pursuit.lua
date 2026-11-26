-- How a soldier's path is kept to its goal, by one of three modes, each a
-- tool for its own job (Path makes a follower for each: extensions/path.lua):
--   chase    a moving target: led to where it is going, the path made again
--            often, and approached straight on once close on level ground
--            (as TF2's ChasePath)
--   follow   a goal that stands, or nearly: the path made again only when
--            the goal moves well away or the path grows old
--   precise  a spot to stand on exactly, over complex geometry: through a
--            doorway, a small gap or a window; the path ends within a few
--            units of its goal, cuts no corners, and is kept until the goal
--            moves at all
-- Points are tables of x, y, z; distances in units, times in seconds.
local error, huge, max, min, pairs, setmetatable, tostring = error, math.huge, math.max, math.min, pairs, setmetatable,
	tostring
module ("nextsoldier.extensions.pursuit")

-- The most a chased target is led by: where it will be this far ahead.
LEAD_MAX = 0.5

-- After a path finds no way to its goal, no other is computed for that goal
-- for this long a unit of the distance to it, as TF2's ChasePath waits
-- (NextBotChasePath.h, 0.005 × range), but never longer than FAIL_WAIT_MAX:
-- a follow's goal across the map would else be held for many seconds.
FAIL_WAIT = 0.005
FAIL_WAIT_MAX = 2

-- A search is bounded, so a goal it cannot reach does not drain every area reachable from
-- its start, each a Lua cost call (PERFORMANCE §1.3): it gives up on a route that has cost
-- more than SEARCH_SPAN times the straight distance to its goal, and never less than
-- SEARCH_MIN (TF2's maxPathLength, made relative). A goal farther than GOAL_SNAP from any nav
-- area is not searched at all.
SEARCH_SPAN, SEARCH_MIN = 4, 4096
-- And on what it does: it prices at most SEARCH_LINKS links, past which each is refused and the
-- path is made to the area nearest its goal it reached, so no one search takes a tick whole
-- (PERFORMANCE §3.2). A chase made again within a second walks on from nearer.
SEARCH_LINKS = 3000
GOAL_SNAP = 128

-- A walker's path ages out at its mode's repathAge times its own scale, from 1 up to
-- 1 + AGE_JITTER, so walkers made together (a respawn wave) do not all repath on one update,
-- as TF2's bots replan every 1 to 2 seconds (PERFORMANCE §2.2 #10).
AGE_JITTER = 0.25
local AGE_PHASES = 8

-- Each mode: its goal tolerance (how near is there), its path's lookahead
-- (how far ahead it steers: farther cuts corners), how far its goal may move
-- (at least repathDistance, else that share of the distance to it, TF2's
-- ChasePath tolerance) and how old its path may grow before it is made
-- again, how young a path is never made again (repathInterval, TF2's
-- ChasePath throttle), whether a new path draws its eyes along its way, and,
-- for a chase, how near and how level its target must be to be approached
-- straight on.
MODES =
{
	chase =
	{
		tolerance = 32,
		lookahead = 300,
		repathDistance = 32,
		repathShare = 0.33,
		repathAge = 0.5,
		repathInterval = 0.5,
		looksAhead = false,
		direct = 150,
		directRise = 18
	},
	follow =
	{
		tolerance = 20,
		lookahead = 300,
		repathDistance = 64,
		repathShare = 0,
		repathAge = 2,
		repathInterval = 0,
		looksAhead = true
	},
	precise =
	{
		tolerance = 4,
		lookahead = 16,
		repathDistance = 8,
		repathShare = 0,
		repathAge = huge,
		repathInterval = 0,
		looksAhead = true
	}
}

-- Each mode knows its own name (the follower Path makes for it).
for name, mode in pairs (MODES) do mode.name = name end

-- The mode named, or an error for a name not one of the three.
function Mode (name)
	local mode = MODES [name]
	if not mode then error ("no pursuit mode " .. tostring (name), 2) end
	return mode
end

-- Where to chase a target at `at` moving at `velocity`, `distance` away from
-- a chaser that moves at `speed`: led by the time it takes to get there, at
-- most LEAD_MAX, along the ground (a jump or a fall is not led).
function Lead (at, velocity, distance, speed)
	local lead = min (distance / speed, LEAD_MAX)
	return { x = at.x + velocity.x * lead, y = at.y + velocity.y * lead, z = at.z }
end

-- Whether a goal has moved away from the one a path was made for: `moved`
-- from it, `distance` from the walker.
function Away (mode, moved, distance)
	return moved > max (mode.repathDistance, mode.repathShare * distance)
end

-- How long no path is computed again for a goal `distance` away that none
-- reached.
function FailWait (distance)
	return min (FAIL_WAIT * distance, FAIL_WAIT_MAX)
end

-- The most a route to a goal `distance` away may cost before the search gives it up.
function SearchBound (distance)
	return max (SEARCH_MIN, SEARCH_SPAN * distance)
end

-- What becomes of a walker's path when asked for one in `mode`:
--   "keep"    followed as it is
--   "retune"  the same goal by another mode: its lookahead and tolerance set
--             to the mode's, nothing computed
--   "plan"    computed again
-- `path` is what is known of the one it has: `valid`, the `mode` it was made
-- in, how far its goal has `moved` since, the `distance` from the walker to
-- the goal, its `age`, and whether a computation for it lately found no way
-- (`failing`: its FailWait not out), and, if it has one, its own `ageScale`
-- (AgeScale). A failed goal is held until the wait is out or the goal moves
-- away; a valid path is never made again younger than its mode's
-- repathInterval.
function Decide (mode, path)
	local away = Away (mode, path.moved, path.distance)
	if path.failing and not away then return "keep" end
	if not path.valid then return "plan" end
	if path.mode ~= mode then return away and "plan" or "retune" end
	if path.age < mode.repathInterval then return "keep" end
	if away or path.age > mode.repathAge * (path.ageScale or 1) then return "plan" end
	return "keep"
end

-- What the path searches of one tick may spend together, shared by every walker: a search starts
-- only while the tick has spent less, the tick's first always, so a wave of repaths (a respawn
-- wave, a squad's new goal) spreads over ticks rather than taking one whole (PERFORMANCE §3.2: a
-- spike, not the steady cost, is what a player feels). A walker refused keeps the path it has and
-- asks again next tick. Seconds; 0 or less, no limit.
PATH_BUDGET = 0.002

local Budget = {}
Budget.__index = Budget

-- NewBudget(seconds) -> a tick's budget: Allows(tick), Spend(tick, seconds); a new tick starts
-- it afresh.
function NewBudget (seconds)
	return setmetatable ({ seconds = seconds or PATH_BUDGET, tick = nil, spent = 0 }, Budget)
end

local function Turn (budget, tick)
	if budget.tick ~= tick then budget.tick, budget.spent = tick, 0 end
end

-- Whether a search may start in `tick`.
function Budget:Allows (tick)
	Turn (self, tick)
	return self.seconds <= 0 or self.spent < self.seconds
end

-- A search of `seconds` spent in `tick`.
function Budget:Spend (tick, seconds)
	Turn (self, tick)
	self.spent = self.spent + seconds
end

-- A walker's scale on its paths' age limit, from its index (an entity's): one of
-- AGE_PHASES steps from 1 to 1 + AGE_JITTER.
function AgeScale (index)
	return 1 + AGE_JITTER * (index % AGE_PHASES) / AGE_PHASES
end

-- Whether a chaser goes straight at its target, `distance` away and `rise`
-- above it (below, negative), rather than along its path.
function Direct (mode, distance, rise)
	local direct = mode.direct
	if not direct then return false end
	return distance <= direct and rise <= mode.directRise and -rise <= mode.directRise
end
