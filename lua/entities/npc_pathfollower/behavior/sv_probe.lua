-- A probe's rules (nb2_probe): a follower's task of walking a list of points in order and
-- saying where it stalls. Stalled (no PROGRESS for STUCK_TIME), it tries the remedies in
-- turn, a fresh path, then a hop toward the point, each found; still stalled, the point is
-- found STUCK and it goes on to the next. A leg that keeps moving but takes LEG_TIME is
-- found SLOW and skipped the same way. Off the nav mesh for OFF_MESH_TIME (fallen into a
-- hole, onto a roof), it is found OFFMESH and put back where it last stood on the mesh.
-- Positions are anything with x, y, z; init.lua shows it what the follower sees each update
-- and acts on the order it gives.
--   New(points, now) -> a probe
--   Step(probe, seen, now) -> the order: { kind = MOVE, to }, { kind = REPATH, to },
--     { kind = HOP, to }, { kind = RECOVER, to } or { kind = DONE }
--     seen: { pos, onMesh (false: no nav area under it) }
--   Reached(probe)         how many points it reached
--   Findings(probe)        what it found, in order: { kind (REPATH, HOP, STUCK, SLOW,
--                          OFFMESH), index, point, at, t (seconds since it began) }
--   Untold(probe)          the events since last asked, reaches (REACHED) among them
--   Describe(event, total) an event as a line of a debug step
--   Report(probe, pos, now, map) -> the report once it is done
-- Carried over from nextsoldier.locomotion.probe (WetSands' lanes' probe), which it replaces.
local abs, floor, format, ipairs, sqrt = math.abs, math.floor, string.format, ipairs, math.sqrt

local _M = {}
setfenv (1, _M)

ARRIVE        = 48 -- across the ground
HEIGHT        = 36 -- up or down: a stair's or a slope's difference from the point
PROGRESS      = 24
STUCK_TIME    = 3
LEG_TIME      = 30
OFF_MESH_TIME = 5

MOVE, REPATH, HOP, RECOVER, DONE = "move", "repath", "hop", "recover", "done"
STUCK, SLOW, OFFMESH, REACHED    = "stuck", "slow", "offmesh", "reached"

-- The remedies, in the order a stall gets them.
local REMEDIES = { REPATH, HOP }

local function Round (x) return floor (x + 0.5) end
local function Hundredths (x) return floor (x * 100 + 0.5) / 100 end

local function Across (a, b)
	local dx, dy = a.x - b.x, a.y - b.y
	return sqrt (dx * dx + dy * dy)
end

function New (points, now)
	return
	{
		points   = points,
		index    = 1,
		reached  = 0,
		events   = {},
		told     = 0,
		started  = now,
		legStart = now
	}
end

local function Note (probe, kind, at, now)
	local events = probe.events
	events [#events + 1] =
	{
		kind  = kind,
		index = probe.index,
		point = probe.points [probe.index],
		at    = at,
		t     = Hundredths (now - probe.started)
	}
end

-- On to the next point, from pos at now.
local function Next (probe, pos, now)
	probe.index                               = probe.index + 1
	probe.legStart                            = now
	probe.anchor, probe.anchorAt, probe.stage = pos, now, 0
end

local function Walk (probe, pos, now)
	local point = probe.points [probe.index]
	while point and Across (pos, point) <= ARRIVE and abs (pos.z - point.z) <= HEIGHT do
		probe.reached = probe.reached + 1
		Note (probe, REACHED, pos, now)
		Next (probe, pos, now)
		point = probe.points [probe.index]
	end
	if not point then return { kind = DONE } end
	if not probe.anchor or Across (pos, probe.anchor) > PROGRESS then
		probe.anchor, probe.anchorAt, probe.stage = pos, now, 0
	end
	if now - probe.legStart >= LEG_TIME then
		Note (probe, SLOW, pos, now)
		Next (probe, pos, now)
		return Walk (probe, pos, now)
	end
	if now - probe.anchorAt > STUCK_TIME then
		probe.stage    = probe.stage + 1
		probe.anchorAt = now
		local remedy   = REMEDIES [probe.stage]
		if remedy then
			Note (probe, remedy, pos, now)
			return { kind = remedy, to = point }
		end
		Note (probe, STUCK, pos, now)
		Next (probe, pos, now)
		return Walk (probe, pos, now)
	end
	return { kind = MOVE, to = point }
end

function Step (probe, seen, now)
	local pos = seen.pos
	if seen.onMesh == false then
		probe.offSince = probe.offSince or now
		if probe.lastOnMesh and now - probe.offSince >= OFF_MESH_TIME then
			Note (probe, OFFMESH, pos, now)
			probe.offSince = nil
			probe.anchor, probe.anchorAt, probe.stage = probe.lastOnMesh, now, 0
			return { kind = RECOVER, to = probe.lastOnMesh }
		end
	else
		probe.offSince, probe.lastOnMesh = nil, pos
	end
	return Walk (probe, pos, now)
end

function Reached (probe) return probe.reached end

function Findings (probe)
	local findings = {}
	for _, event in ipairs (probe.events) do
		if event.kind ~= REACHED then findings [#findings + 1] = event end
	end
	return findings
end

function Untold (probe)
	local untold = {}
	for i = probe.told + 1, #probe.events do untold [#untold + 1] = probe.events [i] end
	probe.told = #probe.events
	return untold
end

local function Where (p) return format ("(%d %d %d)", Round (p.x), Round (p.y), Round (p.z)) end

function Describe (event, total)
	local text = format ("%s: point %d of %d %s", event.kind, event.index, total, Where (event.point))
	if event.kind == REACHED then return text end
	return text .. ", at " .. Where (event.at)
end

function Report (probe, pos, now, map)
	probe.done = true
	return
	{
		map      = map,
		points   = #probe.points,
		reached  = probe.reached,
		seconds  = Hundredths (now - probe.started),
		ended    = pos,
		findings = Findings (probe)
	}
end

return _M
