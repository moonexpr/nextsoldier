-- NextBot2's behaviour: what every behaviour of a NextBot hears and is asked (its parts:
-- action, battery, intention).
local StateChart = generator.state_chart
local error, ipairs, setmetatable = error, ipairs, setmetatable
module ("nextbot2.behavior")

-- What a bot's behaviours hear and are asked (nextbot2.behavior.action's actions, which
-- the engine runs; generator.state_chart's Behavior where there is no engine):
--   EVENTS      what the soldier and the war tell its behaviours: what the
--               soldier suffers and senses (OnInjured, OnSight, OnLostSight,
--               OnContact, OnContactLost, OnNavAreaChanged), a shot heard
--               (OnHeard) and a death seen (OnOtherKilled)
--   QUERIES     what the soldier asks them, as TF2's bots' contextual
--               queries: ShouldAttack, ShouldHurry, ShouldRetreat,
--               ShouldPickUp; and ThreatToKeep, the threat its orders keep
--               to (a chase's target), pinned on its vision once a think,
--               which ranks it first (TF2's SelectMoreDangerousThreat, decided
--               in Rust)
EVENTS = { "OnInjured", "OnSight", "OnLostSight", "OnContact", "OnContactLost", "OnNavAreaChanged", "OnHeard",
	"OnOtherKilled" }

QUERIES = { "ShouldAttack", "ShouldHurry", "ShouldRetreat", "ShouldPickUp", "IsHindrance", "ThreatToKeep" }
-- Those answered yes or no (ThreatToKeep answers a threat). IsHindrance(me, blocker) is asked by
-- the engine's path follower of an entity across the path, or with blocker true for whether any
-- hindrance is possible at all, before it looks for one.
YES_NO_QUERIES = { "ShouldAttack", "ShouldHurry", "ShouldRetreat", "ShouldPickUp", "IsHindrance" }

-- A brain with no chart behind it (a soldier's Brain): it answers the
-- yes-or-no queries as it is set, no until then, and hears events as nothing.
-- The path follower tool's checkboxes set it.
local ResponderClass = {}
ResponderClass.__index = ResponderClass

local function AsksYesOrNo (name)
	for _, query in ipairs (YES_NO_QUERIES) do
		if query == name then return true end
	end
	return false
end

function Responder ()
	return setmetatable ({ answers = {} }, ResponderClass)
end

function ResponderClass:Set (name, yes)
	if not AsksYesOrNo (name) then error ("no bot asks " .. name, 2) end
	self.answers [name] = yes
end

function ResponderClass:Answers (name)
	return self.answers [name] == true
end

function ResponderClass:Query (name)
	if not AsksYesOrNo (name) then return StateChart.ANSWER_UNDEFINED end
	return self:Answers (name) and StateChart.ANSWER_YES or StateChart.ANSWER_NO
end

function ResponderClass:Event () end
