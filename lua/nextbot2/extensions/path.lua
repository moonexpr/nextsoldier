-- NextSoldier's Path, put in place of GMod's as this loads (server only): Path("chase"),
-- Path("follow") and Path("precise") make a PathFollower calibrated for that pursuit mode
-- (extensions/pursuit.lua): its lookahead and goal tolerance. GMod's own kinds,
-- Path("Follow") and Path("Chase"), are the engine's, passed through. Path also
-- holds pursuit's rules (Path.Decide, Path.Lead, Path.NewBudget...), so a
-- walker asks one name for its paths and how to keep them.
--
--   Path(mode, tolerance)       a follower for the mode named; tolerance, when
--                               given, in place of the mode's
--   Path.Calibrate(path, mode, tolerance)   a follower retuned to a mode
--   Path.SharedBudget()         what every bot's searches may spend in one tick together
--   Path.ComputeBudgeted(path, bot, goal, spec)   the engine's own search under that budget
--   Path.engine                 GMod's Path
local Pursuit = nextbot2.extensions.pursuit
local error, pairs, setmetatable, tostring, type = error, pairs, setmetatable, tostring, type

-- GMod's Path; loaded again (a reload), the engine's under the Path this put in place before,
-- so nothing stacks.
local enginePath = Path
if type (enginePath) == "table" and enginePath.engine then enginePath = enginePath.engine end

local function Calibrate (path, mode, tolerance)
	path:SetMinLookAheadDistance (mode.lookahead)
	path:SetGoalTolerance (tolerance or mode.tolerance)
	return path
end

local path = { engine = enginePath, Calibrate = Calibrate }
for name, value in pairs (Pursuit) do
	if path [name] == nil then path [name] = value end
end

-- The path searches every bot's ticks share (pursuit's budget), an NPC's and a bot player's
-- alike: nextbot2_path_budget_ms a tick.
local PATH_BUDGET = CreateConVar ("nextbot2_path_budget_ms", tostring (Pursuit.PATH_BUDGET * 1000), FCVAR_ARCHIVE,
	"What NextBot2 bots' path searches may spend together in one tick, in ms; the rest wait a tick (0: no limit)",
	0, 1000)
local sharedBudget = Pursuit.NewBudget ()

-- The one budget, as the convar says now.
function path.SharedBudget ()
	sharedBudget.seconds = PATH_BUDGET:GetFloat () / 1000
	return sharedBudget
end

-- follower's path for bot (a NextBot, or a bot player) to goal, by the engine's own search priced
-- by spec with no Lua a link (nextbot2.engine.ComputePath), under the tick's budget: whether it
-- found the goal, or nil where the tick's searches have spent it, to ask again next tick. What it
-- took is spent of the budget. Without the binary's search there is none: no Lua stands in for it.
function path.ComputeBudgeted (follower, bot, goal, spec)
	local compute = nextbot2.engine.ComputePath
	if not compute then
		error ("Path.ComputeBudgeted: the engine's search is not bound: " .. tostring (nextbot2.engine.ComputePathRefused), 2)
	end
	local budget, tick = path.SharedBudget (), engine.TickCount ()
	if not budget:Allows (tick) then return nil end
	local began = SysTime ()
	local found = compute (follower, bot, goal, spec)
	budget:Spend (tick, SysTime () - began)
	return found
end

Path = setmetatable (path,
	{
		__call = function (_, kind, tolerance)
			if kind == "Follow" or kind == "Chase" then return enginePath (kind) end
			return Calibrate (enginePath ("Follow"), Pursuit.Mode (kind), tolerance)
		end
	}
)
