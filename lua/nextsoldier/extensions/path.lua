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
--   Path.engine                 GMod's Path
local Pursuit = nextsoldier.extensions.pursuit
local pairs, setmetatable, type = pairs, setmetatable, type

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

Path = setmetatable (path,
	{
		__call = function (_, kind, tolerance)
			if kind == "Follow" or kind == "Chase" then return enginePath (kind) end
			return Calibrate (enginePath ("Follow"), Pursuit.Mode (kind), tolerance)
		end
	}
)
