-- The spatial queries a behaviour asks of a body without moving it or laying a path: how far it
-- walks to a goal, whether it can, the areas within a walk, the area it reaches nearest a goal it
-- cannot. The binary walks the mesh (nextbot2.engine.Travel, NextBot's NavAreaTravelDistance),
-- each move priced by the body's own spec, as its path's search prices it, so a query answers as
-- its path would. A ladder is not walked.
--
--   New(ports) -> queries over the ports (PORTS); Default() -> GMod's, made once
--   queries:Distance(bot, spec, goal[, range]) -> the walk's cost to goal's area, or nil
--   queries:CanReach(bot, spec, goal[, range]) -> whether it reaches goal's area
--   queries:Areas(bot, spec, range) -> area id -> cost, of every area within range
--   queries:Nearest(bot, spec, goal[, range]) -> the area reached nearest goal, its cost and how
--     far goal is from its floor; nil where none is
-- A goal is a point or an entity (where it stands); the walk starts at the area under the bot.
-- The bodies' methods (base_nextbot2's and base_nextbot_player's CanReach, GetTravelDistance,
-- GetReachableAreas, GetNearestReachableArea) ask these with their spec.
local error, setmetatable, tostring = error, setmetatable, tostring
module ("nextbot2.world.travel")

-- What the queries need: the walk (Travel(start, bot, query, spec), engine.Travel's; nil where
-- the binary walks none, Refused saying why), the area at or beside a point (AreaNear(p), or
-- nil off the mesh), an area by its id (AreaById).
PORTS = { "Travel", "AreaNear", "AreaById" }

local Queries = {}
Queries.__index = Queries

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

function Queries:Distance (bot, spec, goal, range)
	local ports = self.ports
	local start, finish = ports.AreaNear (bot:GetPos ()), ports.AreaNear (Where (goal))
	if not (start and finish) then return nil end
	return Walk (self, start, bot, { goal = finish, range = range }, spec)
end

function Queries:CanReach (bot, spec, goal, range) return self:Distance (bot, spec, goal, range) ~= nil end

function Queries:Areas (bot, spec, range)
	local start = self.ports.AreaNear (bot:GetPos ())
	if not start then return {} end
	return Walk (self, start, bot, { range = range }, spec)
end

function Queries:Nearest (bot, spec, goal, range)
	local ports = self.ports
	local start = ports.AreaNear (bot:GetPos ())
	if not start then return nil end
	local id, cost, away = Walk (self, start, bot, { near = Where (goal), range = range }, spec)
	if not id then return nil end
	return ports.AreaById (id), cost, away
end

-- GMod's ports: the binary's walk (its Vector made of a point), GMod's navmesh. How near a point
-- an area beside it is looked for (navmesh.GetNearestNavArea's reach).
AREA_REACH = 128

local default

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
