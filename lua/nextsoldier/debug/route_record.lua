-- base_nextbot2's path searches as the server ran them, recorded (nb2_routes) so they replay
-- offline under plain LuaJIT (.workbench/bin/route_replay in Club Random). The engine's search
-- is NavAreaBuildPath, priced by the bot's generator (sv_model.PricedInLua); graph.pathfinder
-- is that search rule for rule. A record keeps every price the generator answered, in the
-- order the engine asked, and what the search read of each area it met, so a replay plays
-- those prices back through graph.pathfinder: it matches when it asks the same questions in
-- the same order and ends on the same route. A replay that strays shows where the record, or
-- the twin, parts from the engine.
--
-- A record is { map, searches }; a search is
--   { t, bot = { index, class }, strategy (a name), start, goal (area ids),
--     goalPos = { x, y, z },
--     areas = id -> { x, y, z (its centre), blocked, neighbors (area ids, in the order
--       NavAreaBuildPath walks them; only for an area priced from) },
--     prices = { to, from (area ids), soFar (from's cost so far), cost (the generator's answer,
--       negative: refused) } in the order asked,
--     result = { found, route (area ids) } }
--
--   New(map) -> a record; Add(record, search)
--   NewSearch({ t, bot, strategy, start, goal, goalPos }) -> a search to record into
--   Area(search, id, centre, blocked[, neighbors]): an area met; told again, it keeps what it
--     was first told, and gains its neighbours once
--   Price(search, to, from, soFar, cost): a price the generator answered
--   Finish(search, found, areaIds): the path's areas (RouteOf folds them)
--   RouteOf(areaIds) -> the route, each run of one area folded to one
--   Write(record) -> bytes; Read(bytes) -> record (refuses another format or version)
--   Replay(search) -> { found, route, asked (prices used), stray ({ from, to }: the first
--     question no price answered, nil for none) }
--   Matches(search, replayed) -> whether both searches did the same, and why not
local Buffer = file.buffer
local Pathfinder = graph.pathfinder
local error, format, ipairs, pairs, pcall, sqrt = error, string.format, ipairs, pairs, pcall, math.sqrt
local tonumber, tostring = tonumber, tostring
local huge = math.huge
module ("nextsoldier.debug.route_record")

FORMAT, VERSION = "nb2_route_record", 1

local TRUE, FALSE = 1, 0

-------------------------------------------------------------------------------
-- Recording

function New (map) return { map = map, searches = {} } end

function Add (record, search) record.searches [#record.searches + 1] = search end

function NewSearch (fields)
	return
	{
		t        = fields.t,
		bot      = fields.bot,
		strategy = fields.strategy,
		start    = fields.start,
		goal     = fields.goal,
		goalPos  = fields.goalPos,
		areas    = {},
		prices   = {}
	}
end

function Area (search, id, centre, blocked, neighbors)
	local area = search.areas [id]
	if not area then
		area = { x = centre.x, y = centre.y, z = centre.z, blocked = blocked }
		search.areas [id] = area
	end
	if neighbors and not area.neighbors then area.neighbors = neighbors end
end

function Price (search, to, from, soFar, cost)
	search.prices [#search.prices + 1] = { to = to, from = from, soFar = soFar, cost = cost }
end

function RouteOf (areaIds)
	local route = {}
	for _, id in ipairs (areaIds) do
		if route [#route] ~= id then route [#route + 1] = id end
	end
	return route
end

function Finish (search, found, areaIds)
	search.result = { found = found, route = RouteOf (areaIds) }
end

-------------------------------------------------------------------------------
-- Writing

-- A double, exactly (a time); the engine's own values are singles, written as Float32.
local function WriteNumber (w, x) w:String (format ("%.17g", x)) end
local function WriteBool (w, b) w:Byte (b and TRUE or FALSE) end

local function WritePoint (w, p)
	w:Float32 (p.x)
	w:Float32 (p.y)
	w:Float32 (p.z)
end

local function WriteIds (w, ids)
	w:Varint (#ids)
	for _, id in ipairs (ids) do w:Varint (id) end
end

local function WriteSearch (w, search)
	WriteNumber (w, search.t)
	w:Varint (search.bot.index)
	w:String (search.bot.class)
	w:String (search.strategy)
	w:Varint (search.start)
	w:Varint (search.goal)
	WritePoint (w, search.goalPos)
	local ids = {}
	for id in pairs (search.areas) do ids [#ids + 1] = id end
	w:Varint (#ids)
	for _, id in ipairs (ids) do
		local area = search.areas [id]
		w:Varint (id)
		WritePoint (w, area)
		WriteBool (w, area.blocked)
		WriteBool (w, area.neighbors ~= nil)
		if area.neighbors then WriteIds (w, area.neighbors) end
	end
	w:Varint (#search.prices)
	for _, price in ipairs (search.prices) do
		w:Varint (price.to)
		w:Varint (price.from)
		-- what the engine passed and was answered, as the singles it keeps them in
		w:Float32 (price.soFar)
		w:Float32 (price.cost)
	end
	WriteBool (w, search.result.found)
	WriteIds (w, search.result.route)
end

function Write (record)
	local w = Buffer.Writer ()
	w:String (FORMAT)
	w:Varint (VERSION)
	w:String (record.map)
	w:Varint (#record.searches)
	for _, search in ipairs (record.searches) do WriteSearch (w, search) end
	return w:Bytes ()
end

-------------------------------------------------------------------------------
-- Reading

local function ReadNumber (r) return tonumber (r:String ()) end
local function ReadBool (r) return r:Byte () == TRUE end

local function ReadPoint (r)
	return
	{
		x = r:Float32 (),
		y = r:Float32 (),
		z = r:Float32 ()
	}
end

local function ReadIds (r)
	local ids = {}
	for i = 1, r:Varint () do ids [i] = r:Varint () end
	return ids
end

local function ReadSearch (r)
	local search = NewSearch (
		{
			t        = ReadNumber (r),
			bot      = { index = r:Varint (), class = r:String () },
			strategy = r:String (),
			start    = r:Varint (),
			goal     = r:Varint (),
			goalPos  = ReadPoint (r)
		}
	)
	for _ = 1, r:Varint () do
		local id = r:Varint ()
		local area = ReadPoint (r)
		area.blocked = ReadBool (r)
		if ReadBool (r) then area.neighbors = ReadIds (r) end
		search.areas [id] = area
	end
	for i = 1, r:Varint () do
		search.prices [i] =
		{
			to    = r:Varint (),
			from  = r:Varint (),
			soFar = r:Float32 (),
			cost  = r:Float32 ()
		}
	end
	search.result = { found = ReadBool (r), route = ReadIds (r) }
	return search
end

function Read (bytes)
	local r = Buffer.Reader (bytes)
	local ok, header = pcall (r.String, r)
	if not ok or header ~= FORMAT then error ("not a route record", 2) end
	local version = r:Varint ()
	if version ~= VERSION then error ("a route record of version " .. tostring (version) .. ", not " .. VERSION, 2) end
	local record = New (r:String ())
	for i = 1, r:Varint () do record.searches [i] = ReadSearch (r) end
	return record
end

-------------------------------------------------------------------------------
-- Replaying

-- The question no price answered: the replay stops there.
local STRAY = {}

local function Distance (a, b)
	local dx, dy, dz = a.x - b.x, a.y - b.y, a.z - b.z
	return sqrt (dx * dx + dy * dy + dz * dz)
end

local NO_NEIGHBORS = {}

-- graph.pathfinder's graph over the record: the engine's neighbours, its blocked areas left
-- unpriced as it leaves them, and each price played back in turn.
local function Graph (search, replay)
	local graph = {}
	function graph:Neighbors (id)
		local area = search.areas [id]
		-- an area never priced from had nothing the engine asked of it: no neighbour it priced
		return area and area.neighbors or NO_NEIGHBORS
	end
	function graph:Cost (from, to)
		local area = search.areas [to]
		if area and area.blocked then return -1 end
		local price = search.prices [replay.asked + 1]
		if not (price and price.from == from and price.to == to) then
			replay.stray = { from = from, to = to, expected = price }
			error (STRAY)
		end
		replay.asked = replay.asked + 1
		return price.cost
	end
	function graph:Estimate (id) return Distance (search.areas [id], search.goalPos) end
	return graph
end

function Replay (search)
	local replay = { asked = 0, stray = nil }
	local run = Pathfinder.New (Graph (search, replay), search.start, search.goal, huge)
	local ok, err = pcall (function ()
		while run:Step (huge) == Pathfinder.RUNNING do end
	end)
	if not ok and err ~= STRAY then error (err, 0) end
	replay.found = run.status == Pathfinder.FOUND
	replay.route = run:Route ()
	return replay
end

local function Link (from, to) return from .. " -> " .. to end

function Matches (search, replayed)
	local stray = replayed.stray
	if stray then
		local expected = stray.expected
		local asked = expected and "it asked " .. Link (expected.from, expected.to) or "it had asked everything"
		return false, format ("the replay asked about %s, which the engine did not ask then (%s)",
			Link (stray.from, stray.to), asked)
	end
	local unasked = #search.prices - replayed.asked
	if unasked > 0 then return false, format ("the engine asked %d price(s) the replay never did", unasked) end
	local result = search.result
	if result.found ~= replayed.found then
		if result.found then return false, "the engine found its goal and the replay did not" end
		return false, "the replay found a goal the engine did not"
	end
	local route = result.route
	for i = 1, #route > #replayed.route and #route or #replayed.route do
		if route [i] ~= replayed.route [i] then
			return false, format ("the routes part at step %d: area %s in the engine's, %s in the replay's", i,
				tostring (route [i]), tostring (replayed.route [i]))
		end
	end
	return true
end
