-- The move a behaviour asks its locomotion for, and how it is settled: both bodies' one contract
-- (base_nextbot2's locomotion and a bot player's). A behaviour gives an intent (FollowPath,
-- ChasePath, PrecisePath) and hears how it ended; it holds no path. Its locomotion keeps the
-- move, steps it, and tells its behaviours once it settles:
--   OnMoveToSuccess (me, move)          it arrived
--   OnMoveToFailure (me, move, reason)  it cannot get there (FAIL_*: Valve's MoveToFailureType)
-- Each carries the move it settles, the value the intent returned, so an action can tell its own
-- move from one asked before it. A move replaced by another, or stopped, ends quietly.
--
--   Mover(tell[, routes]) -> a bot's mover: Start(kind, goal[, how]) -> the move (the one under way where it
--     asks the same), Current(), Stop(), Settle(status[, reason]) ("unreachable" fails for no
--     path, "obstacle" for stuck, "failed" for the reason named); tell(event, move, reason)
--   Arrived(pos, goal, within, height) -> whether a body has come to its goal, the rule both arrive by
local error, pairs, setmetatable, tostring, type = error, pairs, setmetatable, tostring, type
module ("nextbot2.locomotion.move")

-- The kinds of move, each a pursuit mode of its locomotion: to a moving target (led, repathed
-- often), to a goal that stands, and to a spot to stand on exactly.
CHASE, FOLLOW, PRECISE = "chase", "follow", "precise"
local KINDS = { [CHASE] = true, [FOLLOW] = true, [PRECISE] = true }

-- The route a move takes when it names none: its body's own pricing (GetLinkCost, annotations).
DEFAULT_ROUTE = "default"

-- The events that settle a move.
SUCCESS, FAILURE = "OnMoveToSuccess", "OnMoveToFailure"

--- Why a move failed, as `OnMoveToFailure` is told (Valve's MoveToFailureType): the engine's search
--- found no way there, or the body got stuck on the way. Each body reports the one its engine gives.
FAIL_NO_PATH_EXISTS, FAIL_STUCK = 0, 1

-- What a locomotion's step answers, and what it settles: an arrival, a failure, or nothing (under
-- way, or a hop or a vault taken on the way).
local SETTLES =
{
	reached     = SUCCESS,
	unreachable = FAILURE,
	obstacle    = FAILURE,
	failed      = FAILURE,
	moving      = false,
	hopped      = false,
	vaulted     = false
}

-- The reason a failing step gives where its caller names none: no path found, or its engine
-- locomotion stuck (base_nextbot2's "obstacle", GMod's IsStuck).
local REASONS = { unreachable = FAIL_NO_PATH_EXISTS, obstacle = FAIL_STUCK, failed = FAIL_NO_PATH_EXISTS }

local MoverClass = {}
MoverClass.__index = MoverClass

-- Whether two goals are one: the same entity or point (a Vector compares by value), or tables
-- equal by value.
local function SameGoal (a, b)
	if a == b then return true end
	if type (a) ~= "table" or type (b) ~= "table" then return false end
	return a.x == b.x and a.y == b.y and a.z == b.z
end

local ONLY_DEFAULT = { [DEFAULT_ROUTE] = true }

-- Mover(tell[, routes]) -> a bot's mover, none under way: tell(event, move, reason) is how its
-- behaviours hear a move settle; routes (name -> true) the routes its body takes, the default
-- alone where it names none.
function Mover (tell, routes)
	return setmetatable ({ tell = tell, routes = routes or ONLY_DEFAULT, current = nil }, MoverClass)
end

-- Start(kind, goal[, how]) -> the move under way: how { tolerance?, route? }. Asked for the same
-- (kind, goal and route) as the one under way, that one; else a new one, the one before ended
-- quietly.
function MoverClass:Start (kind, goal, how)
	if not KINDS [kind] then error ("no kind of move is " .. tostring (kind), 2) end
	local route = how and how.route or DEFAULT_ROUTE
	if not self.routes [route] then error ("no route its body takes is " .. tostring (route), 2) end
	local current = self.current
	if current and current.kind == kind and current.route == route and SameGoal (current.goal, goal) then
		return current
	end
	local move = { kind = kind, goal = goal, tolerance = how and how.tolerance, route = route }
	self.current = move
	return move
end

function MoverClass:Current () return self.current end

-- Its move ended quietly: none under way.
function MoverClass:Stop () self.current = nil end

-- Settle(status[, reason]): what its locomotion's step answered of the move under way. An arrival
-- or a failure settles it and is told, the move first let go so a listener may start the next.
function MoverClass:Settle (status, reason)
	local event = SETTLES [status]
	if event == nil then error ("no locomotion answers " .. tostring (status), 2) end
	local move = self.current
	if not (event and move) then return end
	self.current = nil
	if event == FAILURE then
		self.tell (event, move, reason or REASONS [status])
	else
		self.tell (event, move)
	end
end

--- Whether a body at pos has come to its goal, the one rule both bodies arrive by (base_nextbot2's
--- locomotion and a bot player's HasArrivedAt): within `within` across the ground, and the goal no
--- further below its feet than its height (a wide body rides a slope well above the floor under
--- it; a deck overhead is another place) nor further above them than `within`.
---@param pos table Where the body stands, as `{ x, y, z }`.
---@param goal table Where it is going, as `{ x, y, z }`.
---@param within number How near counts, in units.
---@param height number The body's height, in units.
---@return boolean arrived True once the body has come to its goal.
function Arrived (pos, goal, within, height)
	local dx, dy, rise = pos.x - goal.x, pos.y - goal.y, pos.z - goal.z
	return dx * dx + dy * dy <= within * within and rise <= height and rise >= -within
end
