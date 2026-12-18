-- A straight walk across the mesh, for a body that walks one where it can (a bot player sent
-- straight at a goal near and in a clear line): where its floor is looked for, and the path that
-- is only one.
local floor, min, sqrt = math.floor, math.min, math.sqrt
module ("nextbot2.locomotion.straight_walk")

--- How near its body a path's first point lies, in units, for the path to start where the body
--- stands.
RADIUS = 48
--- How far apart the floor under a straight walk is looked for, in units. It is narrower than the
--- narrowest beam a body walks (a log 32 units wide).
FOOTING_SPACING = 24
--- The most places the floor under a straight walk is looked for. A longer walk spaces them wider.
FOOTING_MAX = 12

local function Distance (a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return sqrt (dx * dx + dy * dy + dz * dz)
end

--- Whether a computed path is the trivial one the engine's `Path:Compute` builds when it finds no
--- way: two points, the first within `RADIUS` of where the body stands and the goal farther than
--- `near`. Walking such a path runs the body straight into whatever lies between, so it stands for
--- no route.
---@param points table The path's points, each `{ x, y, z }`, in order.
---@param from table Where the body stands, as `{ x, y, z }`.
---@param near number How far the goal may lie before a two-point path is trivial, in units.
---@return boolean trivial True for the trivial path.
function Trivial (points, from, near)
	return #points == 2 and Distance (points [1], from) <= RADIUS and Distance (points [1], points [2]) > near
end

--- The points at which the floor under a straight walk is looked for. They lie evenly between the
--- ends, `FOOTING_SPACING` apart (fewer and wider where the walk is long, `FOOTING_MAX` at the
--- most), each at the line's height there. A line is clear only where it has a floor all along it,
--- as well as room to pass.
---@param from table Where the walk starts, as `{ x, y, z }`.
---@param to table Where the walk ends, as `{ x, y, z }`.
---@return table points The points, each `{ x, y, z }`, from `from` toward `to`; empty for a walk
--- shorter than twice `FOOTING_SPACING`.
function Footing (from, to)
	local count = min (FOOTING_MAX, floor (Distance (from, to) / FOOTING_SPACING) - 1)
	local points = {}
	for i = 1, count do
		local t = i / (count + 1)
		points [i] = { x = from.x + (to.x - from.x) * t, y = from.y + (to.y - from.y) * t, z = from.z + (to.z - from.z) * t }
	end
	return points
end
