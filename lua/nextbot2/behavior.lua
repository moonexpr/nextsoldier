-- NextBot2's behaviour: what every behaviour of a NextBot hears and is asked (its parts:
-- action, battery, intention).
local StateChart = generator.state_chart
local error, ipairs, setmetatable = error, ipairs, setmetatable
module ("nextbot2.behavior")

--- The names of the events an actor and its gamemode tell its actions: what the actor suffers and senses
--- (`OnInjured`, `OnSight`, `OnLostSight`, `OnContact`, `OnContactLost`, `OnNavAreaChanged`), a shot
--- heard (`OnHeard`) and a death seen (`OnOtherKilled`). One is sent with `nextbot2.engine.Event`.
---@type table
-- The behaviours that hear them are nextbot2.behavior.action's actions, which the engine runs, or
-- generator.state_chart's Behavior where there is no engine.
EVENTS = { "OnInjured", "OnSight", "OnLostSight", "OnContact", "OnContactLost", "OnNavAreaChanged", "OnHeard",
	"OnOtherKilled" }

--- The names of the queries an actor asks its actions, after TF2's actors' contextual queries:
--- `ShouldAttack`, `ShouldHurry`, `ShouldRetreat`, `ShouldPickUp`, `IsHindrance` and `ThreatToKeep`.
--- `ThreatToKeep` answers the threat the actor's orders keep to, such as a chase's target, which its
--- vision is pinned to once a think and ranks first.
---@type table
-- ThreatToKeep's ranking is TF2's SelectMoreDangerousThreat, decided in Rust.
QUERIES = { "ShouldAttack", "ShouldHurry", "ShouldRetreat", "ShouldPickUp", "IsHindrance", "ThreatToKeep" }
--- The queries of `QUERIES` answered yes or no: every one of them except `ThreatToKeep`, which
--- answers a threat.
---@type table
YES_NO_QUERIES = { "ShouldAttack", "ShouldHurry", "ShouldRetreat", "ShouldPickUp", "IsHindrance" }

--- A responder with no chart behind it. It answers each yes-or-no query as that query was set, and no
--- to one not yet set; it ignores every event.
---@class nextbot2.behavior.Responder
-- The path follower tool's checkboxes set it.
local ResponderClass = {}
ResponderClass.__index = ResponderClass

local function AsksYesOrNo (name)
	for _, query in ipairs (YES_NO_QUERIES) do
		if query == name then return true end
	end
	return false
end

--- Makes a responder that answers no to every yes-or-no query until it is set.
---@return nextbot2.behavior.Responder responder The responder.
function Responder ()
	return setmetatable ({ answers = {} }, ResponderClass)
end

--- Sets the responder's answer to a yes-or-no query. A name that is no yes-or-no query raises an
--- error.
---@param name string The query, one of `YES_NO_QUERIES`.
---@param yes boolean True to answer yes, false to answer no.
---@return nil
function ResponderClass:Set (name, yes)
	if not AsksYesOrNo (name) then error ("no bot asks " .. name, 2) end
	self.answers [name] = yes
end

--- Whether the responder answers yes to a query.
---@param name string The query.
---@return boolean yes True where it was set to answer yes.
function ResponderClass:Answers (name)
	return self.answers [name] == true
end

--- The responder's answer to a query, given as an action's answer would be.
---@param name string The query.
---@return number answer `generator.state_chart`'s `ANSWER_YES` or `ANSWER_NO` for a yes-or-no query,
--- and its `ANSWER_UNDEFINED` for any other.
function ResponderClass:Query (name)
	if not AsksYesOrNo (name) then return StateChart.ANSWER_UNDEFINED end
	return self:Answers (name) and StateChart.ANSWER_YES or StateChart.ANSWER_NO
end

--- Hears an event, and does nothing.
---@return nil
function ResponderClass:Event () end
