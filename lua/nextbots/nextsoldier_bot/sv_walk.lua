-- How a soldier bot player walks and hops as a player's body does, on a port class: its walks swept with
-- its own hull under player movement's mask, a floor all along them, and its hops over what a
-- crouch jump clears. Returns its Extend (Port[, facts]): facts, what the mode measures a walk by
-- (`height`, the sweep's top; `lift`, a Vector, how far above the feet it is swept; `maxRise`, the
-- most a walk climbs or falls), each a player's own by default.
local StraightWalk = nextbot2.locomotion.straight_walk

-- A walk's sweep: WALK_HEIGHT high, WALK_LIFT above the feet (a stair passes under it), rising or
-- falling no more than WALK_MAX_RISE.
local WALK_HEIGHT, WALK_LIFT, WALK_MAX_RISE = 52, 20, 40
-- How long it keeps the jump key's wish when its orders ask a hop: long enough to land on the
-- ground and press it.
local HOP_WISH = 0.5
-- A hop's way is swept this high (a crouch jump's lift: a player's jump with its legs tucked), and
-- a bot player hops at most once in HOP_RETRY seconds.
local HOP_CLEAR = 56
local HOP_RETRY = 6
-- A straight walk's floor is looked for from a stair step above its line to two below
-- (CanWalkTo): a stair up or down the way is floor, a ledge's edge not.
local STEP_HEIGHT = 18

local function Point (v) return { x = v.x, y = v.y, z = v.z } end
local function ToVector (p) return Vector (p.x, p.y, p.z) end

local Part = {}

--- Defines a soldier's walks and hops on a port class.
---@param Port table The port class.
---@param facts? table `{ height?, lift?, maxRise? }`: what a walk is measured by, a player's by default.
---@return table Port The port class.
function Part.Extend (Port, facts)
	facts = facts or {}
	local height, maxRise = facts.height or WALK_HEIGHT, facts.maxRise or WALK_MAX_RISE
	local function Lift () return facts.lift or Vector (0, 0, WALK_LIFT) end

	-- The box its walks and hops are swept with: its own player hull's width (a narrower sweep
	-- passes lines its shoulders catch on door frames), height high above the lift.
	function Port:Sweep ()
		local mn, mx = self.ent:GetHull ()
		return Vector (mn.x, mn.y, 0), Vector (mx.x, mx.y, height)
	end

	-- A clear walk under player movement's mask: what stops a player stops it, and a floor all
	-- along (StraightWalk.Footing), within a step above or two below the line.
	function Port:CanWalkTo (p)
		return self:WalkClear (self.ent:GetPos (), ToVector (p))
	end

	-- The same for a walk from `from` to `to` (Vectors), wherever it stands; filter, a trace
	-- filter, in place of its own (only itself).
	function Port:WalkClear (from, to, filter)
		if math.abs (to.z - from.z) > maxRise then return false end
		local mins, maxs = self:Sweep ()
		local lift = Lift ()
		local tr = util.TraceHull (
			{
				start = from + lift,
				endpos = to + lift,
				mins = mins,
				maxs = maxs,
				mask = MASK_PLAYERSOLID,
				filter = filter or self.ent
			}
		)
		if tr.Hit then return false end
		local above, below = Vector (0, 0, STEP_HEIGHT), Vector (0, 0, 2 * STEP_HEIGHT)
		for _, q in ipairs (StraightWalk.Footing (Point (from), Point (to))) do
			local at = ToVector (q)
			local floor = util.TraceLine ({ start = at + above, endpos = at - below, mask = MASK_PLAYERSOLID,
				filter = self.ent })
			if not floor.Hit then return false end
		end
		return true
	end

	-- What stands between it and p for a player's movement, fighters aside: a player passes
	-- nothing that stops it.
	function Port:Blocker (p)
		local lift = Lift ()
		local from, to = self.ent:GetPos () + lift, ToVector (p) + lift
		local mins, maxs = self:Sweep ()
		local function Solid (hit) return not (hit:IsPlayer () or hit:IsNPC ()) end
		local hit = util.TraceHull ({ start = from, endpos = to, mins = mins, maxs = maxs, mask = MASK_PLAYERSOLID,
			filter = Solid })
		if not hit.Hit then return nil, false end
		return hit.HitWorld and game.GetWorld () or hit.Entity, false
	end

	-- Where its movement heads now for p: the point its route makes for, else p.
	function Port:Heading (p) return ToVector (self.steer or p) end

	-- A hop: it jumps (a crouch jump) on its way to p, as a player would, where a jump clears what
	-- stands between (a hull swept at the jump's height, under player movement's mask), and not
	-- again within HOP_RETRY: a hop that got it nowhere lets the orders step aside and plan again.
	function Port:Hop (p)
		local now = CurTime ()
		if now - (self.hoppedAt or -math.huge) < HOP_RETRY then return false end
		local clear = Vector (0, 0, HOP_CLEAR)
		local from, to = self.ent:GetPos () + clear, ToVector (p) + clear
		local mins, maxs = self:Sweep ()
		local tr = util.TraceHull ({ start = from, endpos = to, mins = mins, maxs = maxs, mask = MASK_PLAYERSOLID,
			filter = self.ent })
		if tr.Hit then return false end
		self.hoppedAt = now
		self.hopUntil = now + HOP_WISH
		return true
	end

	function Port:Hopping (now) return now < self.hopUntil end

	return Port
end

return Part
