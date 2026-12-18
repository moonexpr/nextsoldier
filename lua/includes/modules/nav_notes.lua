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
-- function, kept in Lua; only its parts cross to the native cost.
local error, ipairs, pairs, setmetatable, tostring, type = error, ipairs, pairs, setmetatable, tostring, type
local ANY = graph.meshsearch.ANY
local table_remove, table_sort = table.remove, table.sort
module ("nav_notes")

--- The kinds of annotation, a set: `no_pass`, `avoid_pass`, `prefer_pass` and `must_pass`.
---@type table
KINDS = { no_pass = true, avoid_pass = true, prefer_pass = true, must_pass = true }
--- The keys a filter may have, a set: `classes`, `entities`, `players` and `teams`.
---@type table
FILTER_KEYS = { classes = true, entities = true, players = true, teams = true }

-- The lanes' LANE_PENALTY.
--- The factor of an `avoid_pass` and of a `prefer_pass` that gives none, where the annotator sets none.
AVOID_FACTOR, PREFER_FACTOR = 8, 8

--- How far round a point `FindAt` looks when it is given no radius, in units.
FIND_RADIUS = 32

local FACTORED = { avoid_pass = true, prefer_pass = true }

--- A set of annotations, the map's held by its `info_annotator`. Each annotation covers the nav areas
--- found within its radius as it is dropped, binds the bots its filter names, and lasts for its life
--- or until it is removed. The clock is the caller's.
---@class nav_notes.Set
local Set = {}
Set.__index = Set

--- An annotation, as the set's `Drop` made it: its `kind`, `pos`, `radius`, `factor`, `filter`,
--- `name`, `reason`, `expires` and the `areas` it covers.
---@class nav_notes.Note
local Note = {}
Note.__index = Note

--- The annotations `FindAt` found, in order: iterated with `for note in found do`. A loop starts again
--- from the first, and loops over the same found notes nest. Each filter returns new found notes and
--- leaves these whole, so filters chain.
---@class nav_notes.Found
local Found = {}
Found.__index = Found

-- A refusal of a drop that is not one: the caller's mistake, blamed on its line where Drop refuses it
-- itself, and on a line here where a filter's parse refuses it.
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

--- Makes an empty set of annotations, enabled.
---@param ports table `{ areasNear, audienceOf, defaults }`: `areasNear (pos, radius)` returns the ids of
--- the nav areas within a radius; `audienceOf (value)` reads what `Filter` is handed as an audience,
--- `{ class, ent, player, team }`, and with none `Filter` is handed an audience; `defaults` is
--- `{ avoid, prefer }`, the factors a drop gives none of, `AVOID_FACTOR` and `PREFER_FACTOR` where
--- it is nil.
---@return nav_notes.Set set The set.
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

--- Marks the set changed: its version rises, and the tolds kept for its bots are dropped. Every
--- method that changes the set calls it.
---@return nil
function Set:Changed ()
	self.version = self.version + 1
	self.told = {}
end

--- Drops an annotation. A spec that is not one is refused with an error naming what is wrong. Its
--- error is blamed on the caller's line, but a filter's is blamed on a line of nav_notes.
---@param spec table `{ kind, pos, radius, life?, factor?, filter?, name?, reason?, areas? }`: `kind` one
--- of `KINDS`; `pos` required, its centre; `radius` above 0; `life` in seconds above 0, lasting
--- until removed where it is nil; `factor` above 1, an `avoid_pass`'s or a
--- `prefer_pass`'s alone; `filter` a table of `FILTER_KEYS`, binding every bot where it is nil;
--- `areas` the nav area ids it covers, given in place of those found within its radius.
---@param now number The time, in seconds, its life is counted from.
---@return nav_notes.Note note The annotation.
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

--- Removes an annotation. Removing it again does nothing.
---@param note nav_notes.Note The annotation.
---@return boolean removed True where the set held it.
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

--- Removes the annotation from its set. Removing it again does nothing.
---@return boolean removed True where its set still held it.
function Note:Remove () return self.set:Remove (self) end

--- Removes every annotation of a name.
---@param name string The name the annotations were dropped with.
---@return number removed How many it removed.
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

--- Removes every annotation.
---@return nil
function Set:RemoveAll ()
	if #self.notes == 0 then return end
	self.notes = {}
	self:Changed ()
end

--- Removes the annotations whose life is over. Each is removed once.
---@param now number The time, in seconds.
---@return table expired The annotations removed, a list.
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

--- Turns the whole set on or off. A disabled set binds no bot, though the props' parts are still told.
---@param enabled boolean True to turn it on.
---@return nil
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

-- A scan of the notes: a map holds tens.
--- The annotations whose sphere (`pos`, `radius`) comes within a radius of a point, measured in three
--- dimensions, touching included. They come nearest centre first, and in drop order at one distance.
---@param origin Vector The point.
---@param radius number? How far round the point to look, `FIND_RADIUS` where it is nil.
---@return nav_notes.Found found Every annotation held there, bound or not.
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

--- The annotations a test keeps, in order.
---@param keep function `keep (note)`, true for an annotation to keep.
---@return nav_notes.Found found Those kept.
function Found:Where (keep)
	local kept = {}
	for _, note in ipairs (self.notes) do
		if keep (note) then kept [#kept + 1] = note end
	end
	return NewFound (self.set, kept)
end

--- The annotations that bind an audience, in order. A disabled set binds no bot, so none are kept.
---@param audience table|Entity An audience, `{ class, ent, player, team }`, or what the set's `audienceOf`
--- reads as one: a bot, on the map's annotator.
---@return nav_notes.Found found Those that bind it.
function Found:Filter (audience)
	if not self.set.enabled then return NewFound (self.set, {}) end
	local who = self.set.audienceOf (audience)
	return self:Where (function (note) return Binds (note.filter, who) end)
end

--- How many annotations were found.
---@return number count Their count.
function Found:Count () return #self.notes end

--- The annotations found, as a list.
---@return table notes A new list.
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

--- How many annotations the set holds.
---@return number count Their count.
function Set:Count () return #self.notes end
--- A number that rises whenever the set changes.
---@return number version The set's version.
function Set:Version () return self.version end
--- The annotations the set holds, in drop order.
---@return table notes The set's own list, which the caller must not change.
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

--- What binds an audience, as one told: `{ version, closed, factors, must, parts, component }`. Bots
--- alike share a told until an annotation changes, and a bot an entity filter names is told apart.
---@param who table The audience, `{ class, ent, player, team }`.
---@return table told The areas it may not enter (`closed`), each area's factor (`factors`), the
--- `must_pass` annotations it goes through (`must`), and the props' parts.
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
