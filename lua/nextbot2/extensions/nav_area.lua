-- NextSoldier's extension to GMod's CNavArea, inserted as this loads (server only): where on
-- it to land, and the areas the engine's path search prices from it.
local CNavArea = FindMetaTable ("CNavArea")
local Vector = Vector
local ipairs, sqrt = ipairs, math.sqrt

-- GMod's NavDir sides, walked in order from 0, and CNavLadder's directions.
local SIDES = 4
local LADDER_UP, LADDER_DOWN = 0, 1
-- The top areas a search climbs a ladder to, in its order.
local TOPS = { "GetTopForwardArea", "GetTopLeftArea", "GetTopRightArea" }

--- The point of the area closest to a point, moved in toward the area's centre and never past it.
---@param point Vector The point.
---@param inset number How far to move it in, in units.
---@return Vector landing Where to land.
function CNavArea:GetLandingNear (point, inset)
	local closest, center = self:GetClosestPointOnArea (point), self:GetCenter ()
	local dx, dy = center.x - closest.x, center.y - closest.y
	local reach = sqrt (dx * dx + dy * dy)
	if reach <= inset then return Vector (center.x, center.y, center.z) end
	return Vector (closest.x + dx / reach * inset, closest.y + dy / reach * inset, closest.z)
end

-- NavAreaBuildPath, nav_pathfind.h. Elevators, which GMod does not expose, are left out.
--- The areas the engine's path search prices from this one, in the search's order: the floor links
--- north, east, south and west; each ladder up's top forward, left and right areas, never the one
--- behind; each ladder down's bottom. One area may come more than once.
---@return table neighbors The areas, a new list.
function CNavArea:GetSearchNeighbors ()
	local neighbors = {}
	local function Add (area)
		if area ~= nil and area:IsValid () then neighbors [#neighbors + 1] = area end
	end
	for side = 0, SIDES - 1 do
		for _, area in ipairs (self:GetAdjacentAreasAtSide (side)) do Add (area) end
	end
	for _, ladder in ipairs (self:GetLaddersAtSide (LADDER_UP)) do
		for _, top in ipairs (TOPS) do Add (ladder [top] (ladder)) end
	end
	for _, ladder in ipairs (self:GetLaddersAtSide (LADDER_DOWN)) do Add (ladder:GetBottomArea ()) end
	return neighbors
end
