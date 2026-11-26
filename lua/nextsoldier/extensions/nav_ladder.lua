-- A nav ladder's and a nav area's geometry, as plain numbers (the navmesh
-- extension puts it on GMod's CNavLadder and CNavArea): the line a climb
-- follows, held off the ladder's wall, and where on the far area it lands.
-- Points are { x, y, z }, or Vectors.
local max, sqrt = math.max, math.sqrt
module ("nextsoldier.extensions.nav_ladder")

-- A point held distance out from the ladder's wall along its normal, at height z.
function Standoff (point, normal, distance, z)
	return { x = point.x + normal.x * distance, y = point.y + normal.y * distance, z = z }
end

-- q = { bottom, top, normal, from, standoff, landing, down, lip }: the points a
-- climb passes, from where the walker stands onto the landing. Up: to the foot,
-- up the ladder standoff off its wall, over the lip (lip above the higher of the
-- ladder's head and the landing), onto the landing. Down: the same reversed,
-- from over the lip at the head to the landing's floor at the foot.
function ClimbPoints (q)
	if q.down then
		local high = Standoff (q.top, q.normal, q.standoff, max (q.top.z, q.from.z) + q.lip)
		local foot = Standoff (q.bottom, q.normal, q.standoff, q.landing.z)
		return { q.from, high, foot, q.landing }
	end
	local foot = Standoff (q.bottom, q.normal, q.standoff, q.from.z)
	local high = Standoff (q.top, q.normal, q.standoff, max (q.top.z, q.landing.z) + q.lip)
	return { q.from, foot, high, q.landing }
end

-- A point of an area to land on: the point of it closest to where it is
-- reached from, moved in by inset toward its centre, and no farther.
function Landing (closest, center, inset)
	local dx, dy = center.x - closest.x, center.y - closest.y
	local reach = sqrt (dx * dx + dy * dy)
	if reach <= inset then return { x = center.x, y = center.y, z = center.z } end
	return { x = closest.x + dx / reach * inset, y = closest.y + dy / reach * inset, z = closest.z }
end
