-- The world a sandbox player reads (nextsoldier.player.sandbox's WORLD), from GMod's nav mesh
-- and its traces: the hiding spots of every area, routes planned over the areas with
-- graph.pathfinder (NavAreaBuildPath's A*: from area to adjacent area, by the distance between
-- their centres, no rise past a jump), and whether a player's hull swept straight along a walk
-- hits anything. New takes GMod's libraries, so the composition root (nextsoldier/sh_init.lua)
-- gives it the game's and a test its fakes:
--   navmesh (GetAllNavAreas, GetNearestNavArea), util (TraceHull), Vector, random (math.random),
--   mask (what a player collides with), maxRise (the highest step up between areas it takes)
local Pathfinder = graph.pathfinder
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

	local areas = {}
	function areas:Neighbors (area) return area:GetAdjacentAreas () end
	function areas:Cost (from, to, costSoFar)
		if from:ComputeAdjacentConnectionHeightChange (to) > libs.maxRise then return -1 end
		return costSoFar + from:GetCenter ():Distance (to:GetCenter ())
	end
	function areas:Estimate (area, goal) return area:GetCenter ():Distance (goal:GetCenter ()) end

	-- from, then the nearest point of each area after the first to the point before it, then goal
	function world.PlanRoute (from, goal)
		local start, finish = navmesh.GetNearestNavArea (from), navmesh.GetNearestNavArea (goal)
		if not (start and finish) then return nil end
		local route = Pathfinder.Find (areas, start, finish)
		if not route then return nil end
		local points = { from }
		for i = 2, #route do points [#points + 1] = route [i]:GetClosestPointOnArea (points [#points]) end
		points [#points + 1] = goal
		return points
	end

	function world.CanWalk (from, to)
		return not util.TraceHull ({ start = from, endpos = to, mins = mins, maxs = maxs, mask = libs.mask }).Hit
	end

	world.Random = libs.random
	return world
end
