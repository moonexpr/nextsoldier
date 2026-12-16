-- Where to retreat from a threat over a nav mesh, for a walker that plans in Lua (a bot player):
-- L4D2's RetreatPathBuilder (SurvivorLegsRetreat). Dijkstra out from where it stands, since the
-- goal is not known: the reachable area farthest from the threat is the goal, and the walk there
-- the cheapest by its length, its climbs and how near the threat it passes.
--
--   PlanRetreat(mesh, from, threat, range, limits) -> the goal's point (the area's centre) and the walk's
--     areas (ids, from's first), or nil where the mesh has nowhere to go: the areas within range of
--     from, never the threat's own area nor one beyond the threat (on its far side from the
--     walker: that way lies through it), each step held to limits.climb, the most it rises from
--     one area onto the next where they meet, and limits.drop, the most it falls
--
-- The mesh is the caller's port (MESH):
--   AreaAt(p)         the id of the area p stands in or over, or nil
--   Neighbors(id)     the ids of the areas it walks onto from id
--   Center(id)        id's centre, { x, y, z }
--   Closest(id, p)    the point of id nearest p, { x, y, z }
local Heap = tree.heap
local Geometry = math.geometry
local Distance, Distance2D, ClosestOnSegment = Geometry.Distance, Geometry.Distance2D, Geometry.ClosestOnSegment
local error, ipairs, type, abs = error, ipairs, type, math.abs
module ("nextbot2.locomotion.retreat_search")

-- What a mesh answers.
MESH = { "AreaAt", "Neighbors", "Center", "Closest" }

-- A step within DANGER_RANGE of the threat costs DANGER_WEIGHT at the threat, falling off to
-- nothing at the range (L4D2's maxThreatRange and dangerDensity); each unit of height a step
-- climbs or drops costs CLIMB_WEIGHT (its climbCost: it keeps its level).
DANGER_RANGE, DANGER_WEIGHT, CLIMB_WEIGHT = 500, 1000, 10

-- Where area a meets area b: the point of a nearest b's centre, and the point of b nearest that.
local function AreaPortal (mesh, a, b)
	local exit = mesh:Closest (a, mesh:Center (b))
	return exit, mesh:Closest (b, exit)
end

-- The danger of the step from a to b: by its point nearest the threat.
local function StepDanger (a, b, threat)
	local range = Distance2D (ClosestOnSegment (threat, a, b), threat)
	if range >= DANGER_RANGE then return 0 end
	return DANGER_WEIGHT * (1 - range / DANGER_RANGE)
end

-- Whether p lies beyond the threat from the walker: on the far side of the plane through the
-- threat facing the walker.
local function BeyondThreat (p, threat, toward)
	return (p.x - threat.x) * toward.x + (p.y - threat.y) * toward.y > 0
end

function PlanRetreat (mesh, from, threat, range, limits)
	for _, method in ipairs (MESH) do
		if type (mesh [method]) ~= "function" then error ("a retreat's mesh has no " .. method, 2) end
	end
	local start = mesh:AreaAt (from)
	if not start then return nil end
	local threatArea = mesh:AreaAt (threat)
	local toward = { x = threat.x - from.x, y = threat.y - from.y }
	local cost, parent, closed = { [start] = 0 }, {}, {}
	local open = Heap.New ()
	open:Push (0, start)
	local farthest, farthestRange = nil, -1
	while open:Size () > 0 do
		local id = open:Pop ()
		if not closed [id] then
			closed [id] = true
			local center = mesh:Center (id)
			if id ~= start then
				local threatRange = Distance2D (center, threat)
				if threatRange > farthestRange then farthest, farthestRange = id, threatRange end
			end
			for _, next in ipairs (mesh:Neighbors (id)) do
				if not closed [next] and next ~= threatArea then
					local to = mesh:Center (next)
					local exit, entry = AreaPortal (mesh, id, next)
					local rise = entry.z - exit.z
					if Distance (to, from) <= range and not BeyondThreat (to, threat, toward)
						and rise <= limits.climb and -rise <= limits.drop then
						local stepCost = cost [id] + Distance (center, to) + CLIMB_WEIGHT * abs (rise) + StepDanger (center, to, threat)
						if not cost [next] or stepCost < cost [next] then
							cost [next], parent [next] = stepCost, id
							open:Push (stepCost, next)
						end
					end
				end
			end
		end
	end
	if not farthest then return nil end
	local areas, id = {}, farthest
	while id do
		areas [#areas + 1] = id
		id = parent [id]
	end
	for i = 1, #areas / 2 do areas [i], areas [#areas - i + 1] = areas [#areas - i + 1], areas [i] end
	return mesh:Center (farthest), areas
end
