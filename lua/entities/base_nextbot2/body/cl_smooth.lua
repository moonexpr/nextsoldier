-- Where a client draws an NPC. The engine moves a NextBot only on its NextBot update
-- (nb_update_frequency: 0.1 s, so every 7th tick, 0.105 s), and a client interpolates
-- an entity over cl_interp (0.1 s by default): each step outlasts the window, and the
-- NPC halts and jumps on every one. Drawn from the positions the server sent, a little
-- longer behind than a step, it moves every frame. Its hitboxes stay the server's.
--
-- New() -> an NPC's samples
-- Observe(smooth, now, x, y, z, yaw): what the server says of it now; a sample when
--   it changed. After a rest, it sets off over a step, not over the rest; moved
--   farther than SNAP (a teleport), the samples before are forgotten.
-- At(smooth, now) -> { x, y, z, yaw } to draw it at, DELAY behind now, or nil with
--   no sample yet
local remove = table.remove
local _M = {}
setfenv (1, _M)

-- how far behind it is drawn: longer than the engine's step, and the jitter of
-- when a step reaches the client
DELAY = 0.15
-- a sample this long after the last ends a rest
REST = 0.25
-- after a rest, the step it sets off over
START = 0.1
-- moved farther than this between samples, it is drawn there at once
SNAP = 256
-- the samples it keeps
KEEP = 8

function New ()
	return { samples = {} }
end

local function Sample (t, x, y, z, yaw)
	return { t = t, x = x, y = y, z = z, yaw = yaw }
end

function Observe (smooth, now, x, y, z, yaw)
	local samples = smooth.samples
	local last = samples [#samples]
	if last then
		if last.x == x and last.y == y and last.z == z and last.yaw == yaw then return end
		local dx, dy, dz = x - last.x, y - last.y, z - last.z
		if dx * dx + dy * dy + dz * dz > SNAP * SNAP then
			samples = {}
			smooth.samples = samples
		elseif now - last.t > REST then
			samples [#samples + 1] = Sample (now - START, last.x, last.y, last.z, last.yaw)
		end
	end
	samples [#samples + 1] = Sample (now, x, y, z, yaw)
	while #samples > KEEP do remove (samples, 1) end
end

-- the short way round from a to b
local function Turn (a, b)
	local d = (b - a) % 360
	if d > 180 then d = d - 360 end
	return d
end

local function Between (a, b, f)
	return {
		x = a.x + (b.x - a.x) * f,
		y = a.y + (b.y - a.y) * f,
		z = a.z + (b.z - a.z) * f,
		yaw = a.yaw + Turn (a.yaw, b.yaw) * f
	}
end

function At (smooth, now)
	local samples = smooth.samples
	local first = samples [1]
	if not first then return nil end
	local t = now - DELAY
	if t <= first.t then return Between (first, first, 0) end
	for i = #samples, 2, -1 do
		local a, b = samples [i - 1], samples [i]
		if t >= a.t then
			if t >= b.t then return Between (b, b, 0) end
			return Between (a, b, (t - a.t) / (b.t - a.t))
		end
	end
	return Between (first, first, 0)
end

return _M
