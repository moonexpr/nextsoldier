-- Acts: the names of the activities a body plays, by the scheme its model is animated in. A
-- body plays one of two: HL2MP's, a GMod player model's on ValveBiped, ACT_HL2MP_<MOVE>_<HOLD> by
-- the weapon's hold type; or TF2's, on a TF2 skeleton, ACT_MP_<MOVE>_<SLOT> by the weapon's
-- slot. A move is one scheme's own: neither has the other's.
--
-- Names only, never an activity: what asks looks a name up where it has the activities (GMod's
-- ACT_ globals, a model's own list), so this runs wherever Lua does.
--
-- A scheme, a move and a slot are closed vocabularies, and one not among them is refused by
-- name. An HL2MP hold type is not: any weapon may name its own, so one no model has an act for
-- is named as the rest are, and its asker falls to the plain hold's (Names).
local error, pairs, tostring, type = error, pairs, tostring, type
local sort, upper = table.sort, string.upper
module ("nextbot2.body.acts")

--- The scheme of a GMod player model, on ValveBiped: `ACT_HL2MP_<MOVE>_<HOLD>`.
HL2MP = "hl2mp"
--- The scheme of a TF2 model, on TF2's skeleton: `ACT_MP_<MOVE>_<SLOT>`.
TF2 = "tf2"

--- The hold type of empty hands, whose HL2MP acts are named with no hold (`ACT_HL2MP_RUN`).
PLAIN_HOLD = "normal"

--- The refusal every function here raises for a scheme, move, slot, prefix or hold it does not
--- know, at the start of its message, which names it.
UNKNOWN = "UnknownAct"

local PRIMARY, SECONDARY, MELEE = "PRIMARY", "SECONDARY", "MELEE"

-- An HL2MP hold type's name in an act, where it is not its own in upper case.
local HOLD_NAMES = { smg = "SMG1" }

-- HL2MP's moves, each with the hold its plain name borrows, or false where the plain name is the
-- move's own (ACT_HL2MP_RUN). A jump has no plain act: empty hands jump as a SLAM's holder, as
-- GMod's players do.
local HL2MP_MOVES =
{
	IDLE                 = false,
	WALK                 = false,
	RUN                  = false,
	IDLE_CROUCH          = false,
	WALK_CROUCH          = false,
	GESTURE_RANGE_ATTACK = false,
	GESTURE_RELOAD       = false,
	JUMP                 = "SLAM"
}

-- TF2's moves: a jump has an act a phase.
local TF2_MOVES =
{
	STAND      = true,
	RUN        = true,
	JUMP_START = true,
	JUMP_FLOAT = true,
	JUMP_LAND  = true
}

-- TF2's weapon slots.
local SLOTS = { [PRIMARY] = true, [SECONDARY] = true, [MELEE] = true }

-- A hold type's TF2 weapon slot; what is not here is held as a primary.
local HOLD_SLOTS =
{
	pistol   = SECONDARY,
	revolver = SECONDARY,
	duel     = SECONDARY,
	melee    = MELEE,
	melee2   = MELEE,
	knife    = MELEE,
	fist     = MELEE,
	grenade  = MELEE,
	slam     = MELEE
}

local SCHEMES =
{
	[HL2MP] = { prefix = "ACT_HL2MP_", moves = HL2MP_MOVES },
	[TF2]   = { prefix = "ACT_MP_", moves = TF2_MOVES }
}

-- A name's start up to what is held, to its scheme and move (ACT_HL2MP_RUN_).
local PREFIX_MOVES = {}
for scheme, entry in pairs (SCHEMES) do
	for move in pairs (entry.moves) do
		PREFIX_MOVES [entry.prefix .. move .. "_"] = { scheme = scheme, move = move }
	end
end

-- Refuses on behalf of an exported function, blamed on what called it: `depth` is how many
-- functions of this file stand between that caller and this one.
local function Refuse (depth, what, value)
	error (("%s: %s %s"):format (UNKNOWN, what, tostring (value)), depth + 2)
end

local function SortedKeys (set)
	local keys = {}
	for key in pairs (set) do keys [#keys + 1] = key end
	sort (keys)
	return keys
end

-- A scheme's entry and a move's start in it (ACT_HL2MP_RUN), or a refusal.
local function ParseMove (depth, scheme, move)
	local entry = SCHEMES [scheme]
	if not entry then Refuse (depth + 1, "no scheme", scheme) end
	if entry.moves [move] == nil then Refuse (depth + 1, "the " .. scheme .. " scheme has no move", move) end
	return entry, entry.prefix .. move
end

-- What is held as an act names it: a hold type's name in HL2MP, a slot in TF2.
local function ParseHeld (depth, scheme, held)
	if scheme == TF2 then
		if not SLOTS [held] then Refuse (depth + 1, "no weapon slot", held) end
		return held
	end
	if type (held) ~= "string" then Refuse (depth + 1, "no hold type", held) end
	return HOLD_NAMES [held] or upper (held)
end

-- A move's plain name in HL2MP: its own, or the borrowed hold's.
local function PlainOf (entry, start, move)
	local borrowed = entry.moves [move]
	if borrowed then return start .. "_" .. borrowed end
	return start
end

--- A scheme's moves, sorted.
---@param scheme string `HL2MP` or `TF2`.
---@return string[] moves Their names, as `Name` takes them.
function Moves (scheme)
	local entry = SCHEMES [scheme]
	if not entry then Refuse (1, "no scheme", scheme) end
	return SortedKeys (entry.moves)
end

--- TF2's weapon slots, sorted.
---@return string[] slots Their names, as `Name` takes them for `TF2`.
function Slots ()
	return SortedKeys (SLOTS)
end

--- The TF2 weapon slot a hold type is held in: `"SECONDARY"` for a pistol's, `"MELEE"` for a
--- knife's, and `"PRIMARY"` for one named nowhere here.
---@param hold string A weapon's hold type.
---@return string slot The slot.
function SlotOf (hold)
	if type (hold) ~= "string" then Refuse (1, "no hold type", hold) end
	return HOLD_SLOTS [hold] or PRIMARY
end

--- The name of a move's activity holding something: `ACT_HL2MP_RUN_AR2` for `HL2MP`, `"RUN"` and
--- the hold type `"ar2"`, `ACT_MP_RUN_PRIMARY` for `TF2`, `"RUN"` and the slot `"PRIMARY"`. An
--- HL2MP hold type no model has an activity for is named all the same; whether a model has the
--- activity is its asker's to find.
---@param scheme string `HL2MP` or `TF2`.
---@param move string One of the scheme's `Moves`.
---@param held string A hold type for `HL2MP`, one of `Slots` for `TF2`.
---@return string name The activity's name.
function Name (scheme, move, held)
	local _, start = ParseMove (1, scheme, move)
	return start .. "_" .. ParseHeld (1, scheme, held)
end

--- The name of a move's activity with empty hands, in `HL2MP`: `ACT_HL2MP_RUN` for `"RUN"`, and
--- for a jump, which has none of its own, a SLAM holder's (`ACT_HL2MP_JUMP_SLAM`). Refused for
--- `TF2`, whose activities with no slot are not named by its moves.
---@param scheme string `HL2MP`.
---@param move string One of the scheme's `Moves`.
---@return string name The activity's name.
function PlainName (scheme, move)
	local entry, start = ParseMove (1, scheme, move)
	if scheme == TF2 then Refuse (1, "the " .. scheme .. " scheme has no plain act for", move) end
	return PlainOf (entry, start, move)
end

--- The names to try for a move holding something, best first. `HL2MP`: the hold type's, then the
--- plain hold's; for `PLAIN_HOLD`, the plain hold's alone. `TF2`: the slot's, then a primary's.
---@param scheme string `HL2MP` or `TF2`.
---@param move string One of the scheme's `Moves`.
---@param held string A hold type for `HL2MP`, one of `Slots` for `TF2`.
---@return string[] names The activities' names, a new list.
function Names (scheme, move, held)
	local entry, start = ParseMove (1, scheme, move)
	local suffix = ParseHeld (1, scheme, held)
	if scheme == TF2 then
		if suffix == PRIMARY then return { start .. "_" .. suffix } end
		return { start .. "_" .. suffix, start .. "_" .. PRIMARY }
	end
	local plain = PlainOf (entry, start, move)
	if held == PLAIN_HOLD then return { plain } end
	return { start .. "_" .. suffix, plain }
end

--- Reads a name's start up to what is held, ending in `_`, as its scheme and move:
--- `"ACT_HL2MP_RUN_"` is `HL2MP` and `"RUN"`.
---@param prefix string The start of a name.
---@return string scheme `HL2MP` or `TF2`.
---@return string move One of the scheme's `Moves`.
function ParsePrefix (prefix)
	local parsed = PREFIX_MOVES [prefix]
	if not parsed then Refuse (1, "no move is named", prefix) end
	return parsed.scheme, parsed.move
end
