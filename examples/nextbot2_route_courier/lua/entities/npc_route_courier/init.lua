-- npc_route_courier on the server: its cost calculator and its errands.
AddCSLuaFile ("shared.lua")
include ("shared.lua")
include ("behavior.lua")

function ENT:GetInitialAction ()
	return Action ("RouteCourier"):New ()
end

-------------------------------------------------------------------------------
-- Its cost calculator: what a courier is, for good, on every path it plans.

-- A courier never goes into water, and would rather not crouch.
function ENT:GetLinkCost (from, to, ladder, route)
	if to:IsUnderwater () then return -1 end
	if to:HasAttributes (NAV_MESH_CROUCH) then return self.CROUCH_COST end
end

-------------------------------------------------------------------------------
-- Errands

-- Sends it to pos: its locomotion's move there, its path planned again at once.
function ENT:SendTo (pos)
	self.loco:FollowPath (pos, { tolerance = self.ARRIVE_TOLERANCE })
	self:Repath ()
end
