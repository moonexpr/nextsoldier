-- What the squad's own leggings' actions share (nextsoldier.squad.behaviors' ambush, occupy and
-- the others): a call over the radio said aloud, orders heard as the base's actions hear them, and
-- where on a room's floor members are placed.
local GroupIdentity = nextsoldier.behavior.group_identity
local GIB = nextsoldier.behavior.gib_behaviors
local Radio = nextsoldier.squad.comms.radio
local Geometry = math.geometry
local Select = list.select
local ipairs, cos, sin, pi, remove = ipairs, math.cos, math.sin, math.pi, table.remove
module ("nextsoldier.squad.behaviors.legs")

--- Says a call over the radio and aloud, as `me:LegsSay (text, entry)`.
---@param me table The member speaking.
---@param order table Its order.
---@param to table|string Who is spoken to, as `nextsoldier.squad.comms.radio.Say` takes it.
---@param call string The call, a key of the radio's `CALLS`.
---@param ... string What fills the call's `%s`.
---@return table entry The radio's entry.
function Speak (me, order, to, call, ...)
	local entry = Radio.Say (order, me, to, call, ...)
	me:LegsSay (entry.text, entry)
	return entry
end

--- What a squad's legs action does first each update, for what its orders now say. A new order, or
--- none, changes it back to ease, where the base's legs take the order up. A danger near the member
--- suspends it for the base's retreat (`DangerRetreat`). The first to see its leader lost takes the
--- lead. The leader reads the squad's battery (`Recharge`: spent, the squad musters) and calls the fall
--- back on a danger near the squad's point or heavy casualties.
---@param self table The legs action.
---@param me table The member.
---@return table result The action's result: `Continue` where the action goes on.
function OnOrders (self, me)
	me:LegsSense ()
	local order = me:LegsOrder ()
	if order ~= self.order then
		return self:ChangeTo (GIB.LegsAtEase:New (), order and ("Told to " .. order.kind) or "Dissolved")
	end
	local retreat = GIB.DangerRetreat (self, me)
	if retreat then return retreat end
	if order.leader == nil then order:Lead (me) end
	if order.leader ~= me then return self:Continue () end
	order:Recharge (me:Now ())
	local danger = not order.routed and me:LegsDanger (order.point)
	if (danger and order:Endanger (danger)) or order:Rout () then Speak (me, order, Radio.SQUAD, "FALL_BACK") end
	return self:Continue ()
end

--- A change to evacuating once the squad falls back, its mode `PANIC`.
---@param self table The legs action.
---@return table|nil result The action's result changing it to `LegsEvacuate`, or nil where the squad
--- does not fall back.
function Evacuating (self)
	if self.order.mode ~= GroupIdentity.MODE.PANIC then return nil end
	return self:ChangeTo (GIB.LegsEvacuate:New ({ order = self.order }), "Fall back")
end

--- The room's floor as a lattice of spots half `spacing` apart, `ROOM_INSET` clear of its walls.
---@param room table The room, `{ lo, hi, center }`: its block's corners and its middle.
---@param spacing number How far apart members stand, in units.
---@param admit function `admit (slot)`, where a body would stand for a spot, or nil where none can.
---@return table slots The spots the map admits, a list of points.
function Floor (room, spacing, admit)
	local slots, step, inset = {}, spacing / 2, GroupIdentity.ROOM_INSET
	for x = room.lo.x + inset, room.hi.x - inset + 0.001, step do
		for y = room.lo.y + inset, room.hi.y - inset + 0.001, step do
			local slot = admit ({ x = x, y = y, z = room.center.z })
			if slot then slots [#slots + 1] = slot end
		end
	end
	return slots
end

--- Of the slots, those nearest a point, at least `spacing` apart.
---@param slots table The slots, a list of points.
---@param from table The point.
---@param count number How many to take at most.
---@param spacing number How far apart they must be, in units.
---@return table chosen The slots taken, nearest first; fewer where the slots run out.
function Nearest (slots, from, count, spacing)
	local order = Select.Order (slots, function (a, b) return Geometry.Distance2D (a, from) < Geometry.Distance2D (b, from) end)
	local chosen = {}
	for _, i in ipairs (order) do
		if #chosen == count then break end
		local slot, clear = slots [i], true
		for _, other in ipairs (chosen) do
			if Geometry.Distance2D (slot, other) < spacing then clear = false break end
		end
		if clear then chosen [#chosen + 1] = slot end
	end
	return chosen
end

--- Gives each member a slot: the member furthest from the point chooses first, and takes the slot
--- nearest it.
---@param point table The point the members gather on.
---@param slots table The slots, a list of points.
---@param members table The members' positions, a list of points.
---@return table places Each member's slot by its index in `members`; a member left without one has
--- none.
function Assign (point, slots, members)
	local places, open = {}, {}
	for i = 1, #slots do open [i] = slots [i] end
	local turn = Select.Order (members, function (a, b) return Geometry.Distance2D (a, point) > Geometry.Distance2D (b, point) end)
	for _, member in ipairs (turn) do
		local slot, _, at = Select.Lowest (open, function (s) return Geometry.Distance2D (members [member], s) end)
		if not slot then break end
		places [member] = slot
		remove (open, at)
	end
	return places
end

local AROUND = {}
for i = 0, 7 do
	AROUND [i + 1] = { cos (i * pi / 4) * GroupIdentity.STACK_COVER, sin (i * pi / 4) * GroupIdentity.STACK_COVER }
end

--- Whether one walking up to a door sees neither a point nor the ground `STACK_COVER` round it.
---@param watched function `watched (point, door)`, whether one walking up to the door sees the point.
---@param p table The point.
---@param door table The door, a point.
---@return boolean hidden True where none of it is seen.
function Hidden (watched, p, door)
	if watched (p, door) then return false end
	for _, d in ipairs (AROUND) do
		if watched ({ x = p.x + d [1], y = p.y + d [2], z = p.z }, door) then return false end
	end
	return true
end
