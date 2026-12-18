-- A squad member's main stack: what it fights, apart from its leggings (NextLegs,
-- behavior.group_identity and gib_behaviors), which put its feet where its squad's order says. On
-- a mission its leader has yet to activate (nextsoldier.squad.orders' Awaiting: an assault before
-- its signal, an ambush before it is sprung, an occupation stacked up before its word), it listens:
-- it holds its fire and its instinctive reactions, so none gives the squad away. Activated, or with
-- no mission, it fights as any soldier does. Its leader killed with the mission under way, the
-- first to hear of it abandons the mission and calls the fall back (squad.interactions.command).
-- Its order is me:LegsOrder() (nil for none); it calls out by me:LegsSay(line, call).
local Action = nextbot2.behavior.action
local Orders = nextsoldier.squad.orders
local Command = nextsoldier.squad.interactions.command
module ("nextsoldier.squad.behaviors.member")

--- A squad member's root: it listens on a mission awaiting its leader, and fights otherwise. Each
--- update it hears whether its leader was killed with the mission under way, and abandons the
--- mission where it is the first to hear.
---@class nextsoldier.squad.behaviors.member.SquadMember
---@type nextsoldier.squad.behaviors.member.SquadMember
SquadMember = Action.Extend ("SquadMember")
--- A member listening: it answers `ShouldAttack` no, and becomes `SquadMemberCombat` once its order
--- no longer awaits its leader.
---@class nextsoldier.squad.behaviors.member.SquadMemberListen
---@type nextsoldier.squad.behaviors.member.SquadMemberListen
SquadMemberListen = Action.Extend ("SquadMemberListen")
--- A member fighting: it answers `ShouldAttack` yes, and becomes `SquadMemberListen` once a new
--- mission awaits its leader.
---@class nextsoldier.squad.behaviors.member.SquadMemberCombat
---@type nextsoldier.squad.behaviors.member.SquadMemberCombat
SquadMemberCombat = Action.Extend ("SquadMemberCombat")

local function Listening (me) return Orders.Awaiting (me:LegsOrder ()) end

function SquadMember:InitialContainedAction (me)
	if Listening (me) then return SquadMemberListen:New () end
	return SquadMemberCombat:New ()
end

function SquadMember:Update (me)
	local order = me:LegsOrder ()
	local call = order and Command.Abandon (order, me)
	if call then me:LegsSay (call.text, call) end
	return self:Continue ()
end

function SquadMemberListen:Update (me)
	if Listening (me) then return self:Continue () end
	return self:ChangeTo (SquadMemberCombat:New (), "Activated")
end

function SquadMemberListen:ShouldAttack () return Action.ANSWER_NO end

function SquadMemberCombat:Update (me)
	if not Listening (me) then return self:Continue () end
	return self:ChangeTo (SquadMemberListen:New (), "On a mission")
end

function SquadMemberCombat:ShouldAttack () return Action.ANSWER_YES end
