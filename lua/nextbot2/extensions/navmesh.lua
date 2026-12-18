-- NextBot2's extension to GMod's navmesh library, inserted as this loads (server only): the
-- sprint jumps laid on the mesh, which an actor's path prices and its locomotion jumps. Whatever
-- lays them (NavGen+, a gamemode's own pass) lays them here. Ladders' and areas' own geometry
-- are nav_ladder.lua's and nav_area.lua's.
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

--- Lays a sprint jump on the mesh, kept by the two areas it joins. A jump laid again between the same
--- two areas replaces the one before.
---@param jump table The jump, `{ a, b, from, to, flight, ... }`: `a` and `b` the ids of the areas it
--- leaves and enters, and what its locomotion reads to make it.
---@return nil
function navmesh.LaySprintJump (jump)
	sprints:Set (jump.a, jump.b, jump)
	links [jump.a] = links [jump.a] or {}
	links [jump.a] [jump.b] = true
end

--- The sprint jump laid from one area into another.
---@param from CNavArea|number The area it leaves, or its id.
---@param to CNavArea|number The area it enters, or its id.
---@return table? jump The jump, as it was laid, or nil where none is.
function navmesh.GetSprintJump (from, to) return sprints:Get (Id (from), Id (to)) end

--- Every sprint jump laid.
---@return table jumps The jumps, a new list.
function navmesh.GetSprintJumps ()
	local jumps = {}
	for fromId, row in pairs (links) do
		for toId in pairs (row) do jumps [#jumps + 1] = sprints:Get (fromId, toId) end
	end
	return jumps
end

--- The sprint jumps laid as links, `links [fromId] [toId] = true`. A path's cost reads the table itself,
--- with no call a link, so the caller must not change it.
---@return table links The links, the module's own table.
function navmesh.GetSprintLinks () return links end
--- How many times the sprint jumps were cleared. What is kept of them elsewhere (an actor's verdicts,
--- `base_nextbot2`'s jumps) is kept by this number, and dropped when it changes.
---@return number generation The count.
function navmesh.GetSprintGeneration () return generation end

--- Forgets every sprint jump, as when the mesh's links are made anew, and counts a generation.
---@return nil
function navmesh.ClearSprintJumps ()
	sprints:Clear ()
	links = {}
	generation = generation + 1
end
