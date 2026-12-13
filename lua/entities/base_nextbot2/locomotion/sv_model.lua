-- How base_nextbot2 gets there, its locomotion's rules (sv_locomotion holds them): the
-- way round a blocker, a drop rappelled, a hard landing recovered from, a route's corners
-- rounded, a goal arrived at, and a path's cost priced in Lua.
local Geometry = math.geometry
local Noise = nextbot2.body.noise
local Select = list.select
local Walkable = wetsands.path.Walkable
local NavSearch = wetsands.navsearch
local abs, error, ipairs, setmetatable, sqrt, huge = math.abs, error, ipairs, setmetatable, math.sqrt, math.huge
local type = type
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

-- An obstacle's top passed beside: where the mesh joins two floors only over a pillar's top (the
-- generator's grid missed the floor beside it), a link up past the jump onto a top no wider
-- than BESIDE_TOP either way is priced as the way round it (path cost's spec.passBeside), and
-- the walker goes round on the side its hull clears (PassBeside), to the floor beyond.
BESIDE_TOP = 64

-- Whether an area is a plateau: joined to some area, and every one it joins more than a jump
-- below it (a pillar's top; not a scrap of a walkway, joined to the walkway at its level).
local function Plateau (area, jumpHeight)
	if #area.around == 0 then return false end
	for _, z in ipairs (area.around) do
		if area.z - z <= jumpHeight then return false end
	end
	return true
end

-- The tops gone round, id -> the way round's length past the link's: across the top's mean
-- side and out the walker's radius either side. The small plateaus: areas: { id, sizeX, sizeY,
-- z, around (the heights of the areas it joins) }s.
function BesideTops (areas, radius, jumpHeight)
	local tops = {}
	for _, area in ipairs (areas) do
		if area.sizeX <= BESIDE_TOP and area.sizeY <= BESIDE_TOP and Plateau (area, jumpHeight) then
			tops [area.id] = (area.sizeX + area.sizeY) / 2 + 2 * radius
		end
	end
	return tops
end

-- The way round a top from `from` to `land`, the floor beyond: { from, near, far, land }, beside
-- it on the side nearer land that clear(a, b) (the walker's hull swept from a to b) passes, else
-- the other, near and far level with its faces and out past them by the walker's radius, so no
-- leg cuts a corner however close it starts; nil where neither side does. top: { center,
-- extent }; radius: the walker's.
function PassBeside (from, land, top, radius, clear)
	local way = Geometry.Normalize ({ x = land.x - from.x, y = land.y - from.y, z = 0 })
	if not way then return nil end
	local along = Geometry.Scale (way, top.extent + radius)
	for _, side in ipairs (DetourBeside (from, land, top.center, top.extent, radius)) do
		local near, far = Geometry.Sub (side, along), Geometry.Add (side, along)
		if clear (from, near) and clear (near, far) and clear (far, land) then return { from, near, far, land } end
	end
	return nil
end

-- Rappelling: a soldier falls as a player falls, but goes down a drop that
-- would kill a player (one it would land from faster than
-- nextbot2.body.noise's FATAL_FALL_SPEED, HL2's) no faster than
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

-- After it sticks against what its nav mesh does not know (an entity enabled after the mesh was
-- made), a body that climbs (ClimbLedges) looks ahead for a way over it for LOOK_AHEAD seconds,
-- as TF2's PathFollower::Climbing looks each update; walking free, it traces nothing ahead.
LOOK_AHEAD = 3

-- Whether a body looks ahead now: it climbs, and it stuck at stuckAt (nil: not), within LOOK_AHEAD.
function LooksAhead (climbs, stuckAt, now)
	return climbs and stuckAt ~= nil and now - stuckAt < LOOK_AHEAD
end

-- GMod's IsStuck takes about ten seconds to say so: a body following its path that gets no
-- STALL_DISTANCE across the ground for STALL_TIME has stalled, and looks ahead from then.
STALL_TIME = 0.5
STALL_DISTANCE = 8

-- Its headway along its path, a mark { x, y, at } (nil: none yet) where it stood when it was last
-- counted from, at `pos` now, its path last followed at `previous` (nil: not before): the mark to
-- keep, and whether it has stalled. Rising in place is no headway; the time it was not following
-- its path (a climb, a taunt) is not counted; once stalled it is counted again from there.
function Progress (mark, pos, now, previous)
	local fresh = { x = pos.x, y = pos.y, at = now }
	if mark == nil or previous == nil or now - previous > STALL_TIME then return fresh, false end
	local dx, dy = pos.x - mark.x, pos.y - mark.y
	if dx * dx + dy * dy >= STALL_DISTANCE * STALL_DISTANCE then return fresh, false end
	if now - mark.at >= STALL_TIME then return fresh, true end
	return mark, false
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

-- The next must_pass annotation a route goes through (nav-annotations-plan.md), or nil for none:
-- of must (those binding the bot) not in visited, the one whose two legs, here to it and it to
-- goal, cost least by cost(from, to) (the distance by default), the earlier of two alike. One the
-- bot stands within the radius of (here) is put in visited, and passed by from then on.
-- GMod's Path searches only from the bot, so the second leg is not searched: both are priced by
-- cost, which a search from any point may price better.
function NextWaypoint (must, visited, here, goal, cost)
	cost = cost or Geometry.Distance
	local best, least
	for _, note in ipairs (must) do
		if not visited [note] and Geometry.Distance (here, note.pos) <= note.radius then visited [note] = true end
		if not visited [note] then
			local total = cost (here, note.pos) + cost (note.pos, goal)
			if least == nil or total < least then best, least = note, total end
		end
	end
	return best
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

-- TODO(Claude): avoiding a jamb belongs in a bot's path cost (its cost calculator prices a
-- link that grazes one), not in steering after the path is made; move it there.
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

-------------------------------------------------------------------------------
-- The props' parts (docs/navgenplus-obstacles-plan.md §3): a route enters and leaves a judged
-- area by links of one component; in its start's area it leaves by its start's component, in
-- its goal's area it enters by its goal's. A path cost's spec carries them as plain data the
-- host hands each compute, and the rule gates every move before anything prices it (a mode's
-- strategy too):
--   parts         area id -> { links = { [Link] = { component, ... } } } (navsearch's
--                 told.parts: a link out by Link (to, how), the way in by the way back)
--   start, from   the start's area id and its component (nil or ANY: it leaves by any link)
--   goal, to      the goal's area id and its component (nil or ANY: the judged goal's area is
--                 entered by no link)
--   refused       { [fromId] = { [toId] = true } }: steps a check on a finished route refused
-- A link a judgement leaves unnamed has no component: covered. The engine keeps one parent an
-- area, so a move out of a judged area X is judged by the link X was entered by as the search
-- stands when the move is priced (X's GetParent and GetParentHow), and a later, cheaper parent
-- of X (a prefer_pass divides a step's cost) can break a route already built through it: the
-- finished route is checked (RouteBreak) and searched again (Checked).

local Link, ANY = NavSearch.Link, NavSearch.ANY
local GO_NORTH, GO_WEST = NavSearch.GO_NORTH, NavSearch.GO_WEST
local GO_LADDER_UP, GO_LADDER_DOWN = NavSearch.GO_LADDER_UP, NavSearch.GO_LADDER_DOWN
-- Source's NavTraverseType the other way
local REVERSE = { [0] = 2, 3, 0, 1, 5, 4, 6, 8, 7 }
-- how Path::Compute's trivial path (BuildTrivialPath) crosses, NUM_TRAVERSE_TYPES: by no link,
-- a straight line to the goal's area where the search reached nothing past the start
local NO_LINK = NavSearch.TRAVERSE_TYPES
local NONE = {}

-- A finished route found broken is searched again at most this many times, then refused.
RECHECKS = 3

-- How a move from fromArea into area crosses: a ladder up or down, else each side of fromArea
-- joined to area (a pair joined at two sides passes by either); an elevator, which GMod's meshes
-- lay none of, by none, so a judged area refuses it.
local function Hows (area, fromArea, ladder, elevator)
	if Valid (ladder) then
		local bottom = ladder:GetBottomArea ()
		local up = Valid (bottom) and bottom:GetID () == fromArea:GetID ()
		return { up and GO_LADDER_UP or GO_LADDER_DOWN }
	end
	local hows = {}
	if Valid (elevator) then return hows end
	for how = GO_NORTH, GO_WEST do
		if fromArea:IsConnectedAtSide (area, how) then hows [#hows + 1] = how end
	end
	return hows
end

-- The components a judged area's link has (none where its side is covered).
local function Components (judged, link) return judged.links [link] or NONE end

-- Whether two lists of components share one; entered nil: any, so every link, a covered one too
-- (navsearch's ANY: a start on no component leaves its area by any link).
local function Shares (entered, list)
	if entered == nil then return true end
	for _, a in ipairs (entered) do
		for _, b in ipairs (list) do
			if a == b then return true end
		end
	end
	return false
end

local function Holds (list, component)
	for _, c in ipairs (list) do
		if c == component then return true end
	end
	return false
end

-- The start's component as a list, or nil for any.
local function Start (spec)
	local from = spec.from
	if from == nil or from == ANY then return nil end
	return { from }
end

-- The components a judged fromArea was entered by: its parent's link, named by the way back;
-- with no parent it is the search's start, left by the start's component where it is the
-- start's area (nil: any).
local function Entered (spec, judged, fromArea)
	local parent = fromArea:GetParent ()
	if not Valid (parent) then
		if fromArea:GetID () ~= spec.start then return nil end
		return Start (spec)
	end
	return Components (judged, Link (parent:GetID (), REVERSE [fromArea:GetParentHow ()]))
end

-- Whether the parts let a move from fromArea into area: not refused, and by some way it
-- crosses, out of a judged fromArea by a component it was entered by, into a judged area by a
-- link not covered (a covered one would claim it as its parent and leave it no way on), the
-- judged goal's area by the goal's component.
local function Admits (spec, area, fromArea, ladder, elevator)
	local parts = spec.parts
	local fromId, toId = fromArea:GetID (), area:GetID ()
	local refused = spec.refused and spec.refused [fromId]
	if refused and refused [toId] then return false end
	local out, into = parts [fromId], parts [toId]
	if not (out or into) then return true end
	local entered = out and Entered (spec, out, fromArea)
	local goal = toId == spec.goal
	for _, how in ipairs (Hows (area, fromArea, ladder, elevator)) do
		local leaves = not out or Shares (entered, Components (out, Link (toId, how)))
		local arrives = true
		if into then
			local by = Components (into, Link (fromId, REVERSE [how]))
			if goal then arrives = Holds (by, spec.to) else arrives = #by > 0 end
		end
		if leaves and arrives then return true end
	end
	return false
end

-- A finished path's route as the parts read it: its segments' areas in order, { id, how } (how
-- it was entered), one an area where segments follow in one (a drop's or a climb's).
function PartsRoute (segments)
	local route = {}
	for _, segment in ipairs (segments) do
		local area = segment.area
		if Valid (area) then
			local id = area:GetID ()
			local last = route [#route]
			if not (last and last.id == id) then route [#route + 1] = { id = id, how = segment.how } end
		end
	end
	return route
end

-- The first move of a route ({ id, how }s, PartsRoute's) the parts refuse: fromId, toId; fromId
-- alone where the break stands, no search again mending it: the route is the start's area alone
-- and its start and goal lie apart in it, or a move crosses by no link (the engine's trivial
-- path, a straight line the parts cannot vouch for); nil for none.
function RouteBreak (spec, route)
	for i = 2, #route do
		if route [i].how == NO_LINK then return route [i - 1].id end
	end
	local parts = spec.parts
	for i, step in ipairs (route) do
		local judged = parts [step.id]
		if judged then
			local before, after = route [i - 1], route [i + 1]
			local entered
			if before then
				entered = Components (judged, Link (before.id, REVERSE [step.how]))
			elseif step.id == spec.start then
				entered = Start (spec)
			end
			if after then
				local leaves = Components (judged, Link (after.id, after.how))
				if not Shares (entered, leaves) then return step.id, after.id end
			elseif step.id == spec.goal then
				if before and not Holds (entered, spec.to) then return before.id, step.id end
				if not before and entered and not Holds (entered, spec.to) then return step.id end
			end
		end
	end
	return nil
end

-- A compute under the parts, checked: compute () -> found, then routeOf () -> its route
-- (PartsRoute's), walked by RouteBreak; a break is searched again with its move refused
-- (spec.refused), at most RECHECKS times. -> found (false where a break stands), rechecks,
-- and whether a break stands (its route is no path).
function Checked (spec, compute, routeOf)
	if type (spec.refused) ~= "table" then spec.refused = {} end
	local recheck = 0
	while true do
		local found = compute ()
		local fromId, toId = RouteBreak (spec, routeOf ())
		if fromId == nil then return found, recheck end
		if toId == nil or recheck == RECHECKS then return false, recheck, true end
		local refused = spec.refused [fromId] or {}
		spec.refused [fromId] = refused
		refused [toId] = true
		recheck = recheck + 1
	end
end

-- A NextBot's path cost, a spec priced in Lua (base_nextbot2's PathCostSpec): the twin of
-- nextbot2.locomotion.path_cost.New, which the binary publishes, and its oracle in the
-- tests. Path:Compute's generator: (area, fromArea, ladder, elevator, length) -> the cost of the
-- move, or -1.
function PricedInLua (spec)
	local limits = { jumpHeight = spec.jumpHeight, deathDropHeight = spec.deathDropHeight }
	local bound, clearance, cost, sprints = spec.bound, spec.clearance, spec.cost, spec.sprints
	local sprintJump, sprintTold, extra = spec.sprintJump, spec.sprintTold, spec.extra
	-- the obstacles' tops it goes round, not over: the way round's length past the link's
	local beside = spec.passBeside
	-- what the annotations binding the bot say (info_annotator's For): the base rule's alone
	local annotations = spec.annotations
	if annotations and cost then
		error ("path_cost: spec.annotations is the base rule's: a spec.cost prices its own", 2)
	end
	local closed, factors = annotations and annotations.closed, annotations and annotations.factors
	-- the props' parts (above): every move gated by them, whatever prices it
	local parted = spec.parts ~= nil
	if parted and type (spec.parts) ~= "table" then error ("path_cost: spec.parts is a table", 2) end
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
		if parted and not Admits (spec, area, fromArea, ladder, elevator) then return -1 end
		local climbs = Valid (ladder)
		local fits
		if clearance then
			fits = clearance:Area (area)
			if fits and not climbs then fits = clearance:Link (fromArea, area) end
		end
		if cost then return cost (area, fromArea, ladder, elevator, length, fits) end
		if fits == false then return -1 end
		local round = 0
		if not climbs then
			local rise = fromArea:ComputeAdjacentConnectionHeightChange (area)
			if not Walkable (rise, limits) then
				round = rise > 0 and beside and beside [area:GetID ()]
				if not round then return -1 end
			end
		end
		if sprints then
			local fromId, toId = fromArea:GetID (), area:GetID ()
			local laid = sprints [fromId]
			if laid and laid [toId] and not Makes (fromId, toId) then return -1 end
		end
		local factor = 1
		if annotations then
			local id = area:GetID ()
			if closed and closed [id] then return -1 end
			factor = factors and factors [id] or 1
		end
		local more = extra and extra (fromArea, area, ladder)
		if more ~= nil and more < 0 then return -1 end
		local link = climbs and ladder:GetLength ()
			or length and length > 0 and length or area:GetCenter ():Distance (fromArea:GetCenter ())
		return soFar + (link + round + (more or 0)) * factor
	end
end

-------------------------------------------------------------------------------
-- Steering: how a body steers along a route by these rules, the traces behind them its own
-- hull's. A path delegate's walker steers by it (nextbot2.locomotion.path_delegate), and so
-- does a bot player's locomotion (nextbot2.player.actors), so every body walking a route
-- has the same rules.

-- A route's point this far below it and this near, across the ground, is a drop stepped off.
STEP_OFF_DEPTH, STEP_OFF_NEAR = 40, 48
-- Its feelers and its steps off are swept this high: a stair's riser is no wall.
local SWEEP_HEIGHT = 36
-- Off a drop, it falls where no floor lies within FOOTHOLD under its sole, and lands within
-- LANDING_SLACK of the landing.
local SOLE, FOOTHOLD, LANDING_SLACK = 2, 18, 24

local Steerer = {}
Steerer.__index = Steerer

-- world: { util, Vector, mask } as the realm has them; ent: the body; hull(ent) -> its mins,
-- maxs, standing.
function Steering (world, ent, hull)
	local Vector = world.Vector
	return setmetatable (
		{
			world = world,
			ent = ent,
			hull = hull,
			lift = Vector (0, 0, 20),
			footingAbove = Vector (0, 0, 18),
			footingBelow = Vector (0, 0, 36),
			-- the landing its way off a drop was found for, and that way (StepOff)
			stepOffOf = nil,
			stepOffTo = nil
		}, Steerer)
end

local function Point (v) return { x = v.x, y = v.y, z = v.z } end

function Steerer:Vector (p) return self.world.Vector (p.x, p.y, p.z) end

-- Whether its whole body fits at q, over a floor.
function Steerer:Stands (q)
	local util, Vector = self.world.util, self.world.Vector
	local mins, maxs = self.hull (self.ent)
	local at = self:Vector (q)
	local start = at + self.lift
	if util.TraceHull (
		{
			start = start,
			endpos = start,
			mins = Vector (mins.x, mins.y, 0),
			maxs = Vector (maxs.x, maxs.y, SWEEP_HEIGHT),
			mask = self.world.mask,
			filter = self.ent
		}
	).Hit then
		return false
	end
	return util.TraceLine ({ start = at + self.footingAbove, endpos = at - self.footingBelow, mask = self.world.mask, filter = self.ent }).Hit
end

-- Whether no wall stands between two places on a route.
function Steerer:Reaches (p, q)
	return not self.world.util.TraceLine (
		{
			start = self:Vector (p) + self.lift,
			endpos = self:Vector (q) + self.lift,
			mask = self.world.mask,
			filter = self.ent
		}
	).Hit
end

-- The route with each point its body cannot stand on moved to where it can (StandPoints).
-- going(), when given, is asked before each trace (a plan made over several ticks gives way
-- there): once it says no, nothing more is traced and the route is not to be used.
function Steerer:StandOnRoute (points, going)
	going = going or function () return true end
	return StandPoints (points, function (q) return going () and self:Stands (q) end,
		function (p, q) return going () and self:Reaches (p, q) end)
end

-- Where to walk from pos to fall to a drop's landing, kept for that landing: nil with no way off.
function Steerer:StepOff (pos, landing)
	if self.stepOffOf == landing then return self.stepOffTo end
	local util, Vector, mask, ent = self.world.util, self.world.Vector, self.world.mask, self.ent
	local mins, maxs = self.hull (ent)
	mins, maxs = Vector (mins.x, mins.y, 0), Vector (maxs.x, maxs.y, SWEEP_HEIGHT)
	local function Trace (from, to)
		return util.TraceHull ({ start = from, endpos = to, mins = mins, maxs = maxs, mask = mask, filter = ent })
	end
	local from = self:Vector (pos) + self.lift
	local function Clear (q) return not Trace (from, self:Vector (q) + self.lift).Hit end
	local function Falls (q)
		local at = self:Vector (q)
		local above = at + Vector (0, 0, SOLE)
		if Trace (above, at - Vector (0, 0, FOOTHOLD)).Hit then return false end
		local under = Trace (above, Vector (at.x, at.y, landing.z - LANDING_SLACK))
		return under.Hit and abs (under.HitPos.z - landing.z) <= LANDING_SLACK
	end
	self.stepOffOf, self.stepOffTo = landing, StepOff (Point (pos), landing, Clear, Falls)
	return self.stepOffTo
end

-- The point it makes for from pos, its route's next being point, and whether it is stepping
-- off a drop: past the drop's ledge (StepOff), else off a jamb (Avoid, its feelers half its
-- width).
function Steerer:Steer (pos, point)
	if DropBelow (pos, point, STEP_OFF_DEPTH, STEP_OFF_NEAR) then return self:StepOff (pos, point) or point, true end
	local util, Vector, mask, ent = self.world.util, self.world.Vector, self.world.mask, self.ent
	local _, maxs = self.hull (ent)
	local half = maxs.x
	local mins, feelerMaxs = Vector (-half / 2, -half / 2, 0), Vector (half / 2, half / 2, SWEEP_HEIGHT)
	return Avoid (Point (pos), point, half, function (from, to)
		return util.TraceHull (
			{
				start = self:Vector (from) + self.lift,
				endpos = self:Vector (to) + self.lift,
				mins = mins,
				maxs = feelerMaxs,
				mask = mask,
				filter = ent
			}
		).Hit
	end), false
end

return _M
