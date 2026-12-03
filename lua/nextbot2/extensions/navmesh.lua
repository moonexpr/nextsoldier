-- NextBot2's extension to GMod's navmesh library, inserted as this loads (server only): the
-- sprint jumps laid on the mesh, which a bot's path prices and its locomotion jumps. Whatever
-- lays them (NavGen+, a gamemode's own pass) lays them here. Ladders' and areas' own geometry
-- are nav_ladder.lua's and nav_area.lua's.
--
--   navmesh.LaySprintJump(jump)       lays one: { a, b (the area ids it leaves and enters),
--                                     from, to, flight, ... }, kept by its two areas
--   navmesh.GetSprintJump(from, to)   the jump laid from area from into to
--                                     (areas or their ids), or nil
--   navmesh.GetSprintJumps()          every one laid, a list
--   navmesh.GetSprintLinks()          the same as links [fromId] [toId] = true, the table
--                                     itself: what a path's cost reads raw, a call saved a link
--   navmesh.GetSprintGeneration()     how many times they were cleared: what is kept of them
--                                     elsewhere (a bot's verdicts, base_nextbot2's SprintTold)
--                                     is kept by it
--   navmesh.ClearSprintJumps()        as the mesh's links are made anew
local PairMap = world.pairmap
local navmesh = navmesh
local pairs, type = pairs, type

local sprints = PairMap.New ()
-- the same links as a plain table, links [fromId] [toId] = true: what a path's cost reads raw,
-- with no call a link (nextbot2.locomotion.path_cost, and its Lua twin)
local links = {}
local generation = 0

-- An area's id, or the id itself.
local function Id (area)
	if type (area) == "number" then return area end
	return area:GetID ()
end

function navmesh.LaySprintJump (jump)
	sprints:Set (jump.a, jump.b, jump)
	links [jump.a] = links [jump.a] or {}
	links [jump.a] [jump.b] = true
end

function navmesh.GetSprintJump (from, to) return sprints:Get (Id (from), Id (to)) end

function navmesh.GetSprintJumps ()
	local jumps = {}
	for fromId, row in pairs (links) do
		for toId in pairs (row) do jumps [#jumps + 1] = sprints:Get (fromId, toId) end
	end
	return jumps
end

function navmesh.GetSprintLinks () return links end
function navmesh.GetSprintGeneration () return generation end

function navmesh.ClearSprintJumps ()
	sprints:Clear ()
	links = {}
	generation = generation + 1
end
