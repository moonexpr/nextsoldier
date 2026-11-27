-- NextSoldier's extension to GMod's navmesh library, inserted as this loads (server only): the
-- sprint jumps laid on the mesh (nextsoldier.world.nav_gaps' registry). Ladders' and areas'
-- own geometry are nav_ladder.lua's and nav_area.lua's.
--
--   navmesh.GetSprintJump(from, to)   the jump laid from area from into to
--                                     (areas or their ids), or nil
--   navmesh.GetSprintJumps()          every one laid, a list
--   navmesh.GetSprintLinks()          the same as links [fromId] [toId] = true, the table
--                                     itself: what a path's cost reads raw, a call saved a link
--   navmesh.GetSprintGeneration()     how many times they were cleared
--   navmesh.ClearSprintJumps()
local NavGaps = nextsoldier.world.nav_gaps
local navmesh = navmesh
local pairs, type = pairs, type

-- An area's id, or the id itself.
local function Id (area)
	if type (area) == "number" then return area end
	return area:GetID ()
end

function navmesh.GetSprintJump (from, to) return NavGaps.SprintOf (Id (from), Id (to)) end

function navmesh.GetSprintJumps ()
	local jumps = {}
	for fromId, row in pairs (NavGaps.SprintLinks ()) do
		for toId in pairs (row) do jumps [#jumps + 1] = NavGaps.SprintOf (fromId, toId) end
	end
	return jumps
end

navmesh.GetSprintLinks      = NavGaps.SprintLinks
navmesh.GetSprintGeneration = NavGaps.SprintGeneration
navmesh.ClearSprintJumps    = NavGaps.ClearSprints
