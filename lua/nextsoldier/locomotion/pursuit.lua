-- How a soldier's path is kept to its goal, by one of three modes, each a
-- tool for its own job:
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
local error, huge, min, tostring = error, math.huge, math.min, tostring
module ("nextsoldier.locomotion.pursuit")

-- The most a chased target is led by: where it will be this far ahead.
LEAD_MAX = 0.5

-- Each mode: its goal tolerance (how near is there), its path's lookahead
-- (how far ahead it steers: farther cuts corners), how far its goal may move
-- and how old its path may grow before it is made again, whether a new
-- path draws its eyes along its way, and, for a chase, how near and how
-- level its target must be to be approached straight on.
MODES = {
	chase = {
		tolerance = 32,
		lookahead = 300,
		repathDistance = 32,
		repathAge = 0.5,
		looksAhead = false,
		direct = 150,
		directRise = 18,
	},
	follow = {
		tolerance = 20,
		lookahead = 300,
		repathDistance = 64,
		repathAge = 2,
		looksAhead = true,
	},
	precise = {
		tolerance = 4,
		lookahead = 16,
		repathDistance = 8,
		repathAge = huge,
		looksAhead = true,
	},
}

-- The mode named, or an error for a name not one of the three.
function Mode (name)
	local mode = MODES[name]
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

-- Whether a path is made again, its goal having moved `moved` since it was
-- made and it being `age` old.
function Repaths (mode, moved, age)
	return moved > mode.repathDistance or age > mode.repathAge
end

-- Whether a chaser goes straight at its target, `distance` away and `rise`
-- above it (below, negative), rather than along its path.
function Direct (mode, distance, rise)
	local direct = mode.direct
	if not direct then return false end
	return distance <= direct and rise <= mode.directRise and -rise <= mode.directRise
end
