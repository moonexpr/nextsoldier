-- A straight walk across the mesh, for a body that walks one where it can (a bot player sent
-- straight at a goal near and in a clear line): where its floor is looked for, and the path that
-- is only one.
--
--   Footing(from, to) -> the points between the ends, evenly, where the floor under the walk is
--     looked for: a clear line has a floor all along it, not only room to pass
--   Trivial(points, from, near) -> whether a computed path is the engine's trivial one
local floor, min, sqrt = math.floor, math.min, math.sqrt
module ("nextbot2.locomotion.straight_walk")

-- A path's first point is where its body stands within this.
RADIUS = 48
-- The floor under a straight walk is looked for this far apart, at most FOOTING_MAX times:
-- narrower than the narrowest beam walked (a 32-unit log).
FOOTING_SPACING = 24
FOOTING_MAX = 12

local function Distance (a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return sqrt (dx * dx + dy * dy + dz * dz)
end

-- Whether a computed path is the engine's trivial one: two points, the first where the body
-- stands (within RADIUS of from) and the goal farther than near. Path:Compute builds one when
-- it finds no way, and walking it runs the body straight into whatever lies between: it stands
-- for no route.
function Trivial (points, from, near)
	return #points == 2 and Distance (points [1], from) <= RADIUS and Distance (points [1], points [2]) > near
end

-- Where the floor under a straight walk from `from` to `to` is looked for: points between the
-- ends, evenly, FOOTING_SPACING apart (or fewer and wider, FOOTING_MAX at most), each at the
-- line's height there.
function Footing (from, to)
	local count = min (FOOTING_MAX, floor (Distance (from, to) / FOOTING_SPACING) - 1)
	local points = {}
	for i = 1, count do
		local t = i / (count + 1)
		points [i] = { x = from.x + (to.x - from.x) * t, y = from.y + (to.y - from.y) * t, z = from.z + (to.z - from.z) * t }
	end
	return points
end
