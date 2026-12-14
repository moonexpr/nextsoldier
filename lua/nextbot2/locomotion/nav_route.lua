-- A route over a nav mesh for a walker that is not a NextBot (a bot player pressing keys), which
-- Path:Compute does not plan for: its areas found by graph.pathfinder, its points laid where one
-- area meets the next, for a path delegate (nextbot2.locomotion.path_delegate) to follow.
--
--   Plan(mesh, from, to, limits) -> the route's points ({ x, y, z } each, to last) and its areas
--     (ids, from's first), or nil where there is none; limits: climb, the most it rises from one
--     area onto the next where they meet, and drop, the most it falls
--
-- The mesh is the caller's port (MESH):
--   AreaAt(p)         the id of the area p stands in or over, or nil
--   Neighbors(id)     the ids of the areas it walks onto from id
--   Center(id)        id's centre, { x, y, z }
--   Closest(id, p)    the point of id nearest p, { x, y, z }
local Pathfinder = graph.pathfinder
local Distance = math.geometry.Distance
local error, ipairs, setmetatable, type = error, ipairs, setmetatable, type
module ("nextbot2.locomotion.nav_route")

-- What a mesh answers.
MESH = { "AreaAt", "Neighbors", "Center", "Closest" }

-- A step the walker cannot take (wetsands.navsearch's IMPASSABLE: negative, a dead end).
IMPASSABLE = -1

-- Where area a meets area b: the point of a nearest b's centre, and the point of b nearest that.
local function Portal (mesh, a, b)
	local exit = mesh:Closest (a, mesh:Center (b))
	return exit, mesh:Closest (b, exit)
end

-- The mesh as graph.pathfinder's graph: a step priced by the way between centres, refused where
-- the rise or fall where the areas meet is beyond the limits.
local Graph = {}
Graph.__index = Graph

function Graph:Neighbors (id) return self.mesh:Neighbors (id) end

function Graph:Cost (from, to, costSoFar)
	local mesh, limits = self.mesh, self.limits
	local exit, entry = Portal (mesh, from, to)
	local rise = entry.z - exit.z
	if rise > limits.climb or -rise > limits.drop then return IMPASSABLE end
	return costSoFar + Distance (mesh:Center (from), mesh:Center (to))
end

function Graph:Estimate (id, goal) return Distance (self.mesh:Center (id), self.mesh:Center (goal)) end

function Plan (mesh, from, to, limits)
	for _, method in ipairs (MESH) do
		if type (mesh [method]) ~= "function" then error ("a nav route's mesh has no " .. method, 2) end
	end
	local start, goal = mesh:AreaAt (from), mesh:AreaAt (to)
	if not (start and goal) then return nil end
	local areas = Pathfinder.Find (setmetatable ({ mesh = mesh, limits = limits }, Graph), start, goal)
	if not areas then return nil end
	local points = {}
	for i = 2, #areas do
		local exit, entry = Portal (mesh, areas [i - 1], areas [i])
		points [#points + 1] = exit
		points [#points + 1] = entry
	end
	points [#points + 1] = to
	return points, areas
end
