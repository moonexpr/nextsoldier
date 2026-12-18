-- The move a behaviour asks its locomotion for, and how it is settled: both bodies' one contract
-- (base_nextbot2's locomotion and a bot player's). A behaviour gives an intent (FollowPath,
-- ChasePath, PrecisePath) and hears how it ended; it holds no path. Its locomotion keeps the
-- move, steps it, and tells its behaviours once it settles: OnMoveToSuccess (me, move) where it
-- arrived, OnMoveToFailure (me, move, reason) where it cannot get there (FAIL_*: Valve's
-- MoveToFailureType). Each carries the move it settles, the value the intent returned, so an
-- action can tell its own move from one asked before it. A move replaced by another, or stopped,
-- ends quietly.
local error, pairs, setmetatable, tostring, type = error, pairs, setmetatable, tostring, type
module ("nextbot2.locomotion.move")

--- The kinds of move, each a pursuit mode of its locomotion: `CHASE` toward a moving target, led and
--- planned again often; `FOLLOW` toward a goal that stands; and `PRECISE` to a spot to stand on
--- exactly.
CHASE, FOLLOW, PRECISE = "chase", "follow", "precise"
local KINDS = { [CHASE] = true, [FOLLOW] = true, [PRECISE] = true }

--- The route a move takes when it names none: its body's own pricing, by its `GetLinkCost` and the
--- annotations on the mesh.
DEFAULT_ROUTE = "default"

--- The names of the events that settle a move: `SUCCESS` where it arrived, and `FAILURE` where it
--- cannot get there.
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

--- An actor's moves, one kept at a time and none under way at first. Its body's locomotion starts a move
--- as a behaviour asks, settles it as each step answers, and tells the behaviours through `tell`.
---@class nextbot2.locomotion.move.MoverClass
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

--- Makes an actor's mover, with no move under way.
---@param tell function `tell (event, move, reason)`: how its behaviours hear a move settle, `event`
--- being `SUCCESS` or `FAILURE` and `reason` one of the `FAIL_*` on a failure.
---@param routes? table The names of the routes its body takes, each mapped to true; the default
--- route alone where it names none.
---@return nextbot2.locomotion.move.MoverClass mover The mover.
function Mover (tell, routes)
	return setmetatable ({ tell = tell, routes = routes or ONLY_DEFAULT, current = nil }, MoverClass)
end

--- Starts a move, or keeps the one under way where it is asked for the same kind, goal and route. A
--- new move ends the one before quietly. An unknown kind, or a route its body does not take, is
--- refused with an error.
---@param kind string `CHASE`, `FOLLOW` or `PRECISE`.
---@param goal Vector|Entity|table Where it goes: a point, or an entity where it stands.
---@param how? table `{ tolerance?, route? }`: how near counts, and the name of a route its body
--- takes (`DEFAULT_ROUTE` where none is named).
---@return table move The move under way, `{ kind, goal, tolerance, route }`.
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

--- The move under way.
---@return table|nil move The move, or nil where none is under way.
function MoverClass:Current () return self.current end

--- Ends the move under way quietly: no behaviour is told.
---@return nil
function MoverClass:Stop () self.current = nil end

--- Settles the move under way by what its locomotion's step answered. `"reached"` tells success;
--- `"unreachable"` tells failure with `FAIL_NO_PATH_EXISTS`, `"obstacle"` with `FAIL_STUCK`, and
--- `"failed"` with the reason given, `FAIL_NO_PATH_EXISTS` where none is. `"moving"`, `"hopped"` and
--- `"vaulted"` settle nothing, and any other status is refused with an error. The move is let go
--- before it is told, so a behaviour that hears it may start the next.
---@param status string What the step answered.
---@param reason? number A `FAIL_*`, for `"failed"`.
---@return nil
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
