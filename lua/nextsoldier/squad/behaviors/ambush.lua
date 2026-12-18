-- An ambush: a squad lies in wait inside a room, beside the entrance the most of the enemy's flow
-- comes in by, where one walking up to it does not see (room.watched), and is sprung by its leader
-- ("Now!") once one of it sees an enemy within SPRING_RANGE of the entrance, or is hurt. Lying in
-- wait it is a mission awaiting its leader's word: its members hold their fire.
local Action = nextbot2.behavior.action
local Orders = nextsoldier.squad.orders
local Radio = nextsoldier.squad.comms.radio
local Legs = nextsoldier.squad.behaviors.legs
local GIB = nextsoldier.behavior.gib_behaviors
local Geometry = math.geometry
local ipairs, error = ipairs, error
module ("nextsoldier.squad.behaviors.ambush")

--- How far from the entrance the members lie in wait (`AMBUSH_REACH`), and how near it an enemy
--- springs the ambush (`SPRING_RANGE`), in units.
AMBUSH_REACH, SPRING_RANGE = 320, 300
--- What a squad's battery gains from an ambush sprung on sight. One sprung by a member hurt gains
--- nothing.
AMBUSH_REWARD = 30

--- An ambush's order: an order on a room, which hides its members by the entrance and is sprung once.
--- `Ambush` makes one.
---@class nextsoldier.squad.behaviors.ambush.Ambush : nextsoldier.behavior.group_identity.Order
local Lurk = Orders.Kind ()

--- Gives each member a place within `AMBUSH_REACH` of the entrance, hidden from one walking up to it,
--- `spacing` apart, nearest the entrance. The squad is as many as it is given members.
---@param members table The members' positions, a list of points.
---@param spacing number How far apart the places are, in units.
---@param admit? function `admit (slot)`, where a body would stand for a slot, or nil where none can.
--- Every slot is admitted where it is left out.
---@return table places Each member's place by its index in `members`, a point; a member the room
--- left no hidden place for has none.
function Lurk:Places (members, spacing, admit)
	admit = admit or function (slot) return slot end
	self.size = #members
	local room, entrance = self.room, self.entrance
	local hidden = {}
	for _, p in ipairs (Legs.Floor (room, spacing, admit)) do
		if Geometry.Distance2D (p, entrance) <= AMBUSH_REACH and Legs.Hidden (room.watched, p, entrance) then
			hidden [#hidden + 1] = p
		end
	end
	return Legs.Assign (entrance, Legs.Nearest (hidden, entrance, #members, spacing), members)
end

--- Springs the ambush.
---@return boolean sprung True the one time it is sprung, false after.
function Lurk:Spring ()
	if self.sprung then return false end
	self.sprung = true
	return true
end

--- Whether the ambush has been sprung.
---@return boolean sprung True once `Spring` has sprung it.
function Lurk:Sprung () return self.sprung == true end

--- Makes an ambush's order on a room, by the entrance the most of the enemy's flow comes in by. A room
--- without `watched`, or with no entrance the enemy is known to come in by, raises an error, blamed
--- on the caller.
---@param room table The room, as an assault's: `{ lo, hi, center, entrances, exits, watched }`, each
--- entrance `{ pos, enemyFlow }`, and `watched (point, entrance)` whether one walking up to the
--- entrance sees the point.
---@return nextsoldier.squad.behaviors.ambush.Ambush order The order.
function Ambush (room)
	if not room.watched then error ("an ambush lies out of its enemy's sight: the room's watched", 2) end
	local entrance
	for _, e in ipairs (room.entrances or {}) do
		if (e.enemyFlow or 0) > 0 and (not entrance or e.enemyFlow > entrance.enemyFlow) then entrance = e end
	end
	if not entrance then error ("an ambush waits where the enemy comes in: no entrance has the enemy's flow", 2) end
	return Orders.New (Lurk, { kind = "Ambush", point = room.center, entrance = entrance.pos, room = room, exits = room.exits })
end

--- An ambush's legs action. A member runs to its place and crouches there. The member that sees an
--- enemy near the entrance, or is hurt, reports it, and the leader springs the ambush, calling "Now!".
--- Sprung, the members fight from where they lie, and falling back they evacuate.
---@class nextsoldier.squad.behaviors.ambush.LegsAmbush
---@type nextsoldier.squad.behaviors.ambush.LegsAmbush
LegsAmbush = Action.Extend ("LegsAmbush", "Legs")

-- It contains nothing: lying in wait is all it does.
function LegsAmbush:InitialContainedAction () return nil end

function LegsAmbush:Update (me)
	local result = Legs.OnOrders (self, me)
	if result.type ~= Action.CONTINUE then return result end
	local order = self.order
	local fall = Legs.Evacuating (self)
	if fall then return fall end
	if not order:Sprung () then
		local enemy = me:LegsEnemyAt ()
		local sighted = enemy and Geometry.Distance2D (enemy, order.entrance) <= SPRING_RANGE
		if sighted then
			order.reported = order.reported or "sighted"
		elseif me:LegsHurt () then
			order.reported = order.reported or "hurt"
		end
		if order.reported and order.leader == me and order:Spring () then
			Legs.Speak (me, order, Radio.SQUAD, "NOW")
			-- sprung on sight, not hurt into it: an ambush made, which recharges the squad and its leader
			if order.reported == "sighted" then
				if order.battery then order.battery:Reward (me:Now (), AMBUSH_REWARD) end
				if me.RewardBattery then me:RewardBattery ("AmbushReward") end
			end
		end
	end
	local place = me:LegsPlace () or me:LegsAt ()
	local there = Geometry.Distance2D (me:LegsAt (), place) <= GIB.STAGE_REACH
	me:LegsHeadFor (place, there and GIB.GAIT.REST or GIB.GAIT.RUN)
	return self:Continue ()
end

Orders.Register (
	{
		kind = "Ambush",
		action = LegsAmbush,
		awaiting = function (order) return not order.routed and not order:Sprung () end,
		underway = function (order) return not order.routed end
	}
)
