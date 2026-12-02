-- NextSoldier's extension to GMod's CNavLadder, inserted as this loads (server only): the
-- line a climb of it follows, held off its wall.
--
--   ladder:GetClimbPoints(from, standoff, landing, down, lip)   the points a climb passes,
--     from where the walker stands onto the landing. Up: to the foot, up the ladder standoff
--     off its wall, over the lip (lip above the higher of the ladder's head and the landing),
--     onto the landing. Down: the same reversed, from over the lip at the head to the
--     landing's floor at the foot. from and landing come back as given.
local CNavLadder = FindMetaTable ("CNavLadder")
local Vector = Vector
local max = math.max

-- A point held distance out from the ladder's wall along its normal, at height z.
local function Standoff (point, normal, distance, z)
	return Vector (point.x + normal.x * distance, point.y + normal.y * distance, z)
end

function CNavLadder:GetClimbPoints (from, standoff, landing, down, lip)
	local bottom, top, normal = self:GetBottom (), self:GetTop (), self:GetNormal ()
	if down then
		local high = Standoff (top, normal, standoff, max (top.z, from.z) + lip)
		local foot = Standoff (bottom, normal, standoff, landing.z)
		return { from, high, foot, landing }
	end
	local foot = Standoff (bottom, normal, standoff, from.z)
	local high = Standoff (top, normal, standoff, max (top.z, landing.z) + lip)
	return { from, foot, high, landing }
end
