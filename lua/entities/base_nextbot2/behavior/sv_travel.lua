-- The spatial queries a behaviour asks of its NextBot without moving it or laying a path, each
-- priced by its own native spec for a route it takes (ENT.Routes, the default where none is
-- named), as its path's search prices it: nextbot2.world.travel over the binary's walk. Not its
-- locomotion's: nothing moves, and no path is kept. A class that prices its links in Lua
-- (GetLinkCost) has no native spec: its queries are refused.
local Travel = nextbot2.world.travel
local Move = nextbot2.locomotion.move
local G = _G

local function Queries () return Travel.Default (G.navmesh, nextbot2.engine, G.Vector) end

--- The spec its spatial queries are priced by: `GetNativePathSpec`'s for the route. A route its moves
--- do not take, or a class that prices its links in Lua (`GetLinkCost`), is refused with an error.
---@param route? string A name in `ENT.Routes`, the default route where none is given.
---@return table spec The path spec.
function ENT:GetTravelSpec(route)
	route = route or Move.DEFAULT_ROUTE
	if not self.Routes[route] then error("no route its body takes is " .. tostring(route), 3) end
	local spec = self:GetNativePathSpec(nil, nil, route)
	if not spec then
		error("its links are priced in Lua (GetLinkCost): the binary's walk cannot price them", 3)
	end
	return spec
end

--- Whether it can walk to a goal.
---@param goal Entity|Vector The goal: a point, or an entity where it stands.
---@param route? string A name in `ENT.Routes`, the default route where none is given.
---@return boolean reaches True where its walk reaches the goal's area.
function ENT:CanReach(goal, route) return Queries():CanReach(self, self:GetTravelSpec(route), goal) end

--- The cost of its walk to a goal.
---@param goal Entity|Vector The goal: a point, or an entity where it stands.
---@param route? string A name in `ENT.Routes`, the default route where none is given.
---@return number? cost The walk's cost, or nil where it or the goal is off the mesh or the walk does
--- not reach the goal.
function ENT:GetTravelDistance(goal, route) return Queries():Distance(self, self:GetTravelSpec(route), goal) end

--- Every area its walk reaches within a range, with its cost.
---@param range number How far the walk goes, at the most.
---@param route? string A name in `ENT.Routes`, the default route where none is given.
---@return table areas The cost of each area reached, by its id; empty where it is off the mesh.
function ENT:GetReachableAreas(range, route) return Queries():Areas(self, self:GetTravelSpec(route), range) end

--- The area its walk reaches nearest a goal, for a goal it may not reach.
---@param goal Entity|Vector The goal: a point, or an entity where it stands.
---@param range? number How far the walk goes, at the most.
---@param route? string A name in `ENT.Routes`, the default route where none is given.
---@return CNavArea? area The area reached nearest the goal, or nil where none is.
---@return number? cost The walk's cost to that area, or nil where none is.
---@return number? away How far the goal is from that area's floor, or nil where none is.
function ENT:GetNearestReachableArea(goal, range, route)
	return Queries():Nearest(self, self:GetTravelSpec(route), goal, range)
end

--- Every path it follows: its locomotion's, owned by `"locomotion"`, then each action's own kept as
--- `self.path` on its stacks (`nextbot2.behavior.action.PathsOf`). `DebugDrawPath` draws them all, and
--- `nb2_probe path` walks them all.
---@return table paths A list of `{ path, owner }`s.
function ENT:GetPaths()
	return nextbot2.behavior.action.PathsOf(self, self:GetPath())
end
