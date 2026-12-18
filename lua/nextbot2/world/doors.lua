-- Which doors close the nav mesh, which GMod's nav mesh does not know:
-- a door shut and locked (map logic locks a door a capture closes for
-- good) blocks every route through the areas it overlaps, and so, as in
-- TF2's own rule (CTFNavMesh::ComputeBlockedAreas), does a shut door that
-- nothing a soldier does opens: no trigger opens it and its spawnflags open
-- it to neither touch nor use (TouchOpens), so only the map's logic will
-- (cp_steel's point_a_brushdoor, at BLU's spawn exit). Any other door is
-- left to open as a soldier reaches it; TF2 also walls a team's spawn door
-- to the other team, which shut soldiers in their own spawn. A shut door no
-- trigger opens (a setup gate) also bounds the ground the attackers wander
-- in setup.
-- A door that is a floor (IsFloor: flat and wide, cp_steel's bridges) is
-- the other way round: closed is laid out, and open (drawn back) it blocks
-- everyone from its span, the areas where it lies closed.
local band, ipairs, lower, min, pairs, sub = bit.band, ipairs, string.lower, math.min, pairs, string.sub
module ("nextbot2.world.doors")

--- A door's toggle state, as `CBaseToggle` keeps it in `m_toggle_state`.
TS_AT_TOP, TS_AT_BOTTOM, TS_GOING_UP, TS_GOING_DOWN = 0, 1, 2, 3

--- The value `BlockedTeam` returns for a door that blocks every team.
ANY = "any"

--- A door no thicker than `FLOOR_THICKNESS` and at least `FLOOR_WIDTH` wide both ways is a floor.
FLOOR_THICKNESS, FLOOR_WIDTH = 16, 48

--- Whether a door's brush is a floor, flat and wide enough to walk on.
---@param size table The brush's extents, as `{ x, y, z }`.
---@return boolean floor True for a floor.
function IsFloor (size)
	return size.z <= FLOOR_THICKNESS and min (size.x, size.y) >= FLOOR_WIDTH
end

--- The spawnflags of `func_door` that decide who opens it: "Use Opens", "NPCs Can't" and "Touch Opens".
SF_USE_OPENS, SF_NO_NPCS, SF_TOUCH_OPENS = 256, 512, 1024

--- Whether an actor opens the door by touching or using it: its spawnflags open it to touch or to use,
--- and do not bar NPCs.
---@param spawnflags number The door's spawnflags.
---@return boolean opens True where an actor opens it.
function TouchOpens (spawnflags)
	return band (spawnflags, SF_USE_OPENS + SF_TOUCH_OPENS) ~= 0 and band (spawnflags, SF_NO_NPCS) == 0
end

--- Whether a toggle state is shut or shutting (`TS_AT_BOTTOM` or `TS_GOING_DOWN`). A brush with no
--- toggle state is not shut.
---@param toggleState? number The door's toggle state, or nil for a brush with none.
---@return boolean closed True where the door is shut or shutting.
function IsClosed (toggleState)
	return toggleState == TS_AT_BOTTOM or toggleState == TS_GOING_DOWN
end

--- Whether routes still go round a door that held an actor up while it was shut. They do until the door
--- is seen open; a door with no toggle state stays as it was found.
---@param toggleState? number The door's toggle state, or nil for a door with none (a prop door).
---@return boolean shut True where routes still go round it.
function StaysShut (toggleState)
	return toggleState == nil or IsClosed (toggleState)
end

--- The team a door blocks routes for. A floor blocks everyone while it is open; any other door blocks
--- everyone while it is shut and locked, or shut with no trigger and no touch or use to open it.
---@param door table The door, as `{ floor, closed, locked, touchOpens, controlled, owner }`: whether
--- it is a floor, shut, locked and opened by touch or use (`TouchOpens`), whether an enabled trigger
--- overlaps it, and the team its trigger's filter admits, or nil.
---@return string|nil team `ANY` where it blocks everyone, or nil where it blocks no one.
function BlockedTeam (door)
	if door.floor then return not door.closed and ANY or nil end
	if door.closed and door.locked then return ANY end
	if door.closed and not door.controlled and not door.touchOpens then return ANY end
	return nil
end

--- Whether the door walls in the ground the attackers wander during setup: it is shut, and no trigger
--- opens it.
---@param door table The door, as `BlockedTeam` takes it.
---@return boolean wall True where it walls the ground in.
function IsWall (door)
	return door.closed and not door.controlled
end

--- Whether the teams an area's doors block include a team.
---@param blockedTeams table|nil The teams the area's doors block, a list, or nil for none.
---@param team number|string The team asked about.
---@return boolean blocked True where the list holds `ANY` or the team.
function Blocks (blockedTeams, team)
	if not blockedTeams then return false end
	for i = 1, #blockedTeams do
		local blocked = blockedTeams [i]
		if blocked == ANY or blocked == team then return true end
	end
	return false
end

-- Whether two lists of blocked teams close an area to the same teams, in
-- any order; nil and an empty list both close it to no one.
local function SameTeams (a, b)
	a, b = a or {}, b or {}
	for i = 1, #a do
		local found = false
		for j = 1, #b do
			if b [j] == a [i] then found = true end
		end
		if not found then return false end
	end
	for j = 1, #b do
		local found = false
		for i = 1, #a do
			if a [i] == b [j] then found = true end
		end
		if not found then return false end
	end
	return true
end

--- The nav areas whose blocking differs between two maps of blocked areas. Two lists of the same
--- teams in another order are alike, and so are nil and an empty list.
---@param before table The teams each area's doors blocked, by area id.
---@param after table The teams each area's doors block now, by area id.
---@return table changed The ids of the areas that differ, each mapped to true.
function Changed (before, after)
	local changed = {}
	for id, teams in pairs (before) do
		if not SameTeams (teams, after [id]) then changed [id] = true end
	end
	for id, teams in pairs (after) do
		if before [id] == nil and not SameTeams (nil, teams) then changed [id] = true end
	end
	return changed
end

-- The inputs that open a door.
local OPENING =
{
	open = true,
	toggle = true,
	unlock = true
}

-- Outputs are read as WS.ParseOutput gives them ({ name, target, input }).
-- Whether an output's target names the door: the same name, or a prefix of
-- it ending in "*" (Source's wildcard: blue_spawn_door_1* is 1a and 1b).
local function Names (target, name)
	if sub (target, -1) == "*" then
		local prefix = sub (target, 1, -2)
		return sub (name, 1, #prefix) == prefix
	end
	return target == name
end

--- Whether a trigger's outputs open the door with this name: one of them sends it `Open`, `Toggle` or
--- `Unlock`. A target names the door by its name or by a prefix ending in Source's wildcard, `*`.
---@param outputs table The trigger's outputs, a list of `{ target, input }`.
---@param doorName string The door's name; an unnamed door, the empty string, is opened by no output.
---@return boolean opens True where an output opens the door.
function Opens (outputs, doorName)
	if doorName == "" then return false end
	local name = lower (doorName)
	for _, output in ipairs (outputs) do
		if Names (lower (output.target), name) and OPENING [lower (output.input)] then return true end
	end
	return false
end
