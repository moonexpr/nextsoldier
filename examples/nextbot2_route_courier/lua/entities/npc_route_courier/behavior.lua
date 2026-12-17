-- What npc_route_courier does: it walks to its errand, and waits for the next.

local Courier = Action ("RouteCourier", "Action")

function Courier:Update (me, interval)
	if not me.errand then return self:Continue () end
	local result = me:FollowPath (me.errand, me.ARRIVE_TOLERANCE)
	if result == "reached" or result == "unreachable" then
		print ("npc_route_courier: " .. result)
		me.errand = nil
	end
	return self:Continue ()
end
