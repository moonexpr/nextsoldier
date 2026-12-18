-- An occupation: a squad holds a room. A guard for each GUARD_SPAN of a loop PATROL_OUT round the
-- room outside, up to half the squad, walks it one way round from stops evenly apart, standing
-- PATROL_STOP at each corner (LegsGuard); the rest hold inside (LegsHold). Every CHECK_INTERVAL the
-- leader asks each guard for a status report; one silent CHECK_TIMEOUT after is missing: the leader
-- tells its director, and the squad stacks up inside by the exit nearest where it was last heard
-- from, out of sight from outside (LegsStackUp), its members holding their fire. Before it leaves
-- the room the leader asks its director for clearance (nextsoldier.squad.interactions.director)
-- and waits: cleared, it gives the word ("Move in!") once all are stacked (STACK_PATIENCE after it
-- is), and the squad runs to where the guard was last heard from; told to stand by, the squad
-- stands down, its leader appointing the holder nearest the missing guard's round to take it up;
-- told to defend or attack, it acknowledges and waits stacked for the order that brings. Contact
-- while stacked up, the squad fights where it is. Stacking up raises the room's alarms (the mode
-- hosting it, on the STACK_UP call).
local Action = nextbot2.behavior.action
local Orders = nextsoldier.squad.orders
local Radio = nextsoldier.squad.comms.radio
local Director = nextsoldier.squad.interactions.director
local Legs = nextsoldier.squad.behaviors.legs
local GroupIdentity = nextsoldier.behavior.group_identity
local GIB = nextsoldier.behavior.gib_behaviors
local Geometry = math.geometry
local Select = list.select
local ipairs, pairs, error, floor, min, max, sort = ipairs, pairs, error, math.floor, math.min, math.max, table.sort
local getmetatable = getmetatable
module ("nextsoldier.squad.behaviors.occupy")

--- How far outside the room the guards' loop runs (`PATROL_OUT`), and the length of loop each guard
--- covers (`GUARD_SPAN`), in units.
PATROL_OUT, GUARD_SPAN = 160, 1200
--- How long, in seconds, a guard stops at each corner (`PATROL_STOP`), how often the leader asks each
--- guard for a status report (`CHECK_INTERVAL`), and how long a guard may stay silent after it is
--- asked before it is missing (`CHECK_TIMEOUT`).
PATROL_STOP, CHECK_INTERVAL, CHECK_TIMEOUT = 4, 20, 6

--- An occupation's order: an order on a room, whose guards walk a loop round it and report to the
--- leader, and whose squad stacks up by an exit when a guard goes missing. `Occupy` makes one.
---@class nextsoldier.squad.behaviors.occupy.Occupy : nextsoldier.behavior.group_identity.Order
local Hold = Orders.Kind ()

-- The loop round the room PATROL_OUT outside its block: its corners, where a guard stops, and its
-- sides' middles, each where admitAt lets, counter-clockwise from the south-west.
local function Loop (room, admitAt)
	local x0, y0 = room.lo.x - PATROL_OUT, room.lo.y - PATROL_OUT
	local x1, y1 = room.hi.x + PATROL_OUT, room.hi.y + PATROL_OUT
	local mx, my, z = (x0 + x1) / 2, (y0 + y1) / 2, room.center.z
	local loop = {}
	for _, at in ipairs ({ { x0, y0, true }, { mx, y0 }, { x1, y0, true }, { x1, my }, { x1, y1, true }, { mx, y1 },
		{ x0, y1, true }, { x0, my } }) do
			local p = { x = at [1], y = at [2], z = z }
			local spot = admitAt (p) (p)
			if spot then loop [#loop + 1] = { point = spot, stop = at [3] == true } end
		end
	return loop
end

--- Gives each member a place. A guard for each `GUARD_SPAN` of the loop, up to half the squad, starts
--- from a stop evenly round it: the members furthest from the room's middle, never the first, who is
--- to lead. The rest take a muster's places at the room's middle. Without `admitAt` it raises an error,
--- blamed on the caller.
---@param members table The members' positions, a list of points.
---@param spacing number How far apart the places are, in units.
---@param admit function|nil `admit (slot)`, where a body would stand for a slot in the room, or nil
--- where none can. Every slot is admitted where it is nil.
---@param admitAt function `admitAt (around)`, the map's word on ground around a point, for the loop
--- outside the room.
---@return table places Each member's place by its index in `members`, a point.
function Hold:Places (members, spacing, admit, admitAt)
	if not admitAt then error ("an occupation patrols round its room as well as holding it: admitAt", 2) end
	self.size, self.spacing = #members, spacing
	self.loop, self.patrol, self.guards, self.holding = Loop (self.room, admitAt), {}, {}, {}
	local length = 0
	for i, stop in ipairs (self.loop) do
		length = length + Geometry.Distance2D (stop.point, self.loop [i % #self.loop + 1].point)
	end
	local count = #self.loop > 0 and min (floor (#members / 2), max (1, floor (length / GUARD_SPAN + 0.5))) or 0
	local rest = {}
	for i = 2, #members do rest [#rest + 1] = i end
	local center = self.room.center
	sort (rest, function (a, b) return Geometry.Distance2D (members [a], center) > Geometry.Distance2D (members [b], center) end)
	local places, holders, positions = {}, { 1 }, { members [1] }
	for k, m in ipairs (rest) do
		if k <= count then
			local start = floor ((k - 1) * #self.loop / count) + 1
			places [m] = self.loop [start].point
			self.patrol [places [m]] = start
		else
			holders [#holders + 1], positions [#positions + 1] = m, members [m]
		end
	end
	for i, slot in pairs (GroupIdentity.Muster (center):Places (positions, spacing, admit)) do places [holders [i]] = slot end
	return places
end

--- The stop a guard starts its round from, by its place.
---@param place table A member's place, as `Places` gave it.
---@return number|nil stop The stop's number on the loop, or nil for a place inside the room.
function Hold:PatrolOf (place) return self.patrol and self.patrol [place] end

--- Marks a member as holding inside from now on (holding its place or stacked up, not on patrol), or
--- as not.
---@param member table The member.
---@param holding boolean|nil Whether it holds inside.
---@return nil
function Hold:Holding (member, holding) self.holding [member] = holding or nil end

--- Takes a member out of the squad, as the base order's `Leave` does, and out of those holding inside.
---@param member table The member.
---@return nil
function Hold:Leave (member)
	self.holding [member] = nil
	return getmetatable (Hold).Leave (self, member)
end

--- Tells the order a guard is on its round, and which stop it walks to. The first time, the guard
--- counts as heard from where it stands.
---@param member table The guard.
---@param at table Where it stands, a point.
---@param stop number The stop it walks to, its number on the loop.
---@return nil
function Hold:OnPatrol (member, at, stop)
	if not self.guards [member] then self.guards [member] = { heard = at } end
	self.guards [member].stop = stop
end

--- Counts a silent guard as missing: it is no longer a guard, and the first missing is kept with where
--- it was last heard from and its stop.
---@param member table The guard.
---@return nil
function Hold:Miss (member)
	local guard = self.guards [member]
	self.guards [member] = nil
	self.lostGuards = (self.lostGuards or 0) + 1
	self.missing = self.missing or { member = member, heard = guard.heard, stop = guard.stop }
end

--- Notes that the leader asked a guard for a status report.
---@param member table The guard.
---@param now number The time, in seconds.
---@return nil
function Hold:Ask (member, now) self.guards [member].asked = now end
--- Whether a guard has been asked for a status report it has not answered yet.
---@param member table The member.
---@return boolean asked True while its answer is awaited.
function Hold:Asked (member) return self.guards [member] ~= nil and self.guards [member].asked ~= nil end

--- Notes that a guard answered its status report, and where it was heard from.
---@param member table The guard.
---@param at table Where it stands, a point.
---@return nil
function Hold:Answered (member, at)
	local guard = self.guards [member]
	guard.asked, guard.heard = nil, at
end

--- A guard that has not answered its status report in time.
---@param now number The time, in seconds.
---@param timeout number How long an answer is awaited, in seconds.
---@return table|nil member The guard, or nil where none is silent.
function Hold:Silent (now, timeout)
	for member, guard in pairs (self.guards) do
		if guard.asked and now - guard.asked > timeout then return member end
	end
	return nil
end

--- Where a guard, or the first guard missing, was last heard from.
---@param member table The guard.
---@return table at The point.
function Hold:LastHeard (member)
	local guard = self.guards [member] or (self.missing and self.missing.member == member and self.missing)
	return guard.heard
end

--- Raises the alarm for a guard missing, once. The squad's spots to stack on are inside the room, out
--- of sight from outside the exit nearest where the guard was last heard from, `spacing` apart and
--- nearest that exit.
---@param at table Where the guard was last heard from, a point.
---@param spacing number How far apart the spots are, in units.
---@param admit function `admit (slot)`, where a body would stand for a spot, or nil where none can.
---@return boolean raised True the one time it is raised, false while it is raised already.
function Hold:Alarm (at, spacing, admit)
	if self.alarm then return false end
	local exit = Select.Nearest (self.exits or {}, at)
	local hidden = {}
	for _, p in ipairs (Legs.Floor (self.room, spacing, admit)) do
		if not exit or not self.room.watched (p, exit) then hidden [#hidden + 1] = p end
	end
	self.alarm = { at = at, exit = exit, spots = Legs.Nearest (hidden, exit or at, self.size, spacing), taken = {} }
	return true
end

--- The spot a member stacks up on, the alarm raised: its own once taken, else the first free.
---@param member table The member.
---@return table|nil spot The spot, a point, or nil where none is left.
function Hold:StackAt (member)
	local alarm = self.alarm
	if alarm.taken [member] then return alarm.taken [member] end
	local held = {}
	for _, spot in pairs (alarm.taken) do held [spot] = true end
	for _, spot in ipairs (alarm.spots) do
		if not held [spot] then
			alarm.taken [member] = spot
			return spot
		end
	end
	return nil
end

--- Stands the squad down, as told to stand by: the alarm is let go, none is stacked, and the request
--- and its answer are forgotten.
---@return nil
function Hold:StandDown ()
	self.alarm, self.stagedAt, self.engaged = nil, nil, nil
	Director.Forget (self)
end

--- Appoints a member to take up the missing guard's round, from its stop.
---@param member table The member.
---@return nil
function Hold:Appoint (member)
	self.appointed = self.appointed or {}
	self.appointed [member] = self.missing and self.missing.stop or 1
end

--- The round a member was appointed to.
---@param member table The member.
---@return number|nil stop The stop it starts from, or nil where it was appointed to none.
function Hold:AppointedTo (member) return self.appointed and self.appointed [member] end

--- Makes an occupation's order on a room. A room without `watched` raises an error, blamed on the
--- caller.
---@param room table The room: `{ lo, hi, center, exits, watched }`, its block's corners, its middle, its
--- ways out (a list of points), and `watched (point, exit)` whether one outside the exit sees the
--- point.
---@return nextsoldier.squad.behaviors.occupy.Occupy order The order.
function Occupy (room)
	if not room.watched then error ("an occupation stacks up out of sight from outside: the room's watched", 2) end
	return Orders.New (Hold, { kind = "Occupy", point = room.center, room = room, exits = room.exits })
end

--- An occupation's legs action. It contains `LegsGuard` for a member placed on the loop, else
--- `LegsHold`. Its leader asks each guard for a status report every `CHECK_INTERVAL`, tells its
--- director of each guard silent `CHECK_TIMEOUT` after, and raises the alarm, calling the squad to
--- stack up. It then asks its director for clearance and does as it answers.
---@class nextsoldier.squad.behaviors.occupy.LegsOccupy
---@type nextsoldier.squad.behaviors.occupy.LegsOccupy
LegsOccupy = Action.Extend ("LegsOccupy", "Legs")
--- A guard on its round: it walks the loop one way from its stop, standing `PATROL_STOP` at each
--- corner, and answers its leader's status report, telling of any contact. The alarm raised, it
--- stacks up.
---@class nextsoldier.squad.behaviors.occupy.LegsGuard
---@type nextsoldier.squad.behaviors.occupy.LegsGuard
LegsGuard = Action.Extend ("LegsGuard", "Legs")
--- A member holding inside, at its place and ready. The alarm raised, it stacks up.
---@class nextsoldier.squad.behaviors.occupy.LegsHold
---@type nextsoldier.squad.behaviors.occupy.LegsHold
LegsHold = Action.Extend ("LegsHold", "Legs")
--- A member stacked up by an exit on a missing guard's alarm, out of sight from outside. On contact
--- the squad fights where it is. On its leader's word it runs to where the guard was last heard
--- from. Stood down, it holds again, or walks the round it was appointed to, and falling back it
--- evacuates.
---@class nextsoldier.squad.behaviors.occupy.LegsStackUp
---@type nextsoldier.squad.behaviors.occupy.LegsStackUp
LegsStackUp = Action.Extend ("LegsStackUp", "Legs")

function LegsOccupy:InitialContainedAction (me)
	local place = me and me:LegsPlace ()
	if place and self.order:PatrolOf (place) then return LegsGuard:New ({ order = self.order }) end
	return LegsHold:New ({ order = self.order })
end

-- Of the squad's members holding inside (not on patrol, nor its leader), the one nearest the missing
-- guard's last stop.
local function Relief (order, leader)
	local stop = order.loop [order.missing and order.missing.stop or 1]
	local best
	for member in pairs (order.holding) do
		if member ~= leader and not order.guards [member] and stop and (not best
			or Geometry.Distance2D (member:LegsAt (), stop.point) < Geometry.Distance2D (best:LegsAt (), stop.point)) then
				best = member
			end
	end
	return best
end

-- The leader's part, the alarm raised: clearance asked, then acted on.
local function Clearance (order, me, now)
	if not Director.Requested (order) then
		Legs.Speak (me, order, Radio.DIRECTOR, "REQUEST_VACATE")
		Director.Request (order, { kind = "VACATE", at = order.alarm.at, missing = order.lostGuards })
	end
	local directive = Director.Directive (order)
	if not directive then return end
	if directive.kind == "VACATE" then
		local since = order:StagedAt (me)
		if order:AllStaged () or (since and now - since >= GIB.STACK_PATIENCE) then
			order:Signal ()
			Director.Met (order)
			Legs.Speak (me, order, Radio.SQUAD, "MOVE_IN")
		end
	elseif directive.kind == "STANDBY" then
		local relief = Relief (order, me)
		order:StandDown ()
		Director.Met (order)
		if relief then
			order:Appoint (relief)
			Legs.Speak (me, order, relief, "TAKE_PATROL")
		end
	elseif not directive.acknowledged then
		directive.acknowledged = true
		Director.Met (order)
		Legs.Speak (me, order, Radio.DIRECTOR, "COPY")
	end
end

function LegsOccupy:Update (me)
	local result = Legs.OnOrders (self, me)
	if result.type ~= Action.CONTINUE then return result end
	local order, now = self.order, me:Now ()
	if order.leader ~= me or order.routed then return result end
	if not order.alarm then
		if now - (order.checkedAt or 0) >= CHECK_INTERVAL then
			order.checkedAt = now
			for guard in pairs (order.guards) do
				order:Ask (guard, now)
				Legs.Speak (me, order, guard, "STATUS")
			end
		end
		-- every guard silent now is missing, each told of; the alarm where the first was last heard
		local first = order:Silent (now, CHECK_TIMEOUT)
		if first then
			local heard = order:LastHeard (first)
			local missing = first
			while missing do
				Legs.Speak (me, order, Radio.DIRECTOR, "LOST", me:LegsNameOf (missing))
				order:Miss (missing)
				missing = order:Silent (now, CHECK_TIMEOUT)
			end
			order:Alarm (heard, order.spacing, me:LegsAdmit (order.point))
			Legs.Speak (me, order, Radio.SQUAD, "STACK_UP")
		end
	elseif not order:Signalled () and not order:Engaged () then
		Clearance (order, me, now)
	end
	return result
end

-- Holding inside, at its place, ready; the alarm raised, it stacks up.
function LegsHold:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	order:Holding (me, true)
	if order.alarm then return self:ChangeTo (LegsStackUp:New ({ order = order }), "Stack up") end
	local place = me:LegsPlace () or me:LegsAt ()
	me:LegsHeadFor (place, Geometry.Distance2D (me:LegsAt (), place) <= GIB.STAGE_REACH and GIB.GAIT.REST or GIB.GAIT.WALK)
	return self:Continue ()
end

-- On patrol: round the loop one way, from its own stop (or the round it was appointed to), standing
-- PATROL_STOP at each corner; asked for a status report, it answers its leader, telling of any
-- contact; the alarm raised, it stacks up.
function LegsGuard:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	if order.alarm then return self:ChangeTo (LegsStackUp:New ({ order = order }), "Stack up") end
	local now, at = me:Now (), me:LegsAt ()
	order:Holding (me, false)
	self.stop = self.stop or order:AppointedTo (me) or order:PatrolOf (me:LegsPlace ())
	order:OnPatrol (me, at, self.stop)
	if order:Asked (me) and order.leader then
		Legs.Speak (me, order, order.leader, me:LegsContact () and "CONTACT" or "ALL_CLEAR")
		order:Answered (me, at)
	end
	local stop = order.loop [self.stop]
	if Geometry.Distance2D (at, stop.point) <= GIB.STAGE_REACH then
		if stop.stop then
			self.stoppedAt = self.stoppedAt or now
			if now - self.stoppedAt < PATROL_STOP then
				me:LegsHeadFor (stop.point, GIB.GAIT.WALK)
				return self:Continue ()
			end
		end
		self.stop, self.stoppedAt = self.stop % #order.loop + 1, nil
		stop = order.loop [self.stop]
	end
	me:LegsHeadFor (stop.point, GIB.GAIT.WALK)
	return self:Continue ()
end

-- The alarm raised: to its spot by the exit, there staged, ready; contact, the squad engaged; on
-- its leader's word, at a run to where the guard was last heard from; stood down, back to holding,
-- or to patrol where it was appointed. Falling back, it evacuates.
function LegsStackUp:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	local fall = Legs.Evacuating (self)
	if fall then return fall end
	order:Holding (me, true)
	if not order.alarm then
		if order:AppointedTo (me) then return self:ChangeTo (LegsGuard:New ({ order = order }), "Take over the patrol") end
		return self:ChangeTo (LegsHold:New ({ order = order }), "Stand by")
	end
	if me:LegsContact () then order:Engage () end
	if order:Signalled () then
		me:LegsHeadFor (order.alarm.at, GIB.GAIT.RUN)
		return self:Continue ()
	end
	local at, spot = me:LegsAt (), order:StackAt (me)
	if not spot or Geometry.Distance2D (at, spot) <= GIB.STAGE_REACH then
		order:Staged (me, me:Now ())
		me:LegsHeadFor (spot or at, GIB.GAIT.REST)
	else
		me:LegsHeadFor (spot, GIB.GAIT.WALK)
	end
	return self:Continue ()
end

Orders.Register (
	{
		kind = "Occupy",
		action = LegsOccupy,
		awaiting = function (order) return order.alarm ~= nil and not order.routed and not order:Signalled () and not order:Engaged () end,
		underway = function (order) return order.alarm ~= nil and not order.routed end
	}
)
