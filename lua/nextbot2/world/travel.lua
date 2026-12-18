-- The spatial queries a behaviour asks of a body without moving it or laying a path: how far it
-- walks to a goal, whether it can, the areas within a walk, the area it reaches nearest a goal it
-- cannot. The binary walks the mesh (nextbot2.engine.Travel, NextBot's NavAreaTravelDistance),
-- each move priced by the body's own spec, as its path's search prices it, so a query answers as
-- its path would. A ladder is not walked. A goal is a point or an entity (where it stands); the
-- walk starts at the area under the actor. The bodies' methods (base_nextbot2's and
-- base_nextbot_player's CanReach, GetTravelDistance, GetReachableAreas, GetNearestReachableArea)
-- ask these with their spec.
local error, setmetatable, tostring = error, setmetatable, tostring
module ("nextbot2.world.travel")

--- The names of the ports the queries read: `Travel (start, bot, query, spec)`, the binary's walk
--- (nil where the binary walks none, the port `Refused` then saying why); `AreaNear (p)`, the area at
--- or beside a point, or nil off the mesh; and `AreaById (id)`, an area by its id.
---@type table
PORTS = { "Travel", "AreaNear", "AreaById" }

--- Spatial queries over a set of ports, each walking the mesh from the area under an actor. A query
--- raises an error, saying why, where the ports have no walk.
---@class nextbot2.world.travel.Queries
local Queries = {}
Queries.__index = Queries

--- Makes the queries over a set of ports.
---@param ports table The ports, by the names in `PORTS`, and `Refused` where there is no walk.
---@return nextbot2.world.travel.Queries queries The queries.
function New (ports) return setmetatable ({ ports = ports }, Queries) end

-- Where a goal stands: a point, or an entity's position.
local function Where (goal)
	if goal.GetPos then return goal:GetPos () end
	return goal
end

-- The walk, or a refusal saying why there is none.
local function Walk (self, start, bot, query, spec)
	local ports = self.ports
	if not ports.Travel then error ("nextbot2.world.travel: " .. tostring (ports.Refused), 3) end
	return ports.Travel (start, bot, query, spec)
end

--- The cost of the actor's walk to the area of a goal.
---@param bot Entity The actor, a NextBot or a bot player, whose walk starts at the area under it.
---@param spec table The path spec the walk is priced by, as the actor's path is.
---@param goal Entity|Vector|table The goal: a point, or an entity where it stands.
---@param range? number How far the walk goes, at the most.
---@return number|nil cost The walk's cost, or nil where the actor or the goal is off the mesh or the
--- walk does not reach the goal.
function Queries:Distance (bot, spec, goal, range)
	local ports = self.ports
	local start, finish = ports.AreaNear (bot:GetPos ()), ports.AreaNear (Where (goal))
	if not (start and finish) then return nil end
	return Walk (self, start, bot, { goal = finish, range = range }, spec)
end

--- Whether the actor's walk reaches the area of a goal.
---@param bot Entity The actor, a NextBot or a bot player, whose walk starts at the area under it.
---@param spec table The path spec the walk is priced by, as the actor's path is.
---@param goal Entity|Vector|table The goal: a point, or an entity where it stands.
---@param range? number How far the walk goes, at the most.
---@return boolean reaches True where `Distance` finds a cost.
function Queries:CanReach (bot, spec, goal, range) return self:Distance (bot, spec, goal, range) ~= nil end

--- Every area the actor's walk reaches within a range, with its cost.
---@param bot Entity The actor, a NextBot or a bot player, whose walk starts at the area under it.
---@param spec table The path spec the walk is priced by, as the actor's path is.
---@param range number How far the walk goes, at the most.
---@return table areas The cost of each area reached, by its id; empty where the actor is off the mesh.
function Queries:Areas (bot, spec, range)
	local start = self.ports.AreaNear (bot:GetPos ())
	if not start then return {} end
	return Walk (self, start, bot, { range = range }, spec)
end

--- The area the actor's walk reaches nearest a goal, for a goal it may not reach.
---@param bot Entity The actor, a NextBot or a bot player, whose walk starts at the area under it.
---@param spec table The path spec the walk is priced by, as the actor's path is.
---@param goal Entity|Vector|table The goal: a point, or an entity where it stands.
---@param range? number How far the walk goes, at the most.
---@return CNavArea|nil area The area reached nearest the goal, or nil where none is.
---@return number|nil cost The walk's cost to that area, or nil where none is.
---@return number|nil away How far the goal is from that area's floor, or nil where none is.
function Queries:Nearest (bot, spec, goal, range)
	local ports = self.ports
	local start = ports.AreaNear (bot:GetPos ())
	if not start then return nil end
	local id, cost, away = Walk (self, start, bot, { near = Where (goal), range = range }, spec)
	if not id then return nil end
	return ports.AreaById (id), cost, away
end

--- How far beside a point its nav area is looked for, as `navmesh.GetNearestNavArea`'s reach.
AREA_REACH = 128

local default

--- GMod's queries: the binary's walk over GMod's nav mesh. They are made at the first call, and every
--- later call returns the same queries.
---@param navmesh table GMod's `navmesh` library.
---@param engine table The binary's table, `nextbot2.engine`.
---@param Vector function GMod's `Vector`, which makes the binary's points.
---@return nextbot2.world.travel.Queries queries The queries.
-- GMod's ports: the binary's walk (its Vector made of a point), GMod's navmesh.
function Default (navmesh, engine, Vector)
	if default then return default end
	local function Travel (start, bot, query, spec)
		local near = query.near
		if near then query.near = Vector (near.x, near.y, near.z) end
		return engine.Travel (start, bot, query, spec)
	end
	default = New (
		{
			Travel = engine.Travel and Travel,
			Refused = engine.TravelRefused or "the binary is not loaded",
			AreaNear = function (p)
				return navmesh.GetNearestNavArea (Vector (p.x, p.y, p.z), false, AREA_REACH, false, true)
			end,
			AreaById = function (id) return navmesh.GetNavAreaByID (id) end
		}
	)
	return default
end
