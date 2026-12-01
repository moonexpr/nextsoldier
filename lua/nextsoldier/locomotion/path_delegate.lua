-- A walker's path delegate: TF2's PathFollower for a body that is not a NextBot (a bot player
-- pressing keys). It follows a route the walker planned and hands each tick's point to the
-- walker, as PathFollower::Update hands its goal to ILocomotion::Approach; what it is steered
-- by (a jamb, a drop's ledge) and how it moves are the walker's locomotion's, so Path's own
-- interface stays the engine's.
--
-- The route (Route): a reached waypoint is passed, one round a corner only once stood on (as
-- near as the body arrives, nextsoldier.body.player_body's ARRIVE: the engine's route points
-- sit on area edges by walls, and leaving for the next from farther short cuts the corner);
-- the farthest of the next LOOKAHEAD in a clear line is made for; off the route's line with no
-- clear line to its waypoint, it is led back onto the line LINE_LEAD ahead, as TF2's follower
-- makes for a point ahead on its path; the last is held until reached. A clear line has a
-- floor all along it, not only room to pass (Footing says where the walker looks for it). No
-- nearer its waypoint by PROGRESS in STALL_TIME seconds, the walk has stalled.
--
--   New(points, walker) -> a delegate, walker answering WALKER:
--     Position()          where its feet are, { x, y, z }
--     Clear(from, to)     whether a straight walk from `from` to `to` is clear, over a floor
--     Steer(pos, point)   the point it makes for on its way from pos to point (its locomotion's)
--     Approach(point)     moves toward point this tick
--   delegate:Update(now) -> MOVING, REACHED or STUCK (the caller plans anew); Goal(); Done()
local abs, floor, max, min, sqrt = math.abs, math.floor, math.max, math.min, math.sqrt
local error, ipairs, setmetatable, type = error, ipairs, setmetatable, type
local HUGE = math.huge
local ARRIVE = nextsoldier.body.player_body.ARRIVE
module("nextsoldier.locomotion.path_delegate")

RADIUS = 48
ON = ARRIVE
LOOKAHEAD = 3
-- A waypoint is stood on within this much height either way (a TF2 crouch jump): one on an
-- area's edge lies below a bot already up the log it leads onto.
REACH_HEIGHT = 72
LINE_OFF = 16
LINE_LEAD = 48
PROGRESS = 32
STALL_TIME = 4
-- The floor under a straight walk is looked for this far apart, at most FOOTING_MAX times:
-- narrower than the narrowest beam walked (a 32-unit log).
FOOTING_SPACING = 24
FOOTING_MAX = 12

MOVING, REACHED, STUCK = "moving", "reached", "stuck"

-- What a walker answers.
WALKER = { "Position", "Clear", "Steer", "Approach" }

local function Distance(a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return sqrt(dx * dx + dy * dy + dz * dz)
end

local function Distance2D(a, b)
	local dx, dy = a.x - b.x, a.y - b.y
	return sqrt(dx * dx + dy * dy)
end

-- Whether a planned route is the engine's trivial path: two points, the first where the body
-- stands (within RADIUS of from) and the goal farther than near. Path:Compute builds one when
-- it finds no way, and walking it runs the body straight into whatever lies between: it stands
-- for no route.
function Trivial(points, from, near)
	return #points == 2 and Distance(points[1], from) <= RADIUS and Distance(points[1], points[2]) > near
end

-- Where the floor under a straight walk from `from` to `to` is looked for: points between the
-- ends, evenly, FOOTING_SPACING apart (or fewer and wider, FOOTING_MAX at most), each at the
-- line's height there.
function Footing(from, to)
	local count = min(FOOTING_MAX, floor(Distance(from, to) / FOOTING_SPACING) - 1)
	local points = {}
	for i = 1, count do
		local t = i / (count + 1)
		points[i] = { x = from.x + (to.x - from.x) * t, y = from.y + (to.y - from.y) * t, z = from.z + (to.z - from.z) * t }
	end
	return points
end

-------------------------------------------------------------------------------
-- The route followed

local Walk = {}
Walk.__index = Walk

-- points: the route's waypoints, { x, y, z } each, in order.
function Route(points)
	return setmetatable({ points = points, index = 1 }, Walk)
end

-- The point LINE_LEAD beyond pos's along the line from a to b (at most b), across the ground
-- and at the line's height there; nil when pos stands within LINE_OFF of the line.
local function Lead(pos, a, b)
	local dx, dy = b.x - a.x, b.y - a.y
	local length = sqrt(dx * dx + dy * dy)
	if length == 0 then return nil end
	local along = ((pos.x - a.x) * dx + (pos.y - a.y) * dy) / length
	local off = abs((pos.x - a.x) * dy - (pos.y - a.y) * dx) / length
	if off <= LINE_OFF then return nil end
	local u = min(1, max(0, along + LINE_LEAD) / length)
	return { x = a.x + dx * u, y = a.y + dy * u, z = a.z + (b.z - a.z) * u }
end

-- The waypoint to make for from pos, or nil once the last is reached; off the route's line
-- with no clear line to it, the lead back onto the line. canWalk(point): a straight walk there
-- is clear.
function Walk:Next(pos, canWalk)
	local points, index = self.points, self.index
	while index <= #points do
		local point = points[index]
		local distance = abs(pos.z - point.z) <= REACH_HEIGHT and Distance2D(pos, point) or HUGE
		local passed = distance <= ON or (distance <= RADIUS and (index == #points or canWalk(points[index + 1])))
		if not passed then break end
		index = index + 1
	end
	if index <= #points then
		for k = min(#points, index + LOOKAHEAD), index + 1, -1 do
			if canWalk(points[k]) then
				index = k
				break
			end
		end
	end
	self.index = index
	local point = points[index]
	if index > 1 and point then
		local lead = Lead(pos, points[index - 1], point)
		if lead and not canWalk(point) then return lead end
	end
	return point
end

-- Whether the walk has stalled at pos by now: no nearer its waypoint by PROGRESS in
-- STALL_TIME seconds, counted afresh from each new waypoint.
function Walk:Stalled(pos, now)
	local point = self.points[self.index]
	if not point then return false end
	local distance = Distance(pos, point)
	if self.bestIndex ~= self.index or distance <= self.best - PROGRESS then
		self.bestIndex, self.best, self.bestAt = self.index, distance, now
	end
	return now - self.bestAt >= STALL_TIME
end

function Walk:Done() return self.index > #self.points end

-------------------------------------------------------------------------------
-- The delegate

local PathDelegate = {}
PathDelegate.__index = PathDelegate

-- A delegate following points for walker, refused where walker does not answer WALKER.
function New(points, walker)
	for _, method in ipairs(WALKER) do
		if type(walker[method]) ~= "function" then error("a path delegate's walker has no " .. method, 2) end
	end
	return setmetatable({ route = Route(points), walker = walker, goal = nil }, PathDelegate)
end

-- One tick (PathFollower::Update): stalled, STUCK; the route over, REACHED; else its walker
-- steers toward the point it makes for and approaches where that leads, MOVING.
function PathDelegate:Update(now)
	local walker, route = self.walker, self.route
	local pos = walker:Position()
	if route:Stalled(pos, now) then return STUCK end
	local point = route:Next(pos, function(q) return walker:Clear(pos, q) end)
	self.goal = point
	if not point then return REACHED end
	walker:Approach(walker:Steer(pos, point))
	return MOVING
end

-- The point it makes for (before its walker steers), or nil.
function PathDelegate:Goal() return self.goal end

function PathDelegate:Done() return self.route:Done() end
