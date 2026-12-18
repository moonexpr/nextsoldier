-- The tree a soldier runs beside its main one, as L4D2's survivors run their legs: who it
-- is with, and where that puts its feet. Its root is native (nextsoldier.engine.NextLegs);
-- what it does under that is nextsoldier.behavior.gib_behaviors'. With no group to be part of
-- yet, it waits. A group's orders (Muster, FallBack, Assault) give each member a place of its
-- own; its cohesion is L4D2's team situation's.
local Enum = core.enum
local Geometry = math.geometry
local Select = list.select
local floor, ceil, pi, min, max, cos, sin, atan2, abs = math.floor, math.ceil, math.pi, math.min, math.max, math.cos,
math.sin, math.atan2, math.abs
local huge = math.huge
local ipairs, pairs, setmetatable, error, tostring = ipairs, pairs, setmetatable, error, tostring
local remove, sort = table.remove, table.sort
local nextsoldier = nextsoldier
local nextbot2 = nextbot2
module ("nextsoldier.behavior.group_identity")

--- A squad's modes, a `core.enum` from 0: `STATIONARY`, `ALERT`, `CAUTIOUS`, `PANIC` and `CLOSE`.
--- The mode is one whole number on the squad's order, and each names the action its members run
--- under the order's (`gib_behaviors.MODE_ACTIONS`).
---@type table
MODE = Enum.New ("LegsMode", 0, { "STATIONARY", "ALERT", "CAUTIOUS", "PANIC", "CLOSE" })

--- The share of a full squad that, once lost, is heavy casualties: its leader then calls the fall
--- back.
CASUALTY_SHARE = 0.5

-- How many stand abreast falling back, the rest in rows behind them.
local ROW = 4

-- How much further out than its members need an order looks for places the map refuses
-- nearer: rings around a muster, rows behind a fall back.
local SPARE_RINGS, SPARE_ROWS = 3, 3

--- An assault's places, in units: they keep `ROOM_INSET` clear of the room's walls, and its stack
--- keeps within `STACK_REACH` of the entrance, each place hidden from the room with `STACK_COVER`
--- to spare all round it, as a member stops near its place rather than on it.
ROOM_INSET, STACK_REACH, STACK_COVER = 48, 384, 32
--- Going in, an assault's points lie within `BREACH_REACH` of the entrance, and `BREACH_FUNNEL` or
--- more to either side of the line in through the doorway, where those behind come in. In units.
BREACH_REACH, BREACH_FUNNEL = 288, 96
--- With an enemy known in the room, an assault's points ring it `ENCIRCLE_RADIUS` off, give or take
--- `ENCIRCLE_BAND`, so the squad has a room's breadth to fight across. Where the walls leave too
--- little of the ring to surround it, the ring is drawn in by `ENCIRCLE_STEP` down to `ENCIRCLE_MIN`.
--- In units.
ENCIRCLE_RADIUS, ENCIRCLE_BAND, ENCIRCLE_MIN, ENCIRCLE_STEP = 192, 48, 96, 24
--- How far outside the front entrance, in units, an assault's decoy shows itself, in the doorway's
--- line. A room with more than one entrance is taken from the others, off the squad's flow.
SHOW_OUT = 64
-- How near another's seat a seat is that one: a body's breadth.
local SEAT_CLEARANCE = 32

-- Whether segments ab and cd cross, apart from touching or running along each other: a point
-- within ON_LINE of a line (twice the area it makes with it) is on it, as a ring's slot due west
-- of its point lies a rounding off the line through it.
local ON_LINE = 1e-6

local function Cross (a, b, c, d)
	local function Side (p, q, r)
		local side = (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
		return (side > ON_LINE and 1) or (side < -ON_LINE and -1) or 0
	end
	return Side (a, b, c) * Side (a, b, d) < 0 and Side (c, d, a) * Side (c, d, b) < 0
end

-- Swaps two members' places where their walks there cross, until none do. Uncrossed, the two
-- walks are shorter together, so it ends; walks that cross nowhere are left as they were chosen.
local function Untangle (places, members)
	local placed = {}
	for member in pairs (places) do placed [#placed + 1] = member end
	local swapped = true
	while swapped do
		swapped = false
		for i = 1, #placed do
			for j = i + 1, #placed do
				local a, b = placed [i], placed [j]
				if Cross (members [a], places [a], members [b], places [b]) then
					places [a], places [b], swapped = places [b], places [a], true
				end
			end
		end
	end
	return places
end

-- Each member in turn, the furthest from point first, takes the nearest slot left, so a
-- straggler keeps to its own side and the crowd fills in around it; then their places are
-- untangled. Members left when the slots run out have none.
local function Assign (point, slots, members)
	local places, open = {}, {}
	for i = 1, #slots do open [i] = slots [i] end
	local order = Select.Order (members, function (a, b)
		return Geometry.DistanceSquared (a, point) > Geometry.DistanceSquared (b, point)
	end)
	for _, member in ipairs (order) do
		local slot, _, place = Select.Lowest (open, function (s) return Geometry.DistanceSquared (members [member], s) end)
		if not slot then break end
		places [member] = slot
		remove (open, place)
	end
	return Untangle (places, members)
end

local function Anywhere (slot) return slot end

--- A squad's order, shared by all its members: where each member's place is, the squad's mode and
--- leader, its casualties and its battery, and how far an assault has gone. `Muster`, `FallBack` and
--- `Assault` make one.
---@class nextsoldier.behavior.group_identity.Order
local Order = {}
Order.__index = Order

--- A squad's battery, its effectiveness: the spec `nextbot2.behavior.battery.New` makes each order's
--- battery from. Spent, the squad musters (`Order:Recharge`).
---@type table
SQUAD_BATTERY = { capacity = 100, recharge = 2, empty = 10, recovered = 60 }
--- What a casualty draws from its squad's battery.
CASUALTY_COST = 25

local function NewOrder (class, fields)
	fields.mode, fields.size, fields.lost, fields.seats = MODE.STATIONARY, 0, 0, {}
	fields.battery = nextbot2.behavior.battery.New (SQUAD_BATTERY)
	return setmetatable (fields, class)
end

--- Sets the squad's mode. A number that is not one of `MODE` raises an error, blamed on the caller.
---@param mode number The mode, one of `MODE`.
---@return nil
function Order:SetMode (mode)
	if not MODE (mode) then error ("no squad mode " .. tostring (mode), 2) end
	self.mode = mode
end

--- Sets the ways out a panicked squad makes for.
---@param exits table|nil The ways out, a list of points, or nil for none known.
---@return nil
function Order:SetExits (exits) self.exits = exits end

--- Sets the room the squad is in. Its ways out become the order's, and a member evacuating it hides
--- out of its sight (`Hideout`).
---@param room table The room, `{ center, seen, exits }`: its middle, `seen (point)`, whether the room
--- sees a point, and its ways out, a list of points.
---@return nil
function Order:SetRoom (room)
	self.room = room
	self.exits = room.exits
end

--- Gives each member a place of its own: a muster's in rings round its point, a fall back's in rows
--- across the way from the threat. Each member, the furthest from the point first, takes the nearest
--- place left, and two members whose walks there cross swap places. The squad is as many as it is
--- given members.
---@param members table The members' positions, a list of points.
---@param spacing number How far apart the places are, in units.
---@param admit? function `admit (slot)`, where a body would stand for a slot, or nil where none can.
--- Every slot is admitted where it is left out.
---@return table places Each member's place by its index in `members`, a point; a member the map left
--- no room for has none.
function Order:Places (members, spacing, admit)
	admit = admit or Anywhere
	self.size = #members
	-- a group (a muster's ring, a fall back's row) at a time, whole but for the last that is
	-- wanted: of it, as many as are left to place, those nearest the members' middle, so a ring
	-- partly filled faces those coming in
	local slots, group, current = {}, {}, nil
	for candidate, of in self:Candidates (#members, spacing) do
		if of ~= current then
			if #slots + #group >= #members then break end
			for _, slot in ipairs (group) do slots [#slots + 1] = slot end
			group, current = {}, of
		end
		local slot = admit (candidate)
		if slot then group [#group + 1] = slot end
	end
	local wanted = min (#members - #slots, #group)
	if wanted > 0 then
		local middle = { x = 0, y = 0 }
		for _, member in ipairs (members) do middle.x, middle.y = middle.x + member.x / #members, middle.y + member.y / #members end
		local nearest = Select.Order (group, function (a, b)
			return Geometry.Distance2D (a, middle) < Geometry.Distance2D (b, middle)
		end)
		for i = 1, wanted do slots [#slots + 1] = group [nearest [i]] end
	end
	return Assign (self.point, slots, members)
end

--- Where the member given a place waits, staged, to go in. Only an assault stages.
---@param place table The member's place, as `Places` gave it.
---@return table|nil staging The point it stages at, or nil for none.
function Order:StagingOf (place) return self.staging and self.staging [place] end

--- Marks a member as at its staging place, from the time given. A member staged already keeps its
--- first time.
---@param member any The member, the soldier its legs tell as `me`. An order keeps a member by identity alone.
---@param now number The time, in seconds.
---@return nil
function Order:Staged (member, now)
	self.stagedAt = self.stagedAt or {}
	self.stagedAt [member] = self.stagedAt [member] or now
end

--- When a member was staged.
---@param member any The member, kept by identity.
---@return number|nil at The time it was staged, in seconds, or nil where it is not.
function Order:StagedAt (member) return self.stagedAt and self.stagedAt [member] end

--- Whether every member left alive is staged.
---@return boolean staged True once at least one is staged and none alive is not.
function Order:AllStaged ()
	local staged = 0
	for _ in pairs (self.stagedAt or {}) do staged = staged + 1 end
	return staged > 0 and staged >= self.size - self.lost
end

--- Gives the signal to go in.
---@return boolean given True the first time it is given, false after.
function Order:Signal ()
	if self.signalled then return false end
	self.signalled = true
	return true
end

--- Whether the signal to go in has been given.
---@return boolean signalled True once it has.
function Order:Signalled () return self.signalled == true end

--- The assault point the member given a place takes going in. Only an assault has them.
---@param place table The member's place, as `Places` gave it.
---@return table|nil point The assault point, or nil for none.
function Order:BreachOf (place) return self.breach and self.breach [place] end

--- The decoy's part, for the member given a place.
---@param place table The member's place, as `Places` gave it.
---@return table|nil part `{ show, hide }`: where it shows itself, outside the front and in the room's
--- sight, and where it hides beside the front. Nil for any member that is not the decoy.
function Order:DecoyOf (place) return self.decoys and self.decoys [place] end

--- Names the squad's decoy. If it leaves the squad, falling, it has drawn the enemy (`Leave`).
---@param member any The member, kept by identity.
---@return nil
function Order:Decoy (member) self.decoy = member end

--- Marks the enemy as drawn by the decoy, by its contact or by its showing long enough, so the rest
--- may go in.
---@return nil
function Order:Engage () self.engaged = true end

--- Whether the enemy has been drawn by the decoy.
---@return boolean engaged True once it has.
function Order:Engaged () return self.engaged == true end

--- Marks a member as holding its assault point, from the time given. A member's first time is kept,
--- and the squad's quiet starts again from it.
---@param member any The member, kept by identity.
---@param now number The time, in seconds.
---@return nil
function Order:Breached (member, now)
	self.breachedAt = self.breachedAt or {}
	if self.breachedAt [member] then return end
	self.breachedAt [member] = now
	self.quiet = max (self.quiet or now, now)
end

--- Whether every member left alive holds its assault point.
---@return boolean held True once at least one holds its point and none alive does not.
function Order:AllBreached ()
	local held = 0
	for _ in pairs (self.breachedAt or {}) do held = held + 1 end
	return held > 0 and held >= self.size - self.lost
end

--- Tells the order that a member met the enemy, so the squad's quiet starts again.
---@param now number The time, in seconds.
---@return nil
function Order:Contact (now) self.quiet = max (self.quiet or now, now) end

--- Since when nothing has happened going in: the last member taking its point, or the last contact.
---@return number|nil since The time, in seconds, or nil before either.
function Order:QuietSince () return self.quiet end

--- Calls the room clear.
---@return boolean called True the first time it is called, false after.
function Order:CallClear ()
	if self.cleared then return false end
	self.cleared = true
	return true
end

--- Names the member who leads the squad and calls its fall back.
---@param member any The member, kept by identity.
---@return nil
function Order:Lead (member) self.leader = member end

--- Takes a member out of the squad: it no longer leads, stages or holds a point, and its seat is free.
--- The decoy leaving means the enemy is drawn.
---@param member any The member, kept by identity.
---@return nil
function Order:Leave (member)
	if self.leader == member then self.leader = nil end
	if self.decoy ~= nil and self.decoy == member then self.engaged = true end
	if self.stagedAt then self.stagedAt [member] = nil end
	if self.breachedAt then self.breachedAt [member] = nil end
	self.seats [member] = nil
end

--- Counts a member killed as a casualty, draws `CASUALTY_COST` from the squad's battery, and takes the
--- member out of the squad.
---@param member any The member, kept by identity.
---@return nil
function Order:Casualty (member)
	self.lost = self.lost + 1
	if self.battery then self.battery:Draw (nil, CASUALTY_COST) end
	self:Leave (member)
end

--- Reads the squad's battery at a time, on its leader's turn. Spent, the squad musters: its mode
--- becomes `CLOSE` until the battery recovers, and then goes back to what it was. A routed squad is
--- left to its rout.
---@param now number The time, in seconds.
---@return nil
function Order:Recharge (now)
	local battery = self.battery
	if not battery then return end
	if battery:Exhausted (now) then
		if not self.mustering and not self.routed then
			self.mustering = { mode = self.mode }
			self:SetMode (MODE.CLOSE)
		end
	elseif self.mustering then
		local mode = self.mustering.mode
		self.mustering = nil
		if not self.routed then self:SetMode (mode) end
	end
end

--- Whether the squad is spent and mustering to recharge (`Recharge`).
---@return boolean mustering True while it musters.
function Order:Mustering () return self.mustering ~= nil end

--- Whether the squad's casualties are heavy: a full squad, with a leader and others to lead, that has
--- lost `CASUALTY_SHARE` of those it placed.
---@return boolean heavy True where they are.
function Order:HeavyCasualties ()
	return self.leader ~= nil and self.size > 1 and self.lost >= self.size * CASUALTY_SHARE
end

--- Routs the squad where its casualties are heavy: its mode becomes `PANIC`, and it evacuates.
---@return boolean routed True the one time it routs, false otherwise.
function Order:Rout ()
	if self.routed or not self:HeavyCasualties () then return false end
	self.routed = true
	self:SetMode (MODE.PANIC)
	return true
end

--- Evacuates the squad away from a danger near it: its mode becomes `PANIC`. A squad routed already
--- does not evacuate again.
---@param threat table Where the danger is, a point.
---@return boolean evacuated True the one time it evacuates, false otherwise.
function Order:Endanger (threat)
	if self.routed then return false end
	self.routed, self.from = true, threat
	self:SetMode (MODE.PANIC)
	return true
end

--- Gives a member the seat nearest a point that is a body's breadth clear of every seat another
--- member holds, in place of any seat it held.
---@param member any The member, kept by identity.
---@param seats table The seats, a list of points.
---@param near table The point a seat is chosen nearest to.
---@return table|nil seat The seat, now the member's, or nil where every one is held.
function Order:Seat (member, seats, near)
	local held = self.seats
	held [member] = nil
	local seat = Select.Nearest (seats, near, nil, function (spot)
		for _, other in pairs (held) do
			if Geometry.Distance2D (spot, other) < SEAT_CLEARANCE then return false end
		end
		return true
	end)
	held [member] = seat
	return seat
end

local Gather = setmetatable ({}, Order)
Gather.__index = Gather

-- How many rings around a point hold count, each with room for as many as fit spacing apart.
local function RingsFor (count)
	local rings, held = 0, 1
	while held < count do
		rings = rings + 1
		held = held + floor (2 * pi * rings)
	end
	return rings
end

-- Its point, then whole rings around it, out to SPARE_RINGS past those count needs: each slot
-- and its ring (the point's is 0).
function Gather:Candidates (count, spacing)
	local point = self.point
	local ring, around, index = 0, { point }, 0
	local last = RingsFor (count) + SPARE_RINGS
	return function ()
		index = index + 1
		while index > #around do
			ring, index = ring + 1, 1
			if ring > last then return nil end
			around = Geometry.Circle (point, ring * spacing, floor (2 * pi * ring), 0)
		end
		local slot = around [index]
		return { x = slot.x, y = slot.y, z = point.z }, ring
	end
end

local Withdraw = setmetatable ({}, Order)
Withdraw.__index = Withdraw

-- Rows of ROW across the way from the threat, from its point away, each centred, out to
-- SPARE_ROWS past those count needs: each slot and its row (the point's is 0).
function Withdraw:Candidates (count, spacing)
	local rows = ceil (count / ROW)
	local last = rows + SPARE_ROWS
	local row, column = 0, -1
	return function ()
		-- the last row count needs holds what is left of count, every row after it a full one
		local abreast = row == rows - 1 and count - row * ROW or ROW
		column = column + 1
		if column >= abreast then row, column = row + 1, 0 end
		if row >= last then return nil end
		abreast = row == rows - 1 and count - row * ROW or ROW
		return Geometry.Offset2D (self.point, self.from, row * spacing, (column - (abreast - 1) / 2) * spacing), row
	end
end

--- An assault's order: an order on a room, which stages its members around the entrance and sends
--- them in to assault points. `Assault` makes one.
---@class nextsoldier.behavior.group_identity.Assault : nextsoldier.behavior.group_identity.Order
local Breach = setmetatable ({}, Order)
Breach.__index = Breach

-- Of slots, count spacing apart: the first the furthest from from, then each the one furthest
-- from all those chosen and from; fewer where the slots run out.
local function Farthest (slots, from, count, spacing)
	local chosen, near = {}, {}
	for i, slot in ipairs (slots) do near [i] = Geometry.Distance2D (slot, from) end
	while #chosen < count do
		local best
		for i = 1, #slots do
			if near [i] >= spacing and (not best or near [i] > near [best]) then best = i end
		end
		if not best then break end
		local pick = slots [best]
		chosen [#chosen + 1] = pick
		for i, slot in ipairs (slots) do near [i] = min (near [i], Geometry.Distance2D (slot, pick)) end
	end
	return chosen
end

-- Of slots, count spacing apart, the nearest to from first; fewer where the slots run out.
local function Nearest (slots, from, count, spacing)
	local order = Select.Order (slots, function (a, b) return Geometry.Distance2D (a, from) < Geometry.Distance2D (b, from) end)
	local chosen = {}
	for _, i in ipairs (order) do
		if #chosen == count then break end
		local slot, clear = slots [i], true
		for _, other in ipairs (chosen) do
			if Geometry.Distance2D (slot, other) < spacing then clear = false break end
		end
		if clear then chosen [#chosen + 1] = slot end
	end
	return chosen
end

-- Through one doorway: the members nearest it first, each to the deepest place left, so none
-- stops in the way of those behind. Members left when the slots run out have none.
local function Pair (entry, slots, starts)
	local Depth = function (p) return Geometry.Distance2D (p, entry) end
	local first = Select.Order (starts, function (a, b) return Depth (a) < Depth (b) end)
	local deepest = Select.Order (slots, function (a, b) return Depth (a) > Depth (b) end)
	local places = {}
	for rank, member in ipairs (first) do places [member] = slots [deepest [rank]] end
	return places
end

-- The room's floor in a lattice spacing / 2 apart, ROOM_INSET clear of its walls, that admit lets.
local function Floor (room, spacing, admit)
	local slots, step = {}, spacing / 2
	for x = room.lo.x + ROOM_INSET, room.hi.x - ROOM_INSET + 0.001, step do
		for y = room.lo.y + ROOM_INSET, room.hi.y - ROOM_INSET + 0.001, step do
			local slot = admit ({ x = x, y = y, z = room.center.z })
			if slot then slots [#slots + 1] = slot end
		end
	end
	return slots
end

-- Whether the room sees p, or the ground STACK_COVER round it.
local AROUND = {}
for i = 0, 7 do AROUND [i + 1] = { cos (i * pi / 4) * STACK_COVER, sin (i * pi / 4) * STACK_COVER } end

local function InSight (room, p)
	if room.seen (p) then return true end
	for _, d in ipairs (AROUND) do
		if room.seen ({ x = p.x + d [1], y = p.y + d [2], z = p.z }) then return true end
	end
	return false
end

-- The ground outside the entrance within STACK_REACH of it, in a lattice spacing / 2 apart, that
-- admit lets and the room does not see, with STACK_COVER to spare.
local function Outside (room, spacing, admit)
	local out = Geometry.Normalize2D (Geometry.Sub (room.entry, room.center))
	local side = Geometry.Left2D (out)
	local slots, step = {}, spacing / 2
	for along = step, STACK_REACH, step do
		for across = -STACK_REACH, STACK_REACH, step do
			if along * along + across * across <= STACK_REACH * STACK_REACH then
				local p = { x = room.entry.x + out.x * along + side.x * across, y = room.entry.y + out.y * along + side.y * across,
					z = room.entry.z }
				local slot = not InSight (room, p) and admit (p)
				if slot and not InSight (room, slot) then slots [#slots + 1] = slot end
			end
		end
	end
	return slots
end

-- The assault points going in, for the members ranked by turn through the doorway (each a
-- start): of the floor within BREACH_REACH of the entrance and off the line in through it, the
-- first the best the room scores, each next the best on the other side of the line from the one
-- before (the best anywhere where that side has none left), spacing apart.
local function BreachPoints (room, floor, turn, starts, spacing)
	local into = Geometry.Normalize2D (Geometry.Sub (room.center, room.entry))
	local left = Geometry.Left2D (into)
	local candidates = {}
	for _, p in ipairs (floor) do
		local d = Geometry.Sub (p, room.entry)
		local across = d.x * left.x + d.y * left.y
		if Geometry.Distance2D (p, room.entry) <= BREACH_REACH and (across >= BREACH_FUNNEL or across <= -BREACH_FUNNEL) then
			candidates [#candidates + 1] = { point = p, side = across > 0 and 1 or -1, score = room.score (p) }
		end
	end
	local points, chosen, side = {}, {}, nil
	for _, member in ipairs (turn) do
		local best
		-- the other side first, then either (0)
		for _, wanted in ipairs (side and { -side, 0 } or { 0 }) do
			for _, c in ipairs (candidates) do
				local clear = (wanted == 0 or c.side == wanted) and (not best or c.score > best.score)
				for _, other in ipairs (chosen) do
					if clear and Geometry.Distance2D (c.point, other) < spacing then clear = false end
				end
				if clear then best = c end
			end
			if best then break end
		end
		if not best then break end
		points [member], side = best.point, best.side
		chosen [#chosen + 1] = best.point
	end
	return points
end

--- Where a member hides, having evacuated the room by a way out: the ground past it, out of the room's
--- sight with `STACK_COVER` to spare, nearest the way out and apart from where the others hide. The
--- spot is kept once found.
---@param member any The member, kept by identity.
---@param exit table The way out it took, a point.
---@param apart number How far from the others it hides, in units.
---@param admitAt function `admitAt (around)`, the map's word on ground around a point: an `admit` as
--- `Places` takes it.
---@return table|nil spot The spot, or nil where no room was set (`SetRoom`) or none is found.
function Order:Hideout (member, exit, apart, admitAt)
	local room = self.room
	if not (room and room.seen) then return nil end
	self.hideouts = self.hideouts or {}
	if self.hideouts [member] then return self.hideouts [member] end
	local out = Geometry.Normalize2D (Geometry.Sub (exit, room.center))
	local outside = { x = exit.x + out.x * apart, y = exit.y + out.y * apart, z = exit.z }
	local ground = Outside ({ entry = exit, center = room.center, seen = room.seen }, apart, admitAt (outside))
	local nearest = Select.Order (ground, function (a, b) return Geometry.Distance2D (a, exit) < Geometry.Distance2D (b, exit) end)
	for _, i in ipairs (nearest) do
		local spot, clear = ground [i], true
		for other, taken in pairs (self.hideouts) do
			if other ~= member and Geometry.Distance2D (spot, taken) < apart then clear = false break end
		end
		if clear then
			self.hideouts [member] = spot
			return spot
		end
	end
	return nil
end

-- How far apart two angles are, the short way round.
local function AngleApart (a, b)
	local d = abs (a - b) % (2 * pi)
	return d > pi and 2 * pi - d or d
end

-- The floor on a ring radius round enemy, ENCIRCLE_BAND either side, each with its angle round it.
local function Ring (floor, enemy, radius)
	local ring = {}
	for _, p in ipairs (floor) do
		local off = abs (Geometry.Distance2D (p, enemy) - radius)
		if off <= ENCIRCLE_BAND then ring [#ring + 1] = { point = p, angle = atan2 (p.y - enemy.y, p.x - enemy.x), off = off } end
	end
	sort (ring, function (a, b) return a.angle < b.angle end)
	return ring
end

-- The arc of the ring the floor covers: where it starts (the angle after the widest stretch with
-- no floor), how far round it goes, and that widest stretch.
local function Arc (ring)
	local gap, after = ring [1].angle + 2 * pi - ring [#ring].angle, 1
	for i = 2, #ring do
		if ring [i].angle - ring [i - 1].angle > gap then gap, after = ring [i].angle - ring [i - 1].angle, i end
	end
	return ring [after].angle, 2 * pi - gap, gap
end

-- With an enemy in the room, count assault points round it, spacing apart, surrounding it as the
-- walls allow: on a ring ENCIRCLE_RADIUS off, drawn in while the walls leave half of it or more
-- with no floor; the points spread evenly over the arc the floor covers, both its ends taken, or,
-- on a whole ring, evenly round from its far side from the entrance.
local function EncirclePoints (room, floor, count, spacing)
	local enemy = room.enemy
	local ring
	for radius = ENCIRCLE_RADIUS, ENCIRCLE_MIN, -ENCIRCLE_STEP do
		local candidates = Ring (floor, enemy, radius)
		if candidates [1] then
			ring = candidates
			local _, _, gap = Arc (candidates)
			if gap < pi then break end
		end
	end
	if not ring then return {} end
	local first, span, gap = Arc (ring)
	local targets = {}
	if gap <= 2 * pi / count then
		local far = atan2 (enemy.y - room.entry.y, enemy.x - room.entry.x)
		for k = 0, count - 1 do targets [k + 1] = far + 2 * pi * k / count end
	else
		for k = 0, count - 1 do targets [k + 1] = first + (count > 1 and span * k / (count - 1) or span / 2) end
	end
	local points = {}
	for _, target in ipairs (targets) do
		local best, bestApart
		for _, c in ipairs (ring) do
			local clear = true
			for _, other in ipairs (points) do
				if Geometry.Distance2D (c.point, other) < spacing then clear = false break end
			end
			local apart = AngleApart (c.angle, target)
			if clear and (not best or apart < bestApart or (apart == bestApart and c.off < best.off)) then best, bestApart = c, apart end
		end
		if best then points [#points + 1] = best.point end
	end
	return points
end

-- Each member's place filling the room, its stack around the entrance first: the stack taken
-- nearest the entrance, its places matched from where the members stand; the room's places taken
-- deepest first, paired with the stack in turn through the doorway, its front deepest. admitAt(around) -> the map's
-- word on slots around a point, for the ground outside the entrance.
-- The front, the entrance the most of the squad's flow comes in by (the nearest the squad's
-- approach, room.entry, where the flow ties), and the others the rest stage at: those the enemy's
-- flow does not come in by (enemyFlow), where it would meet them on its way in, unless it comes in
-- by all of them; nil for a room with one entrance.
local function Fronts (room)
	local entrances = room.entrances
	if not entrances or #entrances < 2 then return nil end
	local front
	for _, e in ipairs (entrances) do
		local flow, best = e.flow or 0, front and (front.flow or 0)
		if not front or flow > best
			or (flow == best and Geometry.Distance2D (e.pos, room.entry) < Geometry.Distance2D (front.pos, room.entry)) then
			front = e
		end
	end
	local others, theirs = {}, {}
	for _, e in ipairs (entrances) do
		if e ~= front then
			local into = (e.enemyFlow or 0) > 0 and theirs or others
			into [#into + 1] = e.pos
		end
	end
	return front.pos, #others > 0 and others or theirs
end

-- The way out of the room through entrance.
local function OutOf (room, entrance) return Geometry.Normalize2D (Geometry.Sub (entrance, room.center)) end

-- count places to stage at around entrance: the ground outside it the room does not see, nearest it.
local function StackAt (room, entrance, count, spacing, admitAt)
	local out = OutOf (room, entrance)
	local outside = { x = entrance.x + out.x * spacing, y = entrance.y + out.y * spacing, z = entrance.z }
	return Nearest (Outside ({ entry = entrance, center = room.center, seen = room.seen }, spacing, admitAt (outside)),
		entrance, count, spacing)
end

--- Places by an entrance out of a room's sight: the ground outside it that the room does not see,
--- nearest the entrance, as an assault stages. It is where to keep what the room's fight must not find.
---@param room table The room, `{ center, seen }`: its middle, and `seen (point)`, whether it sees a point.
---@param entrance table The entrance, a point.
---@param count number How many places.
---@param spacing number How far apart they are, in units.
---@param admitAt function `admitAt (around)`, the map's word on ground around a point.
---@return table places The places, a list of points, nearest the entrance first; fewer where the
--- ground runs out.
function Hidden (room, entrance, count, spacing, admitAt) return StackAt (room, entrance, count, spacing, admitAt) end

-- The members (indices of starts) split over entrances: each entrance first takes the nearest
-- left (the farthest from them choosing first), so none is empty while members last; the rest
-- each the nearest entrance with room for its share. -> member -> entrance index.
local function Split (starts, members, entrances)
	local share = ceil (#members / #entrances)
	local of, count, left = {}, {}, {}
	for _, m in ipairs (members) do left [m] = true end
	local middle = { x = 0, y = 0 }
	for _, m in ipairs (members) do middle.x, middle.y = middle.x + starts [m].x / #members, middle.y + starts [m].y / #members end
	local far = Select.Order (entrances, function (a, b) return Geometry.Distance2D (a, middle) > Geometry.Distance2D (b, middle) end)
	for _, e in ipairs (far) do
		local nearest
		for _, m in ipairs (members) do
			if left [m] and (not nearest or Geometry.Distance2D (starts [m], entrances [e]) < Geometry.Distance2D (starts [nearest], entrances [e])) then
				nearest = m
			end
		end
		if nearest then of [nearest], count [e], left [nearest] = e, 1, nil end
	end
	for _, m in ipairs (members) do
		if left [m] then
			local best
			for e = 1, #entrances do
				if (count [e] or 0) < share and (not best or Geometry.Distance2D (starts [m], entrances [e]) < Geometry.Distance2D (starts [m], entrances [best])) then
					best = e
				end
			end
			of [m], count [best] = best, (count [best] or 0) + 1
		end
	end
	return of
end

--- Places the squad through one entrance, as a room with one entrance or a squad of one is taken: the
--- stack nearest it, the room's places taken deepest first, and the assault points encircling a
--- known enemy, or else the best the room scores by the entrance. `Places` calls it.
---@param members table The members' positions, a list of points.
---@param spacing number How far apart the places are, in units.
---@param floor table The room's floor the places are taken from, a list of points.
---@param admitAt function `admitAt (around)`, the map's word on ground around a point.
---@return table places Each member's place in the room by its index in `members`.
function Breach:ThroughOne (members, spacing, floor, admitAt)
	local stack = Assign (self.entry, StackAt (self.room, self.entry, #members, spacing, admitAt), members)
	local starts = {}
	for i, member in ipairs (members) do starts [i] = stack [i] or member end
	local places = Pair (self.entry, Farthest (floor, self.entry, #members, spacing), starts)
	local turn = Select.Order (starts, function (a, b)
		return Geometry.Distance2D (a, self.entry) < Geometry.Distance2D (b, self.entry)
	end)
	local points = self.room.enemy and Pair (self.entry, EncirclePoints (self.room, floor, #members, spacing), starts)
		or BreachPoints (self.room, floor, turn, starts, spacing)
	for i, place in pairs (places) do self.staging [place], self.breach [place] = stack [i], points [i] end
	return places
end

-- Where p lies round the room's middle, an angle; and how far angle a lies on from b, the short
-- way round (-pi to pi).
local function Bearing (room, p) return atan2 (p.y - room.center.y, p.x - room.center.x) end

local function Turn (a, b)
	local d = (a - b) % (2 * pi)
	return d > pi and d - 2 * pi or d
end

-- Stealth on the way to its stack: the entrances a member passes walking round the room from start
-- to goal the short way, leaving out those in skip (entrance -> true), and beside each, of the
-- ground the room does not see there (beside(entrance)), the spot nearest it on its near side,
-- where the member stops (pause), then the one on its far side, crossing the doorway's sight to it
-- (cross). A spot is spacing clear of every stack (stacks), and of the hops already given (taken,
-- which each it picks joins) where the ground leaves one, else shares the nearest.
-- -> hops in the order walked.
local function Clear (p, others, spacing)
	for _, other in ipairs (others) do
		if Geometry.Distance2D (p, other) < spacing then return false end
	end
	return true
end

local function Hops (room, start, goal, skip, beside, stacks, taken, spacing)
	local from = Bearing (room, start)
	local span = Turn (Bearing (room, goal), from)
	local way = span >= 0 and 1 or -1
	local passed = {}
	for _, e in ipairs (room.entrances) do
		local along = Turn (Bearing (room, e.pos), from) * way
		if not skip [e.pos] and along > 0 and along < abs (span) then passed [#passed + 1] = { along = along, pos = e.pos } end
	end
	sort (passed, function (a, b) return a.along < b.along end)
	local hops = {}
	for _, p in ipairs (passed) do
		local door = Bearing (room, p.pos)
		-- the nearest on each side, of those clear of the stacks and the hops given, else of the stacks
		local near, far
		for _, avoid in ipairs ({ taken, {} }) do
			for _, slot in ipairs (beside (p.pos)) do
				local side, d = Turn (Bearing (room, slot), door) * way, Geometry.Distance2D (slot, p.pos)
				if Clear (slot, stacks, spacing) and Clear (slot, avoid, spacing) then
					if not near and side < 0 or near and side < 0 and d < Geometry.Distance2D (near, p.pos) then near = slot end
					if not far and side > 0 or far and side > 0 and d < Geometry.Distance2D (far, p.pos) then far = slot end
				end
			end
			if near and far then break end
			near, far = nil, nil
		end
		if near and far then
			hops [#hops + 1] = { point = near, pause = true }
			hops [#hops + 1] = { point = far, cross = true }
			taken [#taken + 1], taken [#taken + 2] = near, far
		end
	end
	return hops
end

--- The hops the member given a place takes to its stack, round the room from door to door. Only an
--- assault with more than one entrance has them.
---@param place table The member's place, as `Places` gave it.
---@return table hops `{ point, pause, cross }`s in the order walked: a stop on a doorway's near side
--- (`pause`), then a run across its sight (`cross`). Empty where it passes no entrance.
function Order:HopsOf (place) return self.hops and self.hops [place] or {} end

--- Gives each member its place filling the room, and first its part going in: its staging place, its
--- assault point, and the decoy's part or the hops. Through one entrance, as `ThroughOne`. With more,
--- the member nearest the front is the decoy, hiding beside it and showing itself outside it, and the
--- rest split over the other entrances, each staged around its own out of the room's sight. Their
--- assault points encircle a known enemy, or else are the best by each entrance. Without `admitAt` it
--- raises an error, blamed on the caller.
---@param members table The members' positions, a list of points.
---@param spacing number How far apart the places are, in units.
---@param admit function|nil `admit (slot)`, where a body would stand for a slot in the room, or nil
--- where none can. Every slot is admitted where it is nil.
---@param admitAt function `admitAt (around)`, the map's word on ground around a point, for the ground
--- outside the room.
---@return table places Each member's place in the room by its index in `members`, a point.
function Breach:Places (members, spacing, admit, admitAt)
	if not admitAt then error ("an assault is placed around its entrance as well as in its room: admitAt", 2) end
	admit = admit or Anywhere
	self.size = #members
	self.staging, self.breach, self.decoys = {}, {}, {}
	local floor = Floor (self.room, spacing, admit)
	local front, others = Fronts (self.room)
	if not front or #members < 2 then return self:ThroughOne (members, spacing, floor, admitAt) end
	local decoy = Select.Lowest (members, function (m) return Geometry.Distance2D (m, front) end)
	local rest = {}
	for i, member in ipairs (members) do
		if member == decoy then decoy = i else rest [#rest + 1] = i end
	end
	local of = Split (members, rest, others)
	local starts, stack = {}, {}
	for e, entrance in ipairs (others) do
		local group, positions = {}, {}
		for _, m in ipairs (rest) do
			if of [m] == e then group [#group + 1], positions [#positions + 1] = m, members [m] end
		end
		for k, slot in pairs (Assign (entrance, StackAt (self.room, entrance, #group, spacing, admitAt), positions)) do
			stack [group [k]] = slot
		end
	end
	for _, m in ipairs (rest) do starts [m] = stack [m] or members [m] end
	local hide = StackAt (self.room, front, 1, spacing, admitAt) [1]
	local out = OutOf (self.room, front)
	local shown = { x = front.x + out.x * SHOW_OUT, y = front.y + out.y * SHOW_OUT, z = front.z }
	local show = admitAt ({ x = front.x + out.x * spacing, y = front.y + out.y * spacing, z = front.z }) (shown)
	starts [decoy] = hide or members [decoy]
	local places = Pair (self.entry, Farthest (floor, self.entry, #members, spacing), starts)
	local points = {}
	if self.room.enemy then
		local going, from = {}, {}
		for k, m in ipairs (rest) do going [k], from [k] = m, starts [m] end
		for k, point in pairs (Assign (self.room.enemy, EncirclePoints (self.room, floor, #rest, spacing), from)) do
			points [going [k]] = point
		end
	else
		for e, entrance in ipairs (others) do
			local group = {}
			for _, m in ipairs (rest) do
				if of [m] == e then group [#group + 1] = m end
			end
			sort (group, function (a, b) return Geometry.Distance2D (starts [a], entrance) < Geometry.Distance2D (starts [b], entrance) end)
			local by = setmetatable ({ entry = entrance }, { __index = self.room })
			for m, point in pairs (BreachPoints (by, floor, group, starts, spacing)) do points [m] = point end
		end
	end
	for i, place in pairs (places) do self.staging [place], self.breach [place] = stack [i], points [i] end
	-- the rest hop door to door round the room to their stacks, past any entrance but the front
	-- (their own too, where the stack lies past it); the ground hidden beside each found once
	local beside = {}
	local function Beside (entrance)
		if not beside [entrance] then
			local out = OutOf (self.room, entrance)
			beside [entrance] = Outside ({ entry = entrance, center = self.room.center, seen = self.room.seen }, spacing,
				admitAt ({ x = entrance.x + out.x * spacing, y = entrance.y + out.y * spacing, z = entrance.z }))
		end
		return beside [entrance]
	end
	-- each hop a spot of its member's own, clear of every stack and of the hops given before it
	local stacks, taken = {}, {}
	for _, m in ipairs (rest) do stacks [#stacks + 1] = stack [m] end
	if hide then stacks [#stacks + 1] = hide end
	self.hops = {}
	for _, m in ipairs (rest) do
		if places [m] and stack [m] then
			self.hops [places [m]] = Hops (self.room, members [m], stack [m], { [front] = true }, Beside, stacks, taken, spacing)
		end
	end
	if places [decoy] then self.staging [places [decoy]], self.breach [places [decoy]] = hide, nil end
	if places [decoy] then self.decoys [places [decoy]] = { show = show, hide = hide } end
	return places
end

--- Makes a muster order: the squad gathers in rings round a point.
---@param point table The point, `{ x, y, z }`.
---@return nextsoldier.behavior.group_identity.Order order The order, its mode `STATIONARY`.
function Muster (point)
	return NewOrder (Gather, { kind = "Muster", point = point })
end

--- Makes a fall back order: the squad stands in rows across the way from a threat, from a point away.
---@param point table The point it falls back to, `{ x, y, z }`.
---@param from table Where the threat is, a point.
---@return nextsoldier.behavior.group_identity.Order|nil order The order, or nil where the point is
--- on the threat, which leaves no way across
--- the ground to fall.
function FallBack (point, from)
	if point.x == from.x and point.y == from.y then return nil end
	return NewOrder (Withdraw, { kind = "FallBack", point = point, from = from })
end

--- Makes an assault order on a room. A room without `seen` or `score` raises an error, blamed on the
--- caller.
---@param room table The room, `{ center, lo, hi, entry, seen, score, enemy, entrances, exits, inside }`:
--- its middle and its block's corners; the doorway the squad comes in by; `seen (point)`, whether the
--- room's inside sees a point outside through its doorways; `score (point)`, what a point inside is
--- worth to fight from, higher being better; where an enemy is known in it, which the assault points
--- then encircle, or nil; its entrances, `{ pos, flow, enemyFlow }`s, the squad's flow and the
--- enemy's in by each, or nil for one; its ways out; and the nav area ids of its inside, which a
--- member staging walks round.
---@return nextsoldier.behavior.group_identity.Assault order The order.
function Assault (room)
	if not room.seen then error ("an assault stages out of its room's sight: the room's seen", 2) end
	if not room.score then error ("an assault goes in to the points best to fight from: the room's score", 2) end
	return NewOrder (Breach, { kind = "Assault", point = room.center, entry = room.entry, room = room, exits = room.exits })
end

--- Makes the legs' root, holding the action given.
---@param kinds table The soldier's binary's table, `nextsoldier.engine`, whose `NextLegs` makes the root.
---@param first? table The action the root holds first; `gib_behaviors.LegsWait` where it is left out.
---@return table root The root: `NextLegs`' config, marked for `nextbot2.engine.InsertGroup`.
function InitialAction (kinds, first)
	return kinds.NextLegs ({ initial = first or nextsoldier.behavior.gib_behaviors.LegsWait:New () })
end

--- Puts the legs on a body through NextBot2's engine, their root `InitialAction`'s. Where either
--- binary is not bound, the soldier goes without them.
---@param ent Entity The body.
---@param engine table|nil NextBot2's engine, `nextbot2.engine`.
---@param kinds table|nil The soldier's binary's table, `nextsoldier.engine`.
---@param me table What the legs' actions are told as `me`: the soldier, answering the legs' methods.
---@param first? table The action the root holds first, as `InitialAction` takes it.
---@return boolean given True where the legs were put on, false where a binary is missing.
function Give (ent, engine, kinds, me, first)
	if not (engine and engine.InsertGroup and kinds and kinds.NextLegs) then return false end
	engine.InsertGroup (ent, InitialAction (kinds, first), me)
	return true
end

--- Cohesion, as L4D2's `SurvivorTeamSituation` keeps it. A member is covered by the teammates within
--- `NEIGHBOR_RANGE` (in units) it has a clear line to, and one with no other member within that range
--- is an orphan. A member out of sight of every teammate for `WORRY_TIME` seconds regroups.
NEIGHBOR_RANGE, WORRY_TIME = 300, 3

--- How many teammates cover a member: those within `NEIGHBOR_RANGE` of it that it has a clear line to.
---@param at table Where the member stands, a point.
---@param teammates table The teammates, `{ at, visible }`s: where each stands, and whether the member
--- has a clear line to it.
---@return number count How many cover it.
function Coverage (at, teammates)
	local count = 0
	for _, teammate in ipairs (teammates) do
		if teammate.visible and Geometry.Distance (at, teammate.at) < NEIGHBOR_RANGE then count = count + 1 end
	end
	return count
end

--- The orphans of a squad: its members with no other member within `NEIGHBOR_RANGE`.
---@param members table The members, `{ who, at }`s: each one, and where it stands.
---@return table orphans The orphans, the same entries, a new list.
function Orphans (members)
	local orphans = {}
	for i, member in ipairs (members) do
		local alone = true
		for j, other in ipairs (members) do
			if i ~= j and Geometry.Distance (member.at, other.at) < NEIGHBOR_RANGE then
				alone = false
				break
			end
		end
		if alone then orphans [#orphans + 1] = member end
	end
	return orphans
end

--- The orphan a member owns: the one nearest it by travel that no other member is nearer to. One
--- member breaks off to cover an orphan, and the others stay.
---@param me any The member, a `who` of `members`, compared by identity.
---@param members table The members, `{ who, at }`s, each `who` whatever the caller names a member by.
---@param travel function `travel (from, to)`, the distance between two members by travel, or nil where
--- one cannot reach the other.
---@return any orphan The orphan's `who`, or nil for none.
function OwnedOrphan (me, members, travel)
	local owned, nearest = nil, huge
	for _, orphan in ipairs (Orphans (members)) do
		if orphan.who ~= me then
			local mine = travel (me, orphan.who)
			if mine and mine < nearest then
				local theirs = false
				for _, other in ipairs (members) do
					if other.who ~= me and other.who ~= orphan.who then
						local range = travel (other.who, orphan.who)
						if range and range < mine then
							theirs = true
							break
						end
					end
				end
				if not theirs then owned, nearest = orphan.who, mine end
			end
		end
	end
	return owned
end

--- Whether a member out of sight of every teammate for a while should regroup: past `WORRY_TIME`.
---@param seconds number How long it has been out of sight of every teammate.
---@return boolean regroup True where it should.
function OutOfTouch (seconds)
	return seconds > WORRY_TIME
end
