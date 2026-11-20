-- The world a sandbox player reads (nextsoldier.player.sandbox's WORLD), from GMod's nav mesh
-- and its traces: the hiding spots of every area, its open ground (the middle of each area wide
-- enough for a base), routes planned over the areas with
-- graph.pathfinder (NavAreaBuildPath's A*: from area to adjacent area, by the distance between
-- their centres, no rise past a jump; and through the map's teleporters, from each area a
-- teleporter's box covers to the area of its exit), and whether a player's hull swept straight
-- along a walk hits anything. A route through a teleporter has its entry (marked `teleport`)
-- then its exit, as nextsoldier.locomotion.route_walk walks one. New takes GMod's libraries, so
-- the composition root (nextsoldier/sh_init.lua) gives it the game's and a test its fakes:
--   navmesh (GetAllNavAreas, GetNearestNavArea, FindInBox), util (TraceHull), Vector, random
--   (math.random), mask (what a player collides with), maxRise (the highest step up between
--   areas it takes), teleports() (the map's teleporters now: nextsoldier.world.teleports' Links)
local Pathfinder = graph.pathfinder
local Distance = math.geometry.Distance
local ipairs = ipairs
module ("nextsoldier.player.sandbox.navmesh")

-- A standing player's hull, from the height of a step it walks up (so stairs are no wall).
HULL_MINS = { x = -16, y = -16, z = 18 }
HULL_MAXS = { x = 16, y = 16, z = 72 }

function New (libs)
	local navmesh, util, Vector = libs.navmesh, libs.util, libs.Vector
	local mins = Vector (HULL_MINS.x, HULL_MINS.y, HULL_MINS.z)
	local maxs = Vector (HULL_MAXS.x, HULL_MAXS.y, HULL_MAXS.z)
	local world = {}

	-- read once there are any: a mesh loaded or generated after the map has none before
	local spots
	function world.HidingSpots ()
		if spots and #spots > 0 then return spots end
		spots = {}
		for _, area in ipairs (navmesh.GetAllNavAreas ()) do
			for _, spot in ipairs (area:GetHidingSpots () or {}) do spots [#spots + 1] = spot end
		end
		return spots
	end

	-- whether b is one of a's adjacent areas
	local function Adjacent (a, b)
		for _, other in ipairs (a:GetAdjacentAreas ()) do
			if other == b then return true end
		end
		return false
	end

	-- area -> the teleporters its box covers: { to (the exit's area), link }s, read afresh for
	-- each route (a teleporter is enabled and disabled as a round goes)
	local function Sends ()
		local sends = {}
		for _, link in ipairs (libs.teleports and libs.teleports () or {}) do
			local to = navmesh.GetNearestNavArea (link.exit)
			if to then
				for _, area in ipairs (navmesh.FindInBox (link.mins, link.maxs) or {}) do
					sends [area] = sends [area] or {}
					sends [area] [#sends [area] + 1] = { to = to, link = link }
				end
			end
		end
		return sends
	end

	-- the teleporter that takes a route from area a to area b, b not adjacent to a
	local function Teleporter (sends, a, b)
		if Adjacent (a, b) then return nil end
		for _, send in ipairs (sends [a] or {}) do
			if send.to == b then return send.link end
		end
		return nil
	end

	local function Areas (sends)
		local areas = {}
		function areas:Neighbors (area)
			local neighbors = {}
			for _, other in ipairs (area:GetAdjacentAreas ()) do neighbors [#neighbors + 1] = other end
			for _, send in ipairs (sends [area] or {}) do neighbors [#neighbors + 1] = send.to end
			return neighbors
		end
		function areas:Cost (from, to, costSoFar)
			local link = Teleporter (sends, from, to)
			-- through a teleporter: the walk to its entry, the rest instant
			if link then return costSoFar + Distance (from:GetCenter (), link.entry) end
			if from:ComputeAdjacentConnectionHeightChange (to) > libs.maxRise then return -1 end
			return costSoFar + from:GetCenter ():Distance (to:GetCenter ())
		end
		function areas:Estimate (area, goal) return area:GetCenter ():Distance (goal:GetCenter ()) end
		return areas
	end

	-- from, then the nearest point of each area after the first to the point before it (or a
	-- teleporter's entry and exit, where the route takes one), then goal
	function world.PlanRoute (from, goal)
		local start, finish = navmesh.GetNearestNavArea (from), navmesh.GetNearestNavArea (goal)
		if not (start and finish) then return nil end
		local sends = Sends ()
		local route = Pathfinder.Find (Areas (sends), start, finish)
		if not route then return nil end
		local points = { from }
		for i = 2, #route do
			local link = Teleporter (sends, route [i - 1], route [i])
			if link then
				points [#points + 1] = link.entry
				points [#points + 1] = link.exit
			else
				points [#points + 1] = route [i]:GetClosestPointOnArea (points [#points])
			end
		end
		points [#points + 1] = goal
		return points
	end

	-- the middle of each area at least width across both ways, where a base fits
	function world.OpenGround (width)
		local open = {}
		for _, area in ipairs (navmesh.GetAllNavAreas ()) do
			if area:GetSizeX () >= width and area:GetSizeY () >= width then open [#open + 1] = area:GetCenter () end
		end
		return open
	end

	function world.CanWalk (from, to)
		return not util.TraceHull ({ start = from, endpos = to, mins = mins, maxs = maxs, mask = libs.mask }).Hit
	end

	world.Random = libs.random
	return world
end
