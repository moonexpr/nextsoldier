-- The chain of command in a squad: its leader killed while its mission is under way
-- (nextsoldier.squad.orders' Underway), the first member to hear of it abandons the mission, takes
-- the lead and calls the fall back, the squad evacuating away from where its leader fell.
local Orders = nextsoldier.squad.orders
local Radio = nextsoldier.squad.comms.radio
module ("nextsoldier.squad.interactions.command")

--- Tells the order a member was killed, and where. Call it before the order's own `Casualty`, which
--- forgets its leader.
---@param order table The order.
---@param member table The member killed.
---@param at table Where it fell, a point.
---@return nil
function Casualty (order, member, at)
	if member == order.leader then order.leaderKilledAt = at end
end

--- Abandons the order's mission once its leader is killed with the mission under way: `me` takes the
--- lead where none holds it, and calls the fall back, the squad evacuating away from where its
--- leader fell. It happens once, and not on a squad routed already.
---@param order table The order.
---@param me table The member that hears of it.
---@return table|nil entry The radio's entry for the fall back, or nil where nothing is abandoned.
function Abandon (order, me)
	local at = order.leaderKilledAt
	if not at or order.routed or not Orders.Underway (order) then return nil end
	if order.leader == nil then order:Lead (me) end
	if order.leader ~= me or not order:Endanger (at) then return nil end
	return Radio.Say (order, me, Radio.SQUAD, "FALL_BACK")
end
