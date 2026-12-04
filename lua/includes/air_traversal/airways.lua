-- A flyer's routes over a map's air nodes, as HL2's navigator flies its flyers over them: the
-- graph's NODE_AIR nodes (foundation.nodegraph, as the nodegraph feature lays them or a mapper's
-- info_node_air) and the links its hull flies (CAP_MOVE_FLY in a link's moves for that hull), a
-- route found over them by graph.pathfinder from the air node nearest the flyer to the one
-- nearest its goal. Whether it can fly straight from one point to another is the caller's to
-- trace (reach(a, b)); positions are plain { x, y, z } tables.
--
--   New(graph, hull) -> airways over a decoded graph: Count(), Nearest(p, reach), Route(from, to,
--     reach) -> the points to fly through, the goal last ({ to } when it can fly there straight),
--     or nil for no route
--   Course(airways) -> a course (airways may be nil): Toward(pos, goal, now, reach) -> the point to
--     steer at now, the route's next, reached within WAYPOINT_REACH, planned again once the goal
--     has moved REPLAN_DISTANCE, at most each REPLAN_INTERVAL; the goal itself with no route;
--     Replan() -> its route planned again at the next Toward, however near the goal or soon
local Graph = nodegraph
local Pathfinder = graph.pathfinder
local error, ipairs, setmetatable, sort, sqrt = error, ipairs, setmetatable, table.sort, math.sqrt
module ("air_traversal.airways")

-- ProgressFlyPath's strict point tolerance, as CNPC_BaseScanner::OverridePathMove passes it.
WAYPOINT_REACH = 64
-- How far its goal moves before its course is planned again, and how often at most (this port's
-- own: HL2's navigator plans again as its goal entity moves).
REPLAN_DISTANCE, REPLAN_INTERVAL = 128, 1
-- How many of the air nodes nearest a point it tries to reach, nearest first, before it gives up.
NEAREST_TRIES = 8

local function Distance (a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return sqrt (dx * dx + dy * dy + dz * dz)
end

local Airways = {}
Airways.__index = Airways

function New (graph, hull)
	-- foundation's nodegraph names air nodes and the fly move from moonexpr/foundation#1 on; one
	-- older would read every node and link as nothing, so its graph is refused, not read wrong
	if Graph.NODE_AIR == nil or Graph.CAP_MOVE_FLY == nil then
		error ("air_traversal.airways: foundation's nodegraph has no NODE_AIR or CAP_MOVE_FLY", 2)
	end
	local positions, index = {}, {}
	for i, node in ipairs (graph.nodes) do
		if node.type == Graph.NODE_AIR then
			positions [#positions + 1] = node.pos
			index [i] = #positions
		end
	end
	local neighbors = {}
	for i = 1, #positions do neighbors [i] = {} end
	for _, link in ipairs (graph.links) do
		local a, b = index [link.a], index [link.b]
		if a and b and link.moves [hull] == Graph.CAP_MOVE_FLY then
			neighbors [a] [#neighbors [a] + 1] = b
			neighbors [b] [#neighbors [b] + 1] = a
		end
	end
	return setmetatable ({ positions = positions, neighbors = neighbors }, Airways)
end

function Airways:Count () return #self.positions end

-- graph.pathfinder's port over its nodes.
function Airways:Neighbors (node) return self.neighbors [node] end
function Airways:Cost (from, to, costSoFar) return costSoFar + Distance (self.positions [from], self.positions [to]) end
function Airways:Estimate (node, goal) return Distance (self.positions [node], self.positions [goal]) end

-- The air node nearest p that reach(p, its position) says it can fly to straight, of the
-- NEAREST_TRIES nearest; or nil.
function Airways:Nearest (p, reach)
	local order = {}
	for i = 1, #self.positions do order [i] = i end
	local positions = self.positions
	sort (order, function (x, y)
		local dx, dy = Distance (p, positions [x]), Distance (p, positions [y])
		if dx ~= dy then return dx < dy end
		return x < y
	end)
	for i = 1, #order < NEAREST_TRIES and #order or NEAREST_TRIES do
		if reach (p, positions [order [i]]) then return order [i] end
	end
	return nil
end

function Airways:Route (from, to, reach)
	if reach (from, to) then return { to } end
	local start, goal = self:Nearest (from, reach), self:Nearest (to, reach)
	if not (start and goal) then return nil end
	local nodes = start == goal and { start } or Pathfinder.Find (self, start, goal)
	if not nodes then return nil end
	local points = {}
	for i, node in ipairs (nodes) do points [i] = self.positions [node] end
	points [#points + 1] = to
	return points
end

-------------------------------------------------------------------------------
-- A course along a route

local CourseClass = {}
CourseClass.__index = CourseClass

function Course (airways)
	return setmetatable ({ airways = airways, route = nil, goal = nil, plannedAt = nil, next = 1 }, CourseClass)
end

function CourseClass:Replan ()
	self.goal, self.plannedAt = nil, nil
end

function CourseClass:Toward (pos, goal, now, reach)
	if not self.airways then return goal end
	local moved = self.goal == nil or Distance (self.goal, goal) > REPLAN_DISTANCE
	local due = self.plannedAt == nil or now - self.plannedAt >= REPLAN_INTERVAL
	if moved and due then
		self.route, self.goal, self.plannedAt, self.next = self.airways:Route (pos, goal, reach), goal, now, 1
	end
	local route = self.route
	if not route then return goal end
	while self.next < #route and Distance (pos, route [self.next]) <= WAYPOINT_REACH do self.next = self.next + 1 end
	-- its last point is the goal as it was planned; the goal as it is now, once there
	if self.next == #route then return goal end
	return route [self.next]
end
