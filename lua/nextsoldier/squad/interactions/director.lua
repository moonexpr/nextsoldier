-- A squad's director: who its leader answers to (Overwatch, for the Combine), given by the mode
-- hosting the squad. Before the squad leaves a place it holds, its leader asks the director for
-- clearance (REQUEST_VACATE) and waits; the director answers over the radio with one of ANSWERS:
--   VACATE    clear to go: the squad leaves on its leader's word
--   DEFEND    hold the location: a plan comes with it (decision.plan: PATROL or AMBUSH)
--   ATTACK    assault the next room: its target comes with it (decision.target)
--   STANDBY   stand by: the squad stands down where it is, its leader appointing a new patrol
-- DEFEND and ATTACK are new orders the mode hosting the squad gives it (Directive), the leader only
-- acknowledging them (COPY). The leader marks a directive met as it carries it out (occupy's leader:
-- VACATE as the squad moves in, STANDBY as it stands down, DEFEND and ATTACK as it acknowledges).
local Port = core.port
local Radio = nextsoldier.squad.comms.radio
local error, tostring, pairs, min = error, tostring, pairs, math.min
module ("nextsoldier.squad.interactions.director")

--- The director port, a `core.port`: what a squad's director answers. The mode hosting the squad
--- implements it.
---@class nextsoldier.squad.interactions.director.PORT
---@field Request fun(self, order: table, request: table): nil Hears a leader's request for
--- clearance on its order, `{ kind, at, missing }`: what it asks for, `VACATE`, where the missing
--- guard was last heard from, and how many guards are missing. The director answers with `Answer`,
--- at once or later.
---@type nextsoldier.squad.interactions.director.PORT
PORT = Port.New ("SquadDirector", { "Request" })

--- The director's answers, a set: `VACATE`, `DEFEND`, `ATTACK` and `STANDBY`.
---@type table
ANSWERS = { VACATE = true, DEFEND = true, ATTACK = true, STANDBY = true }

--- How long, in seconds, a directive may stand unmet before its squad counts as failing it wholly.
ADHERENCE_GRACE = 10
--- What a squad's battery gains as a directive is met (`MET_REWARD`), and what it loses once as one is
--- failed wholly (`FAILED_COST`).
MET_REWARD, FAILED_COST = 15, 20

--- Gives an order its director. A director that does not answer `PORT` raises an error naming what
--- it lacks.
---@param order table The order.
---@param director table The director.
---@return nil
function Set (order, director)
	PORT:Check (director)
	order.director = director
end

--- Asks the order's director, once. With no director, the leader's own word stands, and the squad
--- is cleared to vacate.
---@param order table The order.
---@param request table What the leader asks for, `{ kind, ... }`, handed to the director as it is.
---@return boolean asked True the first time, false once it has been asked.
function Request (order, request)
	if order.requested then return false end
	order.requested = true
	if order.director then
		order.director:Request (order, request)
	else
		order.directive = { kind = "VACATE" }
	end
	return true
end

--- The director's answer to the leader, said over the radio and kept as the order's directive. An
--- unknown kind raises an error, which is our bug.
---@param order table The order.
---@param kind string The answer, a key of `ANSWERS`.
---@param decision table|nil What comes with it: a plan for `DEFEND`, a target for `ATTACK`.
---@return table entry The radio's entry, from the director to the leader.
function Answer (order, kind, decision)
	if not ANSWERS [kind] then error ("no director's answer " .. tostring (kind), 2) end
	local directive = { kind = kind }
	for key, value in pairs (decision or {}) do directive [key] = value end
	directive.kind = kind
	order.directive = directive
	return Radio.Say (order, Radio.DIRECTOR, order.leader, kind)
end

--- The director's answer on an order.
---@param order table The order.
---@return table|nil directive `{ kind, ... }`, the answer with what came with it, or nil while none is
--- given.
function Directive (order) return order.directive end

--- Whether the order's director has been asked.
---@param order table The order.
---@return boolean requested True once `Request` has asked it.
function Requested (order) return order.requested == true end

--- Forgets the order's request and its answer, so that the leader may ask again.
---@param order table The order.
---@return nil
function Forget (order) order.requested, order.directive = nil, nil end

--- Marks the order's directive as carried out, once, and rewards its squad's battery with
--- `MET_REWARD`. With no directive it does nothing.
---@param order table The order.
---@return nil
function Met (order)
	local directive = order.directive
	if not directive or directive.met then return end
	directive.met = true
	if order.battery then order.battery:Reward (nil, MET_REWARD) end
end

--- How well the squad keeps to its directive: a commander failing its director, and its squad with
--- it. The first time it falls to 0, the squad's battery loses `FAILED_COST`.
---@param order table|nil The order, or nil for none.
---@param now number The time, in seconds.
---@return number adherence 1 with no directive or one met; else falling to 0 over `ADHERENCE_GRACE`
--- seconds from when it was first asked of.
function Adherence (order, now)
	local directive = order and order.directive
	if not directive or directive.met then return 1 end
	directive.since = directive.since or now
	local adherence = 1 - min (1, (now - directive.since) / ADHERENCE_GRACE)
	if adherence <= 0 and not directive.failed then
		directive.failed = true
		if order.battery then order.battery:Draw (now, FAILED_COST) end
	end
	return adherence
end
