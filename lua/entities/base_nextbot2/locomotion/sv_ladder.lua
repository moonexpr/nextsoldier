-- What of a ladder climb is the walker's (sv_locomotion holds it): when it may
-- mount a ladder, and its climb along the points the ladder gives
-- (ladder:GetClimbPoints, the navmesh extension's), as a curve walked at a
-- player's ladder speed. GMod's locomotion takes hold of a ladder a
-- PathFollower reaches, and never moves up it, so the climb is moved here.
local Polyline, Curve = math.polyline, math.curve

local _M = {}
setfenv (1, _M)

-- Path::SegmentType's ladder moves (NextBotPath.h).
UP, DOWN = 4, 5
-- A player's speed on a ladder (HL2's MAX_CLIMB_SPEED).
SPEED = 200
-- A climb begins this near the move's waypoint, which the engine sets 32 out
-- from the ladder on the walker's side: before its follower takes hold of the
-- ladder, or, going down, passes the waypoint by (about 11 short of it).
REACH = 32
-- How far above the lip its feet cross it.
LIP = 2

-- Whether a walker of this height at `from` may start the ladder move whose
-- waypoint is `waypoint`: within REACH of it, across, on its floor.
function CanMount (from, waypoint, height)
	local dx, dy = waypoint.x - from.x, waypoint.y - from.y
	if dx * dx + dy * dy > REACH * REACH then return false end
	local dz = from.z - waypoint.z
	return dz > -height and dz < height
end

-- Its climb along the points: a math.curve by share of their length, and its
-- duration at SPEED (beside it: on a server the curve is a native userdata,
-- which takes no fields of ours).
function Climb (points)
	local line = Polyline.New (points)
	local length = line:Length ()
	return Curve.New (function (t) return line:PointAt (length * t) end), length / SPEED
end

return _M
