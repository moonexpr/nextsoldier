-- NextSoldier's extension to GMod's CNavLadder, inserted as this loads (server only): the
-- line a climb of it follows, held off its wall.
local CNavLadder = FindMetaTable ("CNavLadder")
local Vector = Vector
local max = math.max

-- A point held distance out from the ladder's wall along its normal, at height z.
local function Standoff (point, normal, distance, z)
	return Vector (point.x + normal.x * distance, point.y + normal.y * distance, z)
end

--- The points a climb of the ladder passes, from where the walker stands onto the landing. Going up,
--- they run to the foot, up the ladder, over the lip and onto the landing. Going down, they run the
--- same way reversed, from over the lip at the head to the landing's floor at the foot.
---@param from Vector Where the walker stands, the first point as given.
---@param standoff number How far off the ladder's wall the climb is held, in units.
---@param landing Vector Where the climb ends, the last point as given.
---@param down boolean True for a climb down.
---@param lip number How far above the higher of the ladder's head and the climb's upper end the climb
--- passes, in units.
---@return table points The four points, a list of `Vector`s.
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
