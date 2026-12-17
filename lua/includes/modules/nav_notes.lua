-- nav_notes: ephemeral nav annotations (docs/nav-annotations-plan.md), a global library as
-- action_registry is: what Lua drops on the nav mesh to guide NextBot2's bots, held by the map's
-- info_annotator as a gamerules proxy holds its rules. Each covers the nav areas within its
-- radius, found once as it is dropped, binds the
-- bots its filter names (every bot when it names none), and lasts its life or until removed:
--   no_pass      its areas closed (Source's func_nav_blocker)
--   avoid_pass   a step into them costs factor times its own (func_nav_avoid)
--   prefer_pass  divided by factor (func_nav_prefer)
--   must_pass    a route goes through it (TF2's func_nav_prerequisite), told as a waypoint
-- What binds one bot is one told, { version, closed, factors, must, parts, component }, shared
-- by bots alike (an audience: class, team, player or not) until an annotation changes. Pure:
-- the clock is the caller's, and the areas come through the areasNear port.
-- The props' parts (docs/navgenplus-obstacles-plan.md §3) its host judges are told every bot,
-- disabled or not (facts of the floor, not guidance): SetParts (parts, component), parts as
-- graph.meshsearch's told.parts, plain data, component (id, pos) -> the component a position
-- in the judged area id takes (the host's to say: WetSands' the one under it, else the nearest),
-- nil where the area has none (wholly covered). A told is not plain data: its component is a
-- function, kept in Lua; only its parts cross to the native cost. Parted (told, start,
-- startPos, goal, goalPos) -> what a compute's path cost takes of them (its spec's parts,
-- start, from, goal, to, refused), nil with none told.
local error, ipairs, pairs, setmetatable, tostring, type = error, ipairs, pairs, setmetatable, tostring, type
local ANY = graph.meshsearch.ANY
local table_remove, table_sort = table.remove, table.sort
module ("nav_notes")

KINDS = { no_pass = true, avoid_pass = true, prefer_pass = true, must_pass = true }
FILTER_KEYS = { classes = true, entities = true, players = true, teams = true }

-- a drop's factor when it gives none and the annotator says none (the lanes' LANE_PENALTY)
AVOID_FACTOR, PREFER_FACTOR = 8, 8

-- how far round a point FindAt looks when it is told no radius
FIND_RADIUS = 32

local FACTORED = { avoid_pass = true, prefer_pass = true }

local Set = {}
Set.__index = Set

local Note = {}
Note.__index = Note

-- The notes FindAt found, iterated with for note in found do.
local Found = {}
Found.__index = Found

-- A refusal of a drop that is not one: the caller's mistake, blamed on its line.
local function Refuse (why) error ("an annotation " .. why, 3) end

-- A set of nav ids or names from a filter's list.
local function Lookup (list, what)
	if list == nil then return nil end
	if type (list) ~= "table" then Refuse ("filter's " .. what .. " is not a list") end
	local set = {}
	for _, value in ipairs (list) do set [value] = true end
	return set
end

-- The filter, parsed once: nil binds every bot.
local function ParseFilter (filter)
	if filter == nil then return nil end
	if type (filter) ~= "table" then Refuse ("filter is not a table") end
	for key in pairs (filter) do
		if not FILTER_KEYS [key] then Refuse ("filter has no key " .. tostring (key)) end
	end
	local parsed =
	{
		classes  = Lookup (filter.classes, "classes"),
		entities = Lookup (filter.entities, "entities"),
		players  = filter.players == true,
		teams    = Lookup (filter.teams, "teams")
	}
	if not (parsed.classes or parsed.entities or parsed.players or parsed.teams) then return nil end
	return parsed
end

-- Whether a filter binds who ({ class, ent, player, team }); entities apart (Binds below).
local function BindsAudience (filter, who)
	if filter == nil then return true end
	return (filter.classes ~= nil and filter.classes [who.class] == true)
		or (filter.players and who.player == true)
		or (filter.teams ~= nil and filter.teams [who.team] == true)
end

local function Binds (filter, who)
	return BindsAudience (filter, who) or (filter ~= nil and filter.entities ~= nil and filter.entities [who.ent] == true)
end

local function Same (audience) return audience end

-- New{ areasNear(pos, radius) -> area ids, audienceOf(bot) -> { class, ent, player, team }?,
-- defaults{ avoid, prefer } } -> an empty set, enabled. audienceOf reads what Filter is handed
-- (an entity, where the annotator reads one); with none, Filter is handed an audience.
function New (ports)
	local defaults = ports.defaults or {}
	return setmetatable (
		{
			areasNear  = ports.areasNear,
			audienceOf = ports.audienceOf or Same,
			avoid      = defaults.avoid or AVOID_FACTOR,
			prefer     = defaults.prefer or PREFER_FACTOR,
			notes      = {},
			version    = 0,
			enabled    = true,
			told       = {},
			named      = {}
		},
		Set
	)
end

function Set:Changed ()
	self.version = self.version + 1
	self.told = {}
end

-- Drop(spec, now) -> the annotation, or refused: spec { kind, pos, radius, life?, factor?,
-- filter?, name?, reason?, areas? (given: not found by radius) }.
function Set:Drop (spec, now)
	if type (spec) ~= "table" then Refuse ("is a table") end
	local kind = spec.kind
	if not KINDS [kind] then Refuse ("kind is no_pass, avoid_pass, prefer_pass or must_pass, not " .. tostring (kind)) end
	if spec.pos == nil then Refuse ("needs a pos") end
	if type (spec.radius) ~= "number" or spec.radius <= 0 then Refuse ("radius is a number above 0") end
	if spec.life ~= nil and (type (spec.life) ~= "number" or spec.life <= 0) then
		Refuse ("life is a number of seconds above 0, or none")
	end
	local factor = spec.factor
	if factor ~= nil then
		if not FACTORED [kind] then Refuse ("factor is avoid_pass's and prefer_pass's alone") end
		if type (factor) ~= "number" or factor <= 1 then Refuse ("factor is a number above 1") end
	elseif FACTORED [kind] then
		factor = kind == "avoid_pass" and self.avoid or self.prefer
	end
	if spec.areas ~= nil and type (spec.areas) ~= "table" then Refuse ("areas are a list of nav area ids, or none") end
	local filter = ParseFilter (spec.filter)
	local note = setmetatable (
		{
			set     = self,
			kind    = kind,
			pos     = spec.pos,
			radius  = spec.radius,
			factor  = factor,
			filter  = filter,
			name    = spec.name,
			reason  = spec.reason,
			expires = spec.life and now + spec.life or nil,
			-- a brush's are given (func_nav_prerequisite's); else those within its radius
			areas = spec.areas or self.areasNear (spec.pos, spec.radius)
		},
		Note
	)
	self.notes [#self.notes + 1] = note
	self:Changed ()
	return note
end

-- Removes the annotation (once: again is nothing).
function Set:Remove (note)
	for i, held in ipairs (self.notes) do
		if held == note then
			table_remove (self.notes, i)
			self:Changed ()
			return true
		end
	end
	return false
end

function Note:Remove () return self.set:Remove (self) end

-- Removes every annotation named name; how many.
function Set:RemoveByName (name)
	local kept, removed = {}, 0
	for _, note in ipairs (self.notes) do
		if note.name == name then removed = removed + 1 else kept [#kept + 1] = note end
	end
	if removed > 0 then
		self.notes = kept
		self:Changed ()
	end
	return removed
end

function Set:RemoveAll ()
	if #self.notes == 0 then return end
	self.notes = {}
	self:Changed ()
end

-- The annotations whose life ended by now, removed; each once.
function Set:Expire (now)
	local kept, expired = {}, {}
	for _, note in ipairs (self.notes) do
		if note.expires ~= nil and now >= note.expires then expired [#expired + 1] = note else kept [#kept + 1] = note end
	end
	if #expired > 0 then
		self.notes = kept
		self:Changed ()
	end
	return expired
end

-- A disabled set binds no bot.
function Set:SetEnabled (enabled)
	if self.enabled == enabled then return end
	self.enabled = enabled
	self:Changed ()
end

local function NewFound (set, notes)
	local place = {}
	for i, note in ipairs (notes) do place [note] = i end
	return setmetatable ({ set = set, notes = notes, place = place }, Found)
end

-- FindAt(origin[, radius]) -> the notes whose sphere (pos, radius) comes within radius
-- (FIND_RADIUS) of origin, measured in three dimensions, touching included, nearest centre first
-- and in drop order at one distance: every note held, bound or not, as found notes to iterate
-- (for note in found do) and filter (Filter, Where). A scan of the notes: a map holds tens.
function Set:FindAt (origin, radius)
	radius = radius or FIND_RADIUS
	local found, distances, order = {}, {}, {}
	for _, note in ipairs (self.notes) do
		local dx, dy, dz = note.pos.x - origin.x, (note.pos.y or 0) - (origin.y or 0), (note.pos.z or 0) - (origin.z or 0)
		local squared, reach = dx * dx + dy * dy + dz * dz, note.radius + radius
		if squared <= reach * reach then
			found [#found + 1] = note
			distances [note], order [note] = squared, #found
		end
	end
	table_sort (found, function (a, b)
		if distances [a] ~= distances [b] then return distances [a] < distances [b] end
		return order [a] < order [b]
	end)
	return NewFound (self, found)
end

-- The next note after previous, the first after nil: the generic for's own control value, so a
-- loop starts again from the first and a loop inside another over the same notes keeps apart.
function Found:__call (_, previous)
	if previous == nil then return self.notes [1] end
	return self.notes [self.place [previous] + 1]
end

-- Where(keep) -> those keep(note) keeps, in order.
function Found:Where (keep)
	local kept = {}
	for _, note in ipairs (self.notes) do
		if keep (note) then kept [#kept + 1] = note end
	end
	return NewFound (self.set, kept)
end

-- Filter(audience) -> those binding audience ({ class, ent, player, team }, or what the set's
-- audienceOf reads); none where the set is disabled, which binds no bot.
function Found:Filter (audience)
	if not self.set.enabled then return NewFound (self.set, {}) end
	local who = self.set.audienceOf (audience)
	return self:Where (function (note) return Binds (note.filter, who) end)
end

function Found:Count () return #self.notes end

-- List() -> the notes found, a fresh list.
function Found:List ()
	local list = {}
	for i, note in ipairs (self.notes) do list [i] = note end
	return list
end

--- Tells every bot from now on the props' parts its host judges, enabled or not: they are facts
--- of the floor, not guidance. `nil, nil` clears them.
---@param parts table? Area id to `{ links = { [Link] = { component, ... } } }`, as `graph.meshsearch`'s `told.parts`.
---@param component function? `component (id, pos)`: the component a position in judged area `id` takes, or nil where the area has none.
---@return nil
function Set:SetParts (parts, component)
	if parts ~= nil and type (parts) ~= "table" then Refuse ("set's parts are a table, or none") end
	if parts ~= nil and type (component) ~= "function" then
		Refuse ("set's parts come with a component (id, pos) to resolve a compute's ends by")
	end
	self.parts, self.component = parts, parts and component or nil
	self:Changed ()
end

--- What a compute's path cost takes of a told's parts: its start's and goal's areas, their
--- components (`graph.meshsearch.ANY` where the area is not judged or the position has none), and
--- a `refused` table of its own for the check on its route.
---@param told table A told, as `BriefBot` gives it.
---@param start number? The start's area id.
---@param startPos Vector Where the compute starts.
---@param goal number? The goal's area id.
---@param goalPos Vector Where the compute goes.
---@return table? parted `{ parts, start, from, goal, to, refused }`, or nil where the told has no parts.
function Parted (told, start, startPos, goal, goalPos)
	local parts = told.parts
	if parts == nil then return nil end
	local function At (id, pos)
		if id == nil or parts [id] == nil then return ANY end
		return told.component (id, pos) or ANY
	end
	return
	{
		parts   = parts,
		start   = start,
		from    = At (start, startPos),
		goal    = goal,
		to      = At (goal, goalPos),
		refused = {}
	}
end

function Set:Count () return #self.notes end
function Set:Version () return self.version end
function Set:Notes () return self.notes end

-- The told of the annotations in notes that bind (bind(filter) true), and the set's parts.
local function Tell (set, notes, bind)
	local told =
	{
		version   = set.version,
		closed    = {},
		factors   = {},
		must      = {},
		parts     = set.parts,
		component = set.component
	}
	for _, note in ipairs (notes) do
		if bind (note.filter) then
			if note.kind == "must_pass" then
				told.must [#told.must + 1] = note
			else
				for _, area in ipairs (note.areas) do
					if note.kind == "no_pass" then
						told.closed [area] = true
					else
						local factor = note.kind == "avoid_pass" and note.factor or 1 / note.factor
						told.factors [area] = (told.factors [area] or 1) * factor
					end
				end
			end
		end
	end
	for area in pairs (told.closed) do told.factors [area] = nil end
	return told
end

-- What binds who ({ class, ent, player, team }), as one told. Bots alike share a told until an
-- annotation changes; a bot an entity filter names is told apart.
function Set:BriefBot (who)
	if not self.enabled then return Tell (self, {}, nil) end
	for _, note in ipairs (self.notes) do
		if note.filter ~= nil and note.filter.entities ~= nil and note.filter.entities [who.ent] then
			return Tell (self, self.notes, function (filter) return Binds (filter, who) end)
		end
	end
	local key = tostring (who.class) .. "|" .. tostring (who.team) .. "|" .. tostring (who.player == true)
	local told = self.told [key]
	if told == nil then
		told = Tell (self, self.notes, function (filter) return BindsAudience (filter, who) end)
		self.told [key] = told
	end
	return told
end
