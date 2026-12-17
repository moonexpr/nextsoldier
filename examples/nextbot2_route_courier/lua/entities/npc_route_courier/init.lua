-- npc_route_courier on the server: what its action (behavior.lua) asks of it.
AddCSLuaFile ("shared.lua")
include ("shared.lua")
include ("behavior.lua")

local Base = baseclass.Get ("base_nextbot2")

function ENT:Initialize ()
	Base.Initialize (self)
	-- the place it was last sent to, or nil while it has no errand
	self.errand = nil
end

function ENT:GetInitialAction ()
	return Action ("RouteCourier"):New ()
end

-------------------------------------------------------------------------------
-- Its cost calculator: what a courier is, for good, on every path it plans.

-- A courier never goes into water, and would rather not crouch.
function ENT:GetLinkCost (from, to, ladder)
	if to:IsUnderwater () then return -1 end
	if to:HasAttributes (NAV_MESH_CROUCH) then return self.CROUCH_COST end
end

-------------------------------------------------------------------------------
-- Errands

-- Sends it to pos, planning its path again at once.
function ENT:SendTo (pos)
	self.errand = pos
	self:Repath ()
end
