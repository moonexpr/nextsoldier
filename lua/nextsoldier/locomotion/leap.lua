-- A walker's jump onto a ledge as an arc it is moved along (the AI war's
-- soldiers: ws/sh_war_soldier.lua's CustomClimbing), not left to physics:
-- a jump pushed at a wall hits its face and falls back, where an arc set
-- each tick lands. The walker rises first and only then moves across, so
-- its feet are above the lip wherever the wall stands between it and the
-- ledge: by halfway it has risen 7/8 of the way to CLEARANCE above the lip
-- (above the lip for any ledge up to 7 * CLEARANCE), and it crosses in the
-- second half, ending OVER past the lip.
local sqrt = math.sqrt
local max, min = math.max, math.min
local Lerp = math.scalar.Lerp
module ("nextsoldier.locomotion.leap")

CLEARANCE = 10 -- how far above the lip the arc ends
OVER = 16 -- how far past the lip, across, the arc ends
DURATION = 0.45 -- seconds the arc takes

-- The point of the arc from `from` onto the ledge (its lip, the point the
-- walker stands on at the top) at t, the share of DURATION gone (past 1:
-- the end).
function Arc (from, ledge, t)
	t = min (t, 1)
	local dx, dy = ledge.x - from.x, ledge.y - from.y
	local reach = sqrt (dx * dx + dy * dy)
	local ux, uy = 0, 0
	if reach > 0 then ux, uy = dx / reach, dy / reach end
	local across = 0
	if t > 0.5 then across = ((t - 0.5) / 0.5) ^ 2 end
	local up = 1 - (1 - t) ^ 3
	local distance = (reach + OVER) * across
	if reach == 0 then distance = 0 end
	return
	{
		x = from.x + ux * distance,
		y = from.y + uy * distance,
		z = from.z + (ledge.z + CLEARANCE - from.z) * up
	}
end

-- Where a jump its path asks for lands, the path's segment after the jump's
-- being `after`: a climb's segment stands at the ledge's foot, so it lands on
-- the area above, where it is nearest the walker (the lip, as the engine's
-- PathFollower::Climbing finds it; the path may go on far across it); a gap's,
-- where the path goes on.
function Landing (after, from, climbing)
	if climbing then return after.area:GetClosestPointOnArea (from) end
	return after.pos
end

-- A vault: over an obstacle the walker cannot stand on (a railing, its top
-- at `top`), onto the floor beyond (`land`), which may lie far lower. Up
-- to VAULT_RISE of the way it rises straight up to CLEARANCE above the top;
-- by VAULT_CROSS it has crossed to OVER past the top, still that high; then
-- it moves on to the landing, falling ever faster, and ends on it.
VAULT_RISE, VAULT_CROSS = 0.3, 0.6
VAULT_DURATION = 0.7 -- seconds the vault takes

-- q = { from, top, land, maxHeight (the walker's climb), maxDrop (the fall
-- it survives) }: whether the vault is one it can make, the top no higher
-- than it climbs above it, the landing below the top and no farther below
-- it than it falls.
function VaultFits (q)
	return q.top.z - q.from.z <= q.maxHeight and q.land.z < q.top.z and q.from.z - q.land.z <= q.maxDrop
end

function Vault (from, top, land, t)
	t = min (t, 1)
	local apex = top.z + CLEARANCE
	if t <= VAULT_RISE then
		local s = 1 - (1 - t / VAULT_RISE) ^ 2
		return { x = from.x, y = from.y, z = Lerp (from.z, apex, s) }
	end
	local dx, dy = top.x - from.x, top.y - from.y
	local reach = sqrt (dx * dx + dy * dy)
	local ux, uy = 0, 0
	if reach > 0 then ux, uy = dx / reach, dy / reach end
	local overX, overY = top.x + ux * OVER, top.y + uy * OVER
	if t <= VAULT_CROSS then
		local s = (t - VAULT_RISE) / (VAULT_CROSS - VAULT_RISE)
		return { x = Lerp (from.x, overX, s), y = Lerp (from.y, overY, s), z = apex }
	end
	local s = (t - VAULT_CROSS) / (1 - VAULT_CROSS)
	return { x = Lerp (overX, land.x, s), y = Lerp (overY, land.y, s), z = Lerp (apex, land.z, s * s) }
end

-- A sprint jump: a running jump across what a step does not cross, onto a ledge or across a
-- gap, as a player sprint-jumps onto cp_steel's last point. It flies a real arc: across at
-- most `run` (its run speed), up at most what its jump `height` gives under `gravity`
-- (sqrt(2 * gravity * height)), landing `rise` above where it left (below: negative). Where
-- it can land, the flight takes the least upward speed it can (the slowest it may cross, at
-- most its run), so it clears no higher than it must.
--
-- SprintFlight(from, to, run, height, gravity) -> { duration, across (speed), up (speed) }, or
-- nil where the jump falls short; SprintArc(from, to, flight, gravity, t) -> the point at t,
-- the share of its duration gone; SprintReach(run, height, gravity, rise) -> how far across
-- the farthest such jump carries, nil for a rise above its jump.
function SprintFlight (from, to, run, height, gravity)
	local dx, dy = to.x - from.x, to.y - from.y
	local distance = sqrt (dx * dx + dy * dy)
	local rise = to.z - from.z
	local most = sqrt (2 * gravity * height)
	if rise > height or run <= 0 then return nil end
	-- no slower across than its run allows; for a rise, no quicker than the climb wants
	local duration = distance / run
	if rise > 0 then duration = max (duration, sqrt (2 * rise / gravity)) end
	if duration <= 0 then return nil end
	local up = rise / duration + gravity * duration / 2
	if up > most then return nil end
	return { duration = duration, across = distance / duration, up = up }
end

function SprintArc (from, to, flight, gravity, t)
	t = max (0, min (t, 1))
	local time = flight.duration * t
	return
	{
		x = Lerp (from.x, to.x, t),
		y = Lerp (from.y, to.y, t),
		z = from.z + flight.up * time - gravity * time * time / 2
	}
end

function SprintReach (run, height, gravity, rise)
	if rise > height then return nil end
	local most = sqrt (2 * gravity * height)
	-- the later of the two times the flight passes the landing's height
	local duration = (most + sqrt (most * most - 2 * gravity * rise)) / gravity
	return run * duration
end
