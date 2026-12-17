-- Where a path crosses from one nav area into the next: a port of
-- CNavArea::ComputeClosestPointInPortal (nav_area.cpp), which the engine's
-- Path::Compute uses for every step between areas. The crossing is on the
-- shared edge at the point nearest the path's previous position, kept
-- MARGIN from an end of the opening that has no neighbour beyond it (a
-- wall, a jamb), or in the middle of an opening too narrow for that, so a
-- path does not hug corners.
--
-- Areas are axis-aligned rectangles { lo = { x, y }, hi = { x, y } } (the
-- nav area's north-west and south-east corners); `to.edges[dir]` is true
-- when `to` has no neighbour on that side (CNavArea::IsEdge).
local Scalar = math.scalar
local Interval = math.interval
module ("nextbot2.world.portal")

--- A direction on the nav mesh, as Source's `NavDirType` numbers it: north is -y and east is +x.
NORTH, EAST, SOUTH, WEST = 0, 1, 2, 3

--- How far a crossing keeps from an end of an opening with no neighbour beyond it, the nav mesh's
--- generation step.
MARGIN = 25 -- GenerationStepSize

local Limit = Scalar.Clamp

-- The opening's usable span [low, high] on one axis.
local function Span (low, high, lowEdge, highEdge)
	local lowMargin = lowEdge and low + MARGIN or low
	local highMargin = highEdge and high - MARGIN or high
	if lowMargin > highMargin then
		local mid = (low + high) / 2
		return mid, mid
	end
	return lowMargin, highMargin
end

-- The usable span of the opening on one axis: what the two rooms share (their
-- lows and highs on it), less the margin at an edge.
local function Opening (fromLo, fromHi, toLo, toHi, lowEdge, highEdge)
	local low, high = Interval.Intersect (fromLo, fromHi, toLo, toHi)
	return Span (low, high, lowEdge, highEdge)
end

--- Where a path coming from a point crosses from one area into its neighbour: the point of the
--- shared edge nearest the path's previous position, kept `MARGIN` from an end of the opening with no
--- neighbour beyond it, or the opening's middle where it is too narrow for that.
---@param from table The area the path leaves.
---@param to table The area it enters, which lies in direction `dir` of `from`.
---@param dir number The direction of `to` from `from`, `NORTH`, `EAST`, `SOUTH` or `WEST`.
---@param fromPos table The path's previous position, `{ x, y }`.
---@return number x The crossing's x.
---@return number y The crossing's y.
function ClosestPointInPortal (from, to, dir, fromPos)
	local edges = to.edges
	if dir == NORTH or dir == SOUTH then
		local y = dir == NORTH and from.lo.y or from.hi.y
		local low, high = Opening (from.lo.x, from.hi.x, to.lo.x, to.hi.x, edges [WEST], edges [EAST])
		return Limit (fromPos.x, low, high), y
	end
	local x = dir == WEST and from.lo.x or from.hi.x
	local low, high = Opening (from.lo.y, from.hi.y, to.lo.y, to.hi.y, edges [NORTH], edges [SOUTH])
	return x, Limit (fromPos.y, low, high)
end

--- The middle of the opening from one area into its neighbour: the centre of its usable span on the
--- shared edge, wherever a path came from.
---@param from table The area the path leaves.
---@param to table The area it enters, which lies in direction `dir` of `from`.
---@param dir number The direction of `to` from `from`.
---@return number x The middle's x.
---@return number y The middle's y.
-- A lane's waypoints stand there (a doorway's centre), so the many who walk it keep off the jambs.
function MiddleOfPortal (from, to, dir)
	local x, y = ClosestPointInPortal (from, to, dir, from.lo)
	local edges = to.edges
	if dir == NORTH or dir == SOUTH then
		local low, high = Opening (from.lo.x, from.hi.x, to.lo.x, to.hi.x, edges [WEST], edges [EAST])
		return (low + high) / 2, y
	end
	local low, high = Opening (from.lo.y, from.hi.y, to.lo.y, to.hi.y, edges [NORTH], edges [SOUTH])
	return x, (low + high) / 2
end

-- Off a drop the walker steps past the edge and falls.
local PAST = { [NORTH] = { 0, -1 }, [EAST] = { 1, 0 }, [SOUTH] = { 0, 1 }, [WEST] = { -1, 0 } }

--- The point a distance beyond a crossing, the way its opening faces.
---@param x number The crossing's x.
---@param y number The crossing's y.
---@param dir number The direction the opening faces.
---@param out number How far beyond the crossing the point lies.
---@return number x The point's x.
---@return number y The point's y.
function Past (x, y, dir, out)
	local d = PAST [dir]
	return x + d [1] * out, y + d [2] * out
end

-- A lane walks through each opening square to it, from a point inside the
-- area it leaves to one inside the area it enters: two areas linked across
-- a strip the mesh left out (a wall's end may stand in it) are each walked
-- inside, never along the strip. INSET in from the edge, or the area's
-- middle on that axis when it is narrower than twice that.
--- How far inside an area a walk through an opening starts and ends; an area narrower than twice
--- this is walked through its middle.
INSET = 16

-- From edge, INSET toward middle (step 1: up the axis, -1: down), no
-- farther than middle.
local function Inward (edge, middle, step)
	if step > 0 then return Limit (edge + INSET, edge, middle) end
	return Limit (edge - INSET, middle, edge)
end

--- A point held `INSET` inside an area, as a lane's end is held inside the area its route reached.
---@param area table The area.
---@param x number The point's x.
---@param y number The point's y.
---@return number x The held point's x.
---@return number y The held point's y.
function Inside (area, x, y)
	local function Axis (v, lo, hi)
		local low, high = Inward (lo, (lo + hi) / 2, 1), Inward (hi, (lo + hi) / 2, -1)
		return Limit (v, low, high)
	end
	return Axis (x, area.lo.x, area.hi.x), Axis (y, area.lo.y, area.hi.y)
end

--- Where a walk leaving an area through a crossing on its side starts, `INSET` inside the area.
---@param from table The area left.
---@param x number The crossing's x.
---@param y number The crossing's y.
---@param dir number The side of `from` the crossing is on.
---@return number x The start's x.
---@return number y The start's y.
function Exit (from, x, y, dir)
	if dir == NORTH then return x, Inward (from.lo.y, (from.lo.y + from.hi.y) / 2, 1) end
	if dir == SOUTH then return x, Inward (from.hi.y, (from.lo.y + from.hi.y) / 2, -1) end
	if dir == WEST then return Inward (from.lo.x, (from.lo.x + from.hi.x) / 2, 1), y end
	return Inward (from.hi.x, (from.lo.x + from.hi.x) / 2, -1), y
end

--- Where a walk entering an area through a crossing at its near edge ends, `INSET` inside the area.
---@param to table The area entered, which lies in direction `dir`.
---@param x number The crossing's x.
---@param y number The crossing's y.
---@param dir number The direction of `to` from the area left.
---@return number x The end's x.
---@return number y The end's y.
function Entry (to, x, y, dir)
	if dir == NORTH then return x, Inward (to.hi.y, (to.lo.y + to.hi.y) / 2, -1) end
	if dir == SOUTH then return x, Inward (to.lo.y, (to.lo.y + to.hi.y) / 2, 1) end
	if dir == WEST then return Inward (to.hi.x, (to.lo.x + to.hi.x) / 2, -1), y end
	return Inward (to.lo.x, (to.lo.x + to.hi.x) / 2, 1), y
end
