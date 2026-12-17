-- The spatial queries a behaviour asks of its NextBot without moving it or laying a path, each
-- priced by its own native spec for a route it takes (ENT.Routes, the default where none is
-- named), as its path's search prices it: nextbot2.world.travel over the binary's walk. Not its
-- locomotion's: nothing moves, and no path is kept.
--
--   ENT:CanReach(goal[, route]) -> whether it can walk to goal (a point, or an entity)
--   ENT:GetTravelDistance(goal[, route]) -> the walk's cost there, or nil
--   ENT:GetReachableAreas(range[, route]) -> area id -> cost, of every area within range
--   ENT:GetNearestReachableArea(goal[, range[, route]]) -> the area it reaches nearest goal, its
--     cost, and how far goal is from its floor; nil where it reaches none
--   ENT:GetTravelSpec([route]) -> the spec they are priced by
-- A class that prices its links in Lua (GetLinkCost) has no native spec: its queries are refused.
--
--   ENT:GetPaths() -> every path it follows, { path, owner }s: its locomotion's, then each action's
--     own kept as self.path (the convention), found on the engine's stacks
--     (nextbot2.behavior.action's PathsOf)
local Travel = nextbot2.world.travel
local Move = nextbot2.locomotion.move
local G = _G

local function Queries () return Travel.Default (G.navmesh, nextbot2.engine, G.Vector) end

function ENT:GetTravelSpec(route)
	route = route or Move.DEFAULT_ROUTE
	if not self.Routes[route] then error("no route its body takes is " .. tostring(route), 3) end
	local spec = self:GetNativePathSpec(nil, nil, route)
	if not spec then
		error("its links are priced in Lua (GetLinkCost): the binary's walk cannot price them", 3)
	end
	return spec
end

function ENT:CanReach(goal, route) return Queries():CanReach(self, self:GetTravelSpec(route), goal) end

function ENT:GetTravelDistance(goal, route) return Queries():Distance(self, self:GetTravelSpec(route), goal) end

function ENT:GetReachableAreas(range, route) return Queries():Areas(self, self:GetTravelSpec(route), range) end

function ENT:GetNearestReachableArea(goal, range, route)
	return Queries():Nearest(self, self:GetTravelSpec(route), goal, range)
end

function ENT:GetPaths()
	return nextbot2.behavior.action.PathsOf(self, self:GetPath())
end
