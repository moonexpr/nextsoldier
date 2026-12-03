-- The walker's leaps (sv_jumps holds them), made of foundation's curves
-- (math.curve, math.trajectory) with its own reach: a jump onto a ledge as an
-- arc it is moved along (the AI war's CustomClimbing), not left to physics, as a
-- jump pushed at a wall hits its face and falls back where an arc set each tick
-- lands; a vault over what it cannot stand on; a sprint jump across a gap.
local sqrt = math.sqrt
local Curve, Trajectory = math.curve, math.trajectory

local _M = {}
setfenv (1, _M)

CLEARANCE = 10 -- how far above the lip, or the top it vaults, it rises
OVER = 16 -- how far past the lip, across, it ends
DURATION = 0.45 -- seconds a leap onto a ledge takes

-- A vault's shares: straight up by VAULT_RISE, over the top by VAULT_CROSS.
VAULT_RISE, VAULT_CROSS = 0.3, 0.6
VAULT_DURATION = 0.7 -- seconds a vault takes

-- Its leap from `from` onto a ledge, the lip at `ledge`: a math.curve.
function Arc (from, ledge)
	return Curve.Arc (from, ledge, CLEARANCE, OVER)
end

-- Where a vault crosses a top: its crest, the last point on it before the floor beyond, `step`
-- back along dir (flat, of unit length) from `beyond`, where a scan of that step found the floor
-- lower, at the top's height topZ. Over a thick top (a block, not a rail) a vault crossing at its
-- near edge comes down into its far half.
function Crest (beyond, dir, step, topZ)
	return { x = beyond.x - dir.x * step, y = beyond.y - dir.y * step, z = topZ }
end

-- Its vault over an obstacle (its top at `top`) onto the floor at `land`: a math.curve.
function Vault (from, top, land)
	return Curve.Vault (from, top, land, CLEARANCE, OVER, VAULT_RISE, VAULT_CROSS)
end

-- q = { from, top, land, maxHeight (the walker's climb), maxDrop (the fall
-- it survives) }: whether the vault is one it can make, the top no higher
-- than it climbs above it, the landing below the top and no farther below
-- it than it falls.
function VaultFits (q)
	return q.top.z - q.from.z <= q.maxHeight and q.land.z < q.top.z and q.from.z - q.land.z <= q.maxDrop
end

-- Its sprint jump from `from` onto `to`, across at most its run, up as fast as
-- its jump's height gives under gravity: math.trajectory's flight, or nil
-- where it falls short.
function Sprint (from, to, run, height, gravity)
	return Trajectory.Flight (from, to, run, sqrt (2 * gravity * height), gravity)
end

-- The curve that flight traces.
function SprintPath (from, to, flight, gravity)
	return Trajectory.New (from, to, flight, gravity)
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

return _M
