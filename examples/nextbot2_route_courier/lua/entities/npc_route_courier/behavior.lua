-- What npc_route_courier does: its locomotion walks it to each errand (ENT:SendTo starts the
-- move), and it hears how each one ended. It holds no path and steps no move itself.

local Courier = Action ("RouteCourier", "Action")

-- An errand reached. A move of nil is the engine's own path follower telling of a path no move
-- of its locomotion's walks: not an errand.
function Courier:OnMoveToSuccess (me, move)
	if move then print ("npc_route_courier: reached") end
	return self:TryContinue ()
end

-- An errand it cannot get to (reason: nextbot2.locomotion.move's FAIL_*).
function Courier:OnMoveToFailure (me, move, reason)
	if move then print ("npc_route_courier: unreachable") end
	return self:TryContinue ()
end
