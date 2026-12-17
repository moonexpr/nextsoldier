-- GMod's nav mesh as the port a planner in Lua reads (nextbot2.locomotion.retreat_search's MESH).
local ipairs = ipairs
module ("nextbot2.world.navmesh_port")

--- Makes a mesh over GMod's nav mesh that answers `retreat_search`'s `MESH`: `AreaAt (p)`, the id of
--- the area under or beside a point within `reach`, or nil; `Neighbors (id)`, the ids of the areas
--- adjacent to an area; `Center (id)`, its centre; and `Closest (id, p)`, its point nearest a point.
---@param navmesh table GMod's `navmesh` library, passed in so that a test can pass a fake.
---@param Vector function GMod's `Vector`, passed in for the same reason.
---@param reach number How far beside a point its area is looked for.
---@return table mesh The mesh.
function MeshPort (navmesh, Vector, reach)
	local function Area (id) return navmesh.GetNavAreaByID (id) end
	local function At (p) return Vector (p.x, p.y, p.z) end
	local mesh = {}
	function mesh:AreaAt (p)
		local area = navmesh.GetNearestNavArea (At (p), false, reach, false, true)
		return area and area:GetID () or nil
	end
	function mesh:Neighbors (id)
		local ids = {}
		for i, area in ipairs (Area (id):GetAdjacentAreas ()) do ids [i] = area:GetID () end
		return ids
	end
	function mesh:Center (id) return Area (id):GetCenter () end
	function mesh:Closest (id, p) return Area (id):GetClosestPointOnArea (At (p)) end
	return mesh
end
