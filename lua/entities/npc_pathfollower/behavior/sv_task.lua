-- A task's rules (ns_pathfollower_send): a follower sent from one point to
-- another, watched for headway, recovered and nudged when it has none, and
-- reported once it arrives or its time is out. Positions are anything with
-- x, y, z; init.lua shows it what the bot sees each update and acts on what
-- it asks.
--   New(goal, from, now, seconds) -> a task (seconds: DEFAULT_SECONDS)
--   Step(task, seen, now) -> "arrived" or "timed out" when it ends, else
--     nil and what it asks: { repath = whether its path is planned again,
--     hop = the waypoint it is nudged toward, or nil }
--     seen: { pos, arrived, path (its path, compared by identity, or nil),
--             segments () (that path's, { type, pos } each, asked only of a
--             path not seen before), result (what its
--             move answered), hop (a nudge taken: "hopped" or "vaulted") }
--   Report(task, status, pos, now, map) -> the report; the task is done
--   Kinds(segments), Steps(segments)   a path's waypoints by kind, and where
--                                      it leaves the ground
local floor, format, sort, concat = math.floor, string.format, table.sort, table.concat
local ipairs, pairs, sqrt, tostring = ipairs, pairs, math.sqrt, tostring

local _M = {}
setfenv (1, _M)

-- Within ARRIVE of its goal it has arrived (init.lua asks its locomotion).
ARRIVE = 48
-- Moving less than PROGRESS in RECOVER_AFTER seconds, it recovers: its path
-- planned again; after NUDGE_AFTER recoveries running, it is nudged as well
-- (a hop or a vault toward its path's next waypoint). Headway is movement,
-- not nearing the goal: a stairway winding away from the goal is headway.
PROGRESS, RECOVER_AFTER, NUDGE_AFTER = 32, 3, 2
-- A fall of more than this between two updates is marked.
DROP_MARK = 64
DEFAULT_SECONDS = 60

-- A path's waypoints by kind (the engine's segment types).
SEGMENT_KINDS = { [0] = "ground", "drop", "climb", "gap", "ladder up", "ladder down" }
local GROUND = 0

-- What its moves answer, noted as they change: the list and what is said.
local RESULTS =
{
	unreachable = { "failures", "no path to the goal" },
	obstacle = { "marks", "held by an obstacle" }
}

local function Round (x) return floor (x + 0.5) end
local function Hundredths (x) return floor (x * 100 + 0.5) / 100 end
local function Point (p) return { x = Round (p.x), y = Round (p.y), z = Round (p.z) } end

local function Distance (a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return sqrt (dx * dx + dy * dy + dz * dz)
end

local function KindOf (segment) return SEGMENT_KINDS [segment.type] or tostring (segment.type) end

function Kinds (segments)
	local kinds = {}
	for _, segment in ipairs (segments) do
		local kind = KindOf (segment)
		kinds [kind] = (kinds [kind] or 0) + 1
	end
	return kinds
end

function Steps (segments)
	local steps = {}
	for _, segment in ipairs (segments) do
		if segment.type ~= GROUND then steps [#steps + 1] = { kind = KindOf (segment), pos = Point (segment.pos) } end
	end
	return steps
end

-- A path's shape, its kinds counted: two paths the same shape go the same way.
local function Shape (kinds)
	local parts = {}
	for kind, count in pairs (kinds) do parts [#parts + 1] = kind .. "=" .. count end
	sort (parts)
	return concat (parts, ",")
end

function New (goal, from, now, seconds)
	return
	{
		goal = goal,
		from = from,
		started = now,
		deadline = now + (seconds or DEFAULT_SECONDS),
		nearest = Distance (from, goal),
		progressAt = now,
		progressPos = from,
		recoveriesRunning = 0,
		failures = {},
		recoveries = {},
		nudges = {},
		marks = {}
	}
end

-- One entry of the report's lists, with when (seconds into the task) and where.
local function Note (task, list, now, pos, what, detail)
	local entries = task [list]
	entries [#entries + 1] = { at = Hundredths (now - task.started), pos = Point (pos), what = what, detail = detail }
end

-- A path planned again marked only when it goes another way (its waypoints' kinds).
local function NotePath (task, seen, now)
	local path = seen.path
	if path == nil or path == task.path then return end
	task.path = path
	local segments = seen.segments ()
	local kinds = Kinds (segments)
	local shape = Shape (kinds)
	if shape == task.shape then return end
	task.shape = shape
	Note (task, "marks", now, seen.pos, "path planned", { kinds = kinds, steps = Steps (segments) })
end

local function NoteResult (task, seen, now)
	local result = seen.result
	if result == task.result then return end
	task.result = result
	local noted = RESULTS [result]
	if noted then Note (task, noted [1], now, seen.pos, noted [2]) end
end

-- No headway for RECOVER_AFTER: its path planned again, and with NUDGE_AFTER recoveries
-- running, a hop toward its waypoint.
local function Recover (task, seen, now, asks)
	local pos = seen.pos
	if Distance (pos, task.progressPos) >= PROGRESS then
		task.progressAt, task.progressPos, task.recoveriesRunning = now, pos, 0
		return
	end
	if now - task.progressAt < RECOVER_AFTER then return end
	task.progressAt = now
	task.recoveriesRunning = task.recoveriesRunning + 1
	asks.repath = true
	Note (task, "recoveries", now, pos, "no headway: path planned again",
		format ("%.0f units from the goal", Distance (pos, task.goal)))
	if task.recoveriesRunning >= NUDGE_AFTER and seen.waypoint then
		asks.hop = seen.waypoint
		Note (task, "nudges", now, pos, "hop toward the next waypoint")
	end
end

function Step (task, seen, now)
	local pos = seen.pos
	local distance = Distance (pos, task.goal)
	if distance < task.nearest then task.nearest = distance end
	if seen.arrived then return "arrived" end
	if now >= task.deadline then return "timed out" end
	if task.lastZ and task.lastZ - pos.z > DROP_MARK then
		Note (task, "marks", now, pos, "dropped", format ("%.0f units", task.lastZ - pos.z))
	end
	task.lastZ = pos.z
	if seen.hop then Note (task, "nudges", now, pos, seen.hop) end
	NotePath (task, seen, now)
	NoteResult (task, seen, now)
	local asks = { repath = false, hop = nil }
	Recover (task, seen, now, asks)
	return nil, asks
end

function Report (task, status, pos, now, map)
	task.done = true
	if status ~= "arrived" then
		Note (task, "failures", now, pos, status, format ("%.0f units from the goal", Distance (pos, task.goal)))
	end
	return
	{
		map = map,
		status = status,
		seconds = Hundredths (now - task.started),
		from = Point (task.from),
		goal = Point (task.goal),
		ended = Point (pos),
		nearest = Round (task.nearest),
		failures = task.failures,
		recoveries = task.recoveries,
		nudges = task.nudges,
		marks = task.marks
	}
end

return _M
