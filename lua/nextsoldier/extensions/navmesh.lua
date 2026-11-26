-- NextSoldier's extension to GMod's nav mesh: the sprint jumps laid on it
-- (nextsoldier.world.nav_gaps' registry), and its ladders' and areas'
-- geometry (nav_ladder). Install puts them on the navmesh library and the
-- CNavLadder and CNavArea metatables; on the server it runs as this loads.
--
--   navmesh.GetSprintJump(from, to)   the jump laid from area from into to
--                                     (areas or their ids), or nil
--   navmesh.GetSprintJumps()          every one laid, a list
--   navmesh.GetSprintLinks()          the same as links [fromId] [toId] = true, the table
--                                     itself: what a path's cost reads raw, a call saved a link
--   navmesh.GetSprintGeneration()     how many times they were cleared
--   navmesh.ClearSprintJumps()
--   ladder:GetClimbPoints(from, standoff, landing, down, lip)   the points a
--                                     climb of it passes (nav_ladder.ClimbPoints)
--   area:GetLandingNear(point, inset) where on it to land, reached from point
local NavGaps = nextsoldier.world.nav_gaps
local NavLadder = nextsoldier.extensions.nav_ladder
local pairs, type = pairs, type
local navmesh, FindMetaTable, Vector, SERVER = navmesh, FindMetaTable, Vector, SERVER
module ("nextsoldier.extensions.navmesh")

-- An area's id, or the id itself.
local function Id (area)
	if type (area) == "number" then return area end
	return area:GetID ()
end

-- toVector(table) -> the point as the caller's kind (GMod's Vector).
function Install (navmesh, ladderMeta, areaMeta, toVector)
	local function Point (p) return toVector (p.x, p.y, p.z) end

	function navmesh.GetSprintJump (from, to) return NavGaps.SprintOf (Id (from), Id (to)) end

	function navmesh.GetSprintJumps ()
		local jumps = {}
		for fromId, row in pairs (NavGaps.SprintLinks ()) do
			for toId in pairs (row) do jumps [#jumps + 1] = NavGaps.SprintOf (fromId, toId) end
		end
		return jumps
	end

	navmesh.GetSprintLinks = NavGaps.SprintLinks
	navmesh.GetSprintGeneration = NavGaps.SprintGeneration
	navmesh.ClearSprintJumps = NavGaps.ClearSprints

	function ladderMeta:GetClimbPoints (from, standoff, landing, down, lip)
		local points = NavLadder.ClimbPoints ({
			bottom = self:GetBottom (), top = self:GetTop (), normal = self:GetNormal (),
			from = from, standoff = standoff, landing = landing, down = down, lip = lip
		})
		for i = 2, #points - 1 do points [i] = Point (points [i]) end
		return points
	end

	function areaMeta:GetLandingNear (point, inset)
		return Point (NavLadder.Landing (self:GetClosestPointOnArea (point), self:GetCenter (), inset))
	end
end

if SERVER and navmesh then Install (navmesh, FindMetaTable ("CNavLadder"), FindMetaTable ("CNavArea"), Vector) end
