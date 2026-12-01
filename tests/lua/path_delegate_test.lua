-- nextsoldier.locomotion.path_delegate under plain LuaJIT: TF2's PathFollower as a walker's
-- delegate. It follows a route (reached waypoints passed, the farthest of the next few in a
-- clear line made for, led back onto the route's line, the last held until reached, a walk no
-- nearer its waypoint stalled) and hands each tick's point to its walker, which steers and
-- approaches it, as PathFollower::Update hands its goal to ILocomotion::Approach. Run from the
-- repository root:
--   luajit tests/lua/path_delegate_test.lua
-- What a bot player's body arrives within (nextsoldier.body.player_body's ARRIVE), as the game
-- has it when the module loads.
nextsoldier = { body = { player_body = { ARRIVE = 16 } } }
assert(loadfile("lua/nextsoldier/locomotion/path_delegate.lua"))("nextsoldier.locomotion.path_delegate")
local Delegate = package.loaded["nextsoldier.locomotion.path_delegate"]

local T = { passed = 0, failed = 0 }

function T.test(name, fn)
	local ok, err = pcall(fn)
	if ok then
		T.passed = T.passed + 1
	else
		T.failed = T.failed + 1
		io.stderr:write("FAIL " .. name .. ": " .. tostring(err) .. "\n")
	end
end

function T.eq(actual, expected, what)
	if actual ~= expected then
		error(("%s: expected %s, got %s"):format(what or "value", tostring(expected), tostring(actual)), 2)
	end
end

function T.near(actual, expected, epsilon, what)
	if math.abs(actual - expected) > epsilon then
		error(("%s: expected %s, got %s"):format(what or "value", tostring(expected), tostring(actual)), 2)
	end
end

-- A tuning value: defined, never its number.
function T.defined(value, what)
	if type(value) ~= "number" then error((what or "value") .. ": expected a number, got " .. tostring(value), 2) end
end

for _, name in ipairs({ "RADIUS", "LOOKAHEAD", "ON", "REACH_HEIGHT", "FOOTING_SPACING", "FOOTING_MAX", "LINE_OFF",
	"LINE_LEAD", "PROGRESS", "STALL_TIME" }) do
	T.test("the tuning is defined: " .. name, function() T.defined(Delegate[name], name) end)
end

local function P(x) return { x = x, y = 0, z = 0 } end
local STEP = Delegate.RADIUS * 4
local ROUTE = { P(STEP), P(2 * STEP), P(3 * STEP), P(4 * STEP) }
local NEVER = function() return false end
local ALWAYS = function() return true end

-------------------------------------------------------------------------------
-- A route made for

T.test("the body's own spot and a goal far off are the engine's trivial path, no route", function()
	local here = P(0)
	T.eq(Delegate.Trivial({ P(0), P(1000) }, here, 256), true, "its start and the goal, straight across the map")
	T.eq(Delegate.Trivial({ P(0), P(200) }, here, 256), false, "a goal near: a straight walk is the route")
	T.eq(Delegate.Trivial({ P(0), P(500), P(1000) }, here, 256), false, "a turn between: a route")
	T.eq(Delegate.Trivial({ P(300), P(1000) }, here, 256), false, "starting at a waypoint, not where it stands")
	T.eq(Delegate.Trivial({ P(0) }, here, 256), false, "already there")
end)

T.test("it makes for the first waypoint, and passes each it has reached", function()
	local route = Delegate.Route(ROUTE)
	T.eq(route:Next(P(0), NEVER), ROUTE[1], "the first")
	T.eq(route:Next(P(STEP - Delegate.ON), NEVER), ROUTE[2], "standing on the first: the second")
	T.eq(route:Next(P(STEP), NEVER), ROUTE[2], "it never goes back")
end)

T.test("a waypoint below or above it is stood on across the ground", function()
	local route = Delegate.Route(ROUTE)
	local over = { x = STEP - Delegate.ON + 1, y = 0, z = Delegate.ON }
	T.eq(route:Next(over, NEVER), ROUTE[2], "above the first, within reach: on")
	local high = Delegate.Route(ROUTE)
	T.eq(high:Next({ x = STEP, y = 0, z = Delegate.REACH_HEIGHT + 1 }, NEVER), ROUTE[1], "far above it: not on it")
end)

T.test("a waypoint is stood on as near as the body arrives", function()
	T.eq(Delegate.ON, nextsoldier.body.player_body.ARRIVE, "ON is the body's ARRIVE")
end)

T.test("a waypoint round a corner is passed only once it stands on it", function()
	local route = Delegate.Route(ROUTE)
	local nearFirst = P(STEP - Delegate.RADIUS)
	local onlySecond = function(q) return q == ROUTE[2] end
	T.eq(route:Next(nearFirst, onlySecond), ROUTE[2], "near the first with the second in a clear line: on")
	local cornered = Delegate.Route(ROUTE)
	T.eq(cornered:Next(nearFirst, NEVER), ROUTE[1], "the second round a corner: still the first")
	T.eq(cornered:Next(P(STEP - Delegate.ON + 1), NEVER), ROUTE[2], "standing on the first: on round the corner")
end)

T.test("it cuts ahead to the farthest of the next waypoints it can walk to in a straight line", function()
	T.eq(Delegate.Route(ROUTE):Next(P(0), ALWAYS), ROUTE[1 + Delegate.LOOKAHEAD], "as far as it looks ahead")
	local clearTo2 = function(q) return q.x <= 2 * STEP end
	T.eq(Delegate.Route(ROUTE):Next(P(0), clearTo2), ROUTE[2], "no farther than the line is clear")
end)

T.test("the last waypoint is held until reached, then the route is over", function()
	local route = Delegate.Route(ROUTE)
	T.eq(route:Next(P(4 * STEP - Delegate.RADIUS - 1), ALWAYS), ROUTE[4], "the last")
	T.eq(route:Done(), false, "not over")
	T.eq(route:Next(P(4 * STEP), ALWAYS), nil, "reached: nothing more")
	T.eq(route:Done(), true, "over")
end)

T.test("an empty route is over at once", function()
	local route = Delegate.Route({})
	T.eq(route:Next(P(0), ALWAYS), nil, "nothing to make for")
	T.eq(route:Done(), true, "over")
end)

T.test("the floor is looked for along the line, evenly, the ends left out", function()
	local from, to = { x = 0, y = 0, z = 0 }, { x = Delegate.FOOTING_SPACING * 4, y = 0, z = 40 }
	local points = Delegate.Footing(from, to)
	T.eq(#points, 3, "between the ends")
	for i, p in ipairs(points) do
		T.near(p.x, Delegate.FOOTING_SPACING * i, 1e-9, "spaced " .. i)
		T.near(p.z, 10 * i, 1e-9, "at the line's height " .. i)
	end
end)

T.test("a walk shorter than the spacing looks for no floor between", function()
	T.eq(#Delegate.Footing({ x = 0, y = 0, z = 0 }, { x = Delegate.FOOTING_SPACING / 2, y = 0, z = 0 }), 0, "none")
end)

T.test("a long walk is looked at no more than FOOTING_MAX times, still evenly", function()
	local far = { x = Delegate.FOOTING_SPACING * Delegate.FOOTING_MAX * 3, y = 0, z = 0 }
	local points = Delegate.Footing({ x = 0, y = 0, z = 0 }, far)
	T.eq(#points, Delegate.FOOTING_MAX, "capped")
	local step = far.x / (Delegate.FOOTING_MAX + 1)
	T.near(points[1].x, step, 1e-9, "first")
	T.near(points[#points].x, far.x - step, 1e-9, "last")
end)

T.test("off a line it cannot cut back across, it is led along the route's line", function()
	local route = Delegate.Route(ROUTE)
	route:Next(P(STEP), NEVER)
	local lead = route:Next({ x = STEP + 100, y = 40, z = 0 }, NEVER)
	T.near(lead.x, STEP + 100 + Delegate.LINE_LEAD, 1e-9, "ahead of it along the line")
	T.near(lead.y, 0, 1e-9, "on the line")
	T.eq(route.index, 2, "the waypoint is still the second")
end)

T.test("the lead never passes the waypoint", function()
	local route = Delegate.Route(ROUTE)
	route:Next(P(STEP), NEVER)
	local lead = route:Next({ x = 2 * STEP - Delegate.LINE_LEAD / 2, y = 60, z = 0 }, NEVER)
	T.near(lead.x, 2 * STEP, 1e-9, "at the waypoint")
end)

T.test("with a clear line, it makes for the waypoint itself", function()
	local route = Delegate.Route(ROUTE)
	route:Next(P(STEP), NEVER)
	local onlySecond = function(q) return q == ROUTE[2] end
	T.eq(route:Next({ x = STEP + 100, y = 40, z = 0 }, onlySecond), ROUTE[2], "the waypoint")
end)

T.test("a walk getting nearer its waypoint is not stalled", function()
	local route = Delegate.Route(ROUTE)
	local t = 0
	for x = 0, STEP - Delegate.RADIUS, Delegate.PROGRESS do
		T.eq(route:Stalled(P(x), t), false, "at " .. x)
		t = t + Delegate.STALL_TIME / 2
	end
end)

T.test("a walk no nearer its waypoint for STALL_TIME is stalled", function()
	local route = Delegate.Route(ROUTE)
	T.eq(route:Stalled(P(0), 0), false, "begun")
	T.eq(route:Stalled(P(Delegate.PROGRESS / 2), Delegate.STALL_TIME / 2), false, "a little nearer: not yet")
	T.eq(route:Stalled(P(Delegate.PROGRESS / 2), Delegate.STALL_TIME), true, "no nearer for STALL_TIME")
end)

T.test("a new waypoint is a new start", function()
	local route = Delegate.Route(ROUTE)
	route:Stalled(P(0), 0)
	route:Next(P(STEP), NEVER)
	T.eq(route:Stalled(P(STEP), Delegate.STALL_TIME), false, "the second just begun")
	T.eq(route:Stalled(P(STEP), 2 * Delegate.STALL_TIME), true, "and stalled after")
end)

-------------------------------------------------------------------------------
-- The delegate: each tick's point handed to its walker

-- A walker standing at pos, every line clear unless clear says otherwise, steering as steer
-- says (by default, straight on), and keeping what it was asked.
local function Walker(pos, fields)
	fields = fields or {}
	local walker = { pos = pos, approached = {}, steered = {}, cleared = {} }
	function walker:Position() return self.pos end
	function walker:Clear(from, to)
		self.cleared[#self.cleared + 1] = from
		return (fields.clear or ALWAYS)(to)
	end
	function walker:Steer(at, point)
		self.steered[#self.steered + 1] = { at = at, point = point }
		return fields.steer and fields.steer(at, point) or point
	end
	function walker:Approach(point) self.approached[#self.approached + 1] = point end
	return walker
end

T.test("each tick its walker steers toward the point it makes for, and approaches where that leads", function()
	local walker = Walker(P(0), { clear = NEVER })
	local delegate = Delegate.New(ROUTE, walker)
	T.eq(delegate:Update(0), Delegate.MOVING, "moving")
	T.eq(walker.steered[1].at, walker.pos, "steered from where it stands")
	T.eq(walker.steered[1].point, ROUTE[1], "toward the first waypoint")
	T.eq(walker.approached[1], ROUTE[1], "approaching it")
	T.eq(delegate:Goal(), ROUTE[1], "its goal is the waypoint")
end)

T.test("what its walker steers to is what it approaches", function()
	local aside = { x = 1, y = 2, z = 3 }
	local walker = Walker(P(0), { steer = function() return aside end })
	Delegate.New(ROUTE, walker):Update(0)
	T.eq(walker.approached[1], aside, "the steered point")
end)

T.test("lines are judged clear by its walker, from where it stands", function()
	local walker = Walker(P(0))
	Delegate.New(ROUTE, walker):Update(0)
	T.eq(#walker.cleared > 0, true, "asked")
	for i, from in ipairs(walker.cleared) do T.eq(from, walker.pos, "from where it stands " .. i) end
	T.eq(walker.approached[1], ROUTE[1 + Delegate.LOOKAHEAD], "and cut ahead as they allow")
end)

T.test("its route reached, it approaches nothing more and says so", function()
	local walker = Walker(P(4 * STEP))
	local delegate = Delegate.New({ P(4 * STEP) }, walker)
	T.eq(delegate:Update(0), Delegate.REACHED, "reached")
	T.eq(#walker.approached, 0, "nothing approached")
	T.eq(delegate:Goal(), nil, "no goal")
	T.eq(delegate:Done(), true, "done")
end)

T.test("a walk no nearer its waypoint for STALL_TIME is stuck, and approaches nothing", function()
	local walker = Walker(P(0), { clear = NEVER })
	local delegate = Delegate.New(ROUTE, walker)
	T.eq(delegate:Update(0), Delegate.MOVING, "begun")
	T.eq(delegate:Update(Delegate.STALL_TIME), Delegate.STUCK, "stuck")
	T.eq(#walker.approached, 1, "only the first tick's")
end)

T.test("a walker that cannot be asked all of the port is refused", function()
	for _, method in ipairs(Delegate.WALKER) do
		local walker = Walker(P(0))
		walker[method] = nil
		local ok, why = pcall(Delegate.New, ROUTE, walker)
		T.eq(ok, false, "without " .. method)
		T.eq(tostring(why):find(method, 1, true) ~= nil, true, "the refusal names " .. method .. ": " .. tostring(why))
	end
end)

print(("%d of %d passed"):format(T.passed, T.passed + T.failed))
os.exit(T.failed == 0 and 0 or 1)
