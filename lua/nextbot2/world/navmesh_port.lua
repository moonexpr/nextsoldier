-- GMod's nav mesh as the port the Lua planners read (nextbot2.locomotion.nav_route's MESH, which
-- retreat_search shares): one home for what nextbot_walker and a mode's bot soldiers each built.
--
--   MeshPort(navmesh, Vector, reach) -> a mesh: AreaAt(p) (the id of the area within reach under
--     or beside p, navmesh.GetNearestNavArea's, or nil), Neighbors(id), Center(id), Closest(id, p);
--     navmesh and Vector are GMod's, handed in so a harness hands fakes
local ipairs = ipairs
module ("nextbot2.world.navmesh_port")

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
