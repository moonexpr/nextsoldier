-- How base_nextbot2 gets there, its locomotion's rules (sv_locomotion holds them): the
-- way round a blocker, a drop rappelled, a hard landing recovered from, a route's corners
-- rounded, a goal arrived at, and a path's cost priced in Lua.
local Geometry = math.geometry
local Noise = nextsoldier.body.noise
local Select = list.select
local Walkable = wetsands.path.Walkable
local ipairs, sqrt, huge = ipairs, math.sqrt, math.huge
local _M = {}
setfenv (1, _M)

DETOUR_MARGIN = 8 -- room past the blocker and the walker's own width

local UP = { x = 0, y = 0, z = 1 }

-- The way round a solid entity standing in a walker's way (a crate across a
-- lane, which the nav mesh does not know of): the points beside it, square to
-- the way, far enough out for the walker to pass. The AI war's soldiers walk
-- to one when stuck against it (features.aiwar.ns_behaviors' Unstick, through the
-- soldier port's Detour).
-- from, to: the walker and where it is going; center, extent: the blocker's
-- centre and how far it reaches from it across the ground; radius: the
-- walker's. Returns the two points beside the blocker at from's height, the
-- one nearer to first; none for a way with no length across the ground.
function DetourBeside (from, to, center, extent, radius)
	local way = Geometry.Normalize ({ x = to.x - from.x, y = to.y - from.y, z = 0 })
	if not way then return {} end
	local out = Geometry.Scale (Geometry.Cross (UP, way), extent + radius + DETOUR_MARGIN)
	local a = Geometry.Add ({ x = center.x, y = center.y, z = from.z }, out)
	local b = Geometry.Sub ({ x = center.x, y = center.y, z = from.z }, out)
	if Geometry.Distance2D (b, to) < Geometry.Distance2D (a, to) then a, b = b, a end
	return { a, b }
end

-- Rappelling: a soldier falls as a player falls, but goes down a drop that
-- would kill a player (one it would land from faster than
-- nextsoldier.body.noise's FATAL_FALL_SPEED, HL2's) no faster than
-- RAPPEL_SPEED, landing softly. Its
-- paths may take drops as deep as foundation.wetsands.path.hl2's
-- SOLDIER_DROP_HEIGHT: mvm_decoy's ledge below BLU's spawn, cp_steel's.
-- Speeds are downward, in units a second; gravity is sv_gravity's.
RAPPEL_SPEED = 160

-- The deepest drop fallen without rappelling, under gravity.
local function SurvivedDrop (gravity)
	return Noise.FATAL_FALL_SPEED ^ 2 / (2 * gravity)
end

-- Whether a drop this deep is rappelled.
function Rappels (depth, gravity)
	return depth > SurvivedDrop (gravity)
end

-- How fast to come down now, falling at downSpeed with height to the floor,
-- and whether it rappels: as it falls, unless it would land at a speed that
-- kills or rappels already; then no faster than RAPPEL_SPEED, to the floor.
-- Returns the speed, rappelling.
function RappelDescent (downSpeed, height, gravity, rappelling)
	local landing = sqrt (downSpeed * downSpeed + 2 * gravity * height)
	if not rappelling and landing <= Noise.FATAL_FALL_SPEED then return downSpeed, false end
	return downSpeed < RAPPEL_SPEED and downSpeed or RAPPEL_SPEED, true
end

-- Where a rappel's rope is tied: where it left the ground (leftGround), a little
-- above the surface, else, never having stood, a body's height above it.
local ANCHOR_RISE = 4
function RappelAnchor (pos, leftGround, height)
	if leftGround then return { x = leftGround.x, y = leftGround.y, z = leftGround.z + ANCHOR_RISE } end
	return { x = pos.x, y = pos.y, z = pos.z + height }
end

-- A hard landing: a body is held to IMPACT_SPEED for IMPACT_RECOVERY seconds.
IMPACT_SPEED = 100
IMPACT_RECOVERY = 0.45

-- The speed a body in this gait moves at now, recovering until recoveredAt (nil: not).
function Recovering (gait, now, recoveredAt)
	if recoveredAt and now < recoveredAt and gait > IMPACT_SPEED then return IMPACT_SPEED end
	return gait
end

-- A route's turns rounded outward until the body passes them. The engine's
-- route points sit on the openings between nav areas, nearest where the
-- route comes from: round a corner, by its inside wall, where a body as wide
-- as a TF2 player's catches its shoulders on the corner (gm_bigmaze's 64-wide
-- corridors leave it 8 a side). Where the route turns (its two legs' unit
-- directions u, v meet with u . v under CORNER_TURN_DOT), the point is pushed
-- out along the bisector of the turn, u - v (away from the inside),
-- CORNER_STEP at a time and at most CORNER_PUSH_MAX, until both legs are clear
-- for the body. A turn sharper than a right angle (u . v < 0), which no single
-- point rounds, is two points, each turning half of it: through m, the
-- direction between u and v, pushed out along u - m and m - v.
--
-- clear(a, b): whether a straight walk from a to b is clear for the body
-- (the caller's hull sweep). Points are { x, y, z }; a pushed point keeps the
-- height of the point it replaces.
CORNER_TURN_DOT = 0.985 -- cos 10 degrees: a bend gentler than this is no turn
CORNER_STEP = 8
CORNER_PUSH_MAX = 96

local function Unit (a, b)
	local dx, dy = b.x - a.x, b.y - a.y
	local length = sqrt (dx * dx + dy * dy)
	if length == 0 then return nil end
	return { x = dx / length, y = dy / length }
end

local function Direction (x, y)
	local length = sqrt (x * x + y * y)
	return { x = x / length, y = y / length }
end

local function Pushed (p, w, distance)
	return { x = p.x + w.x * distance, y = p.y + w.y * distance, z = p.z }
end

-- The point(s) to walk in place of p, met from prev and left for nxt, and
-- whether they are clear (false: no push within CORNER_PUSH_MAX clears the
-- turn, and p is left as planned).
function RoundCorner (prev, p, nxt, clear)
	local u, v = Unit (prev, p), Unit (p, nxt)
	if not u or not v then return { p }, true end
	local dot = u.x * v.x + u.y * v.y
	if dot >= CORNER_TURN_DOT then return { p }, true end
	if dot >= 0 then
		if clear (prev, p) and clear (p, nxt) then return { p }, true end
		local w = Direction (u.x - v.x, u.y - v.y)
		for distance = CORNER_STEP, CORNER_PUSH_MAX, CORNER_STEP do
			local q = Pushed (p, w, distance)
			if clear (prev, q) and clear (q, nxt) then return { q }, true end
		end
		return { p }, false
	end
	local mx, my = u.x + v.x, u.y + v.y
	local m = (mx * mx + my * my) > 1e-12 and Direction (mx, my) or { x = -u.y, y = u.x }
	local wa, wb = Direction (u.x - m.x, u.y - m.y), Direction (m.x - v.x, m.y - v.y)
	for distance = CORNER_STEP, CORNER_PUSH_MAX, CORNER_STEP do
		local a, b = Pushed (p, wa, distance), Pushed (p, wb, distance)
		if clear (prev, a) and clear (a, b) and clear (b, nxt) then return { a, b }, true end
	end
	return { p }, false
end

-- Whether a body at pos has come to its goal: within `within` across the ground,
-- and the goal no further below its feet than its height (a wide body rides a
-- slope well above the floor under it; a deck overhead is another place) nor
-- further above them than `within`.
function Arrived (pos, goal, within, height)
	local dx, dy, rise = pos.x - goal.x, pos.y - goal.y, pos.z - goal.z
	return dx * dx + dy * dy <= within * within and rise <= height and rise >= -within
end

-- The route with each of its turns rounded, each from the point before it as
-- rounded; its first and last points stay.
function RoundCorners (points, clear)
	if #points <= 2 then return points end
	local out = { points [1] }
	for i = 2, #points - 1 do
		for _, q in ipairs ((RoundCorner (out [#out], points [i], points [i + 1], clear))) do out [#out + 1] = q end
	end
	out [#out + 1] = points [#points]
	return out
end

-- Stepping off a ledge: the engine's drop stands a route's point over the landing for
-- the width it searched with, so a wider body stood there is still on the ledge. Each
-- way round is looked along every STEP_SCAN as far as STEP_REACH, for where it falls;
-- its walk ends STEP_PAST beyond, so it is still walking as it does.
local STEP_SCAN, STEP_REACH, STEP_PAST = 8, 96, 24
local DIAGONAL = sqrt (0.5)
local COMPASS =
{
	{ 1, 0 }, { DIAGONAL, DIAGONAL }, { 0, 1 }, { -DIAGONAL, DIAGONAL },
	{ -1, 0 }, { -DIAGONAL, -DIAGONAL }, { 0, -1 }, { DIAGONAL, -DIAGONAL }
}

-- Standing on a route's points: the engine lays them for the width it searched with, so
-- a wider body may not fit on one beside a wall or a pillar, and pressing for a point it
-- can never reach holds it there. STAND_STEP, as far as STAND_REACH: where it looks.
local STAND_STEP, STAND_REACH = 8, 56

local function StandOn (prev, p, nxt, stands, reaches)
	if stands (p) then return p end
	for distance = STAND_STEP, STAND_REACH, STAND_STEP do
		local places = {}
		for _, way in ipairs (COMPASS) do
			local q = Pushed (p, { x = way [1], y = way [2] }, distance)
			if stands (q) and reaches (p, q) then places [#places + 1] = q end
		end
		local nearest = Select.Lowest (places, function (q)
			return Geometry.Distance2D (prev, q) + Geometry.Distance2D (q, nxt)
		end)
		if nearest then return nearest end
	end
	return p
end

-- The route with each point its body cannot stand on moved to the nearest place it can,
-- each from the point before it as moved; its first and last points stay. stands(q):
-- whether the body fits at q. reaches(p, q): no wall between them.
function StandPoints (points, stands, reaches)
	if #points <= 2 then return points end
	local out = { points [1] }
	for i = 2, #points - 1 do
		out [i] = StandOn (out [i - 1], points [i], points [i + 1], stands, reaches)
	end
	out [#points] = points [#points]
	return out
end

-- Whether a route's point is a drop it has come to: more than depth below it, and
-- within near across the ground.
function DropBelow (pos, point, depth, near)
	return pos.z - point.z > depth and Geometry.Distance2D (pos, point) <= near
end

-- The point to walk to from pos to fall to landing, or nil with no way within reach:
-- of the ways clear(q) lets it go on until falls(q), the one falling nearest the landing.
function StepOff (pos, landing, clear, falls)
	local ways = {}
	for _, way in ipairs (COMPASS) do
		for along = STEP_SCAN, STEP_REACH, STEP_SCAN do
			local q = { x = pos.x + way [1] * along, y = pos.y + way [2] * along, z = pos.z }
			if not clear (q) then break end
			if falls (q) then
				ways [#ways + 1] =
				{
					falls = q,
					walk = { x = q.x + way [1] * STEP_PAST, y = q.y + way [2] * STEP_PAST, z = pos.z }
				}
				break
			end
		end
	end
	local nearest = Select.Lowest (ways, function (way) return Geometry.Distance2D (way.falls, landing) end)
	return nearest and nearest.walk
end

-- PathFollower::Avoid's feelers: from either shoulder a body feels AVOID_RANGE ahead,
-- and with one side blocked and the other not it veers off the blocked side, so a line
-- grazing a door's jamb passes it instead of pressing into it. AVOID_LEAD is how far
-- ahead the veered point stands.
local AVOID_RANGE, AVOID_LEAD, AVOID_MARGIN = 50, 100, 2

-- The point to make for on the way from pos to target: target, or a point veered off
-- the one side blocked(from, to) says is. halfWidth: the body's.
function Avoid (pos, target, halfWidth, blocked)
	local way = Unit (pos, target)
	if not way then return target end
	local left = { x = -way.y, y = way.x }
	local offset = halfWidth / 2 + AVOID_MARGIN
	local fromLeft, fromRight = Pushed (pos, left, offset), Pushed (pos, left, -offset)
	local leftBlocked = blocked (fromLeft, Pushed (fromLeft, way, AVOID_RANGE))
	local rightBlocked = blocked (fromRight, Pushed (fromRight, way, AVOID_RANGE))
	if leftBlocked == rightBlocked then return target end
	local side = leftBlocked and -1 or 1
	return
	{
		x = pos.x + AVOID_LEAD * (way.x + side * left.x),
		y = pos.y + AVOID_LEAD * (way.y + side * left.y),
		z = target.z
	}
end

-- Whether an argument the engine passes is an object and valid, as the native cost has it: nil
-- and false are not; anything else answers its own IsValid.
local function Valid (object)
	if object == nil or object == false then return false end
	if object == true then return true end
	return object:IsValid ()
end

-- A NextBot's path cost, a spec priced in Lua (base_nextbot2's PathCostSpec): the twin of
-- nextsoldier.locomotion.path_cost.New, which the binary publishes, and its oracle in the
-- tests. Path:Compute's generator: (area, fromArea, ladder, elevator, length) -> the cost of the
-- move, or -1.
function PricedInLua (spec)
	local limits = { jumpHeight = spec.jumpHeight, deathDropHeight = spec.deathDropHeight }
	local bound, clearance, cost, sprints = spec.bound, spec.clearance, spec.cost, spec.sprints
	local sprintJump, sprintTold, extra = spec.sprintJump, spec.sprintTold, spec.extra
	-- the links this search may still price (spec.links): past them each is refused
	local links = spec.links or huge
	-- whether the bot makes the laid jump: told before (sprintTold, kept across its searches),
	-- else asked and kept
	local function Makes (fromId, toId)
		if not sprintJump then return false end
		local told = sprintTold and sprintTold [fromId]
		local known = told and told [toId]
		if known ~= nil then return known end
		local makes = sprintJump (fromId, toId) == true
		if sprintTold then
			told = told or {}
			sprintTold [fromId] = told
			told [toId] = makes
		end
		return makes
	end
	return function (area, fromArea, ladder, elevator, length)
		if not Valid (fromArea) then return 0 end
		if links < 1 then return -1 end
		links = links - 1
		local soFar = fromArea:GetCostSoFar ()
		if bound and soFar > bound then return -1 end
		local climbs = Valid (ladder)
		local fits
		if clearance then
			fits = clearance:Area (area)
			if fits and not climbs then fits = clearance:Link (fromArea, area) end
		end
		if cost then return cost (area, fromArea, ladder, elevator, length, fits) end
		if fits == false then return -1 end
		if not climbs and not Walkable (fromArea:ComputeAdjacentConnectionHeightChange (area), limits) then return -1 end
		if sprints then
			local fromId, toId = fromArea:GetID (), area:GetID ()
			local laid = sprints [fromId]
			if laid and laid [toId] and not Makes (fromId, toId) then return -1 end
		end
		local more = extra and extra (fromArea, area, ladder)
		if more ~= nil and more < 0 then return -1 end
		local link = climbs and ladder:GetLength ()
			or length and length > 0 and length or area:GetCenter ():Distance (fromArea:GetCenter ())
		return soFar + link + (more or 0)
	end
end

return _M
