-- The map as a walker meets it, what GMod's nav mesh does not tell: its parts
-- doors and portal; here, which clips it stands on and where a
-- solid brush stands in the mesh.
local abs, ipairs = math.abs, ipairs
module ("nextbot2.world")

--- The clips an actor stands on: a player's (`MASK_PLAYERSOLID`) on a map made for players, an NPC's
--- (`MASK_NPCSOLID`) on any other.
-- Which clip brushes the AI war's soldiers stand on. Maps made for players
-- (TF2's, CS:S's) close gaps and drops with player clips (CONTENTS_PLAYERCLIP)
-- that NPC movement (MASK_NPCSOLID) passes through: arena_well's gap round
-- its point, pl_goldrush's second stage. The soldiers stand in for players
-- there, so they take the player's clips (CLIP_PLAYER: MASK_PLAYERSOLID); on
-- any other map, made for NPCs, the NPC's (CLIP_NPC: MASK_NPCSOLID). A map is
-- a players' map by its entities.
CLIP_PLAYER, CLIP_NPC = "player", "npc"

local PLAYER_MAP_CLASSES =
{
	tf_gamerules = true,
	info_player_teamspawn = true, -- TF2's team spawns
	info_player_terrorist = true, -- CS:S's
	info_player_counterterrorist = true
}

--- The clips an actor stands on, on a map holding entities of these classes. A map with TF2's gamerules,
--- or with TF2's or CS:S's team spawns, was made for players; any other was made for NPCs.
---@param classes table The class names of the map's entities, a list.
---@return string clip `CLIP_PLAYER` or `CLIP_NPC`.
function ClipFor (classes)
	for _, class in ipairs (classes) do
		if PLAYER_MAP_CLASSES [class] then return CLIP_PLAYER end
	end
	return CLIP_NPC
end

local STEP_HEIGHT = 18 -- StepHeight
local CROUCH_HEIGHT = 30 -- the sweep's top, as in TF2
local LEVEL_TOLERANCE = 1 -- corners this close in height are level

--- The hull sweep that tests whether a solid `func_brush` stands in a nav area, as TF2's
--- `TestAndBlockOverlappingAreas` sweeps it. The hull is swept across the area from step height to
--- crouch height along the area's slope, from its high end to its low end; an area the sweep hits the
--- brush in is blocked to everyone.
---@param nw table The area's corner of lowest x and y, `{ x, y, z }`.
---@param ne table Its corner of highest x and lowest y.
---@param se table Its corner of highest x and y.
---@param sw table Its corner of lowest x and highest y.
---@param sizeX number The area's extent along x.
---@param sizeY number The area's extent along y.
---@return table from The corner the sweep starts at.
---@return table to The corner it ends at.
---@return table mins The hull's lower corner, an offset from the swept point.
---@return table maxs The hull's upper corner, an offset from the swept point.
-- TF2's TestAndBlockOverlappingAreas (tf_nav_mesh.cpp), which GMod's nav mesh lacks, so routes
-- led into brushes solid in places the mesh was generated through (a wall toggled on by map logic,
-- a barrier).
function BrushSweep (nw, ne, se, sw, sizeX, sizeY)
	local from, to, maxs
	if abs (nw.z - ne.z) < LEVEL_TOLERANCE then
		-- level along x, perhaps sloping along y: a hull as wide as the area, swept south
		from, to, maxs = nw, sw, { x = sizeX, y = 0, z = CROUCH_HEIGHT }
	elseif abs (nw.z - sw.z) < LEVEL_TOLERANCE then
		-- level along y, perhaps sloping along x: swept east
		from, to, maxs = nw, ne, { x = 0, y = sizeY, z = CROUCH_HEIGHT }
	else
		-- sloping both ways: a thin hull along the diagonal
		from, to, maxs = nw, se, { x = 1, y = 1, z = CROUCH_HEIGHT }
	end
	-- from high to low, so the hull does not start inside the floor
	if from.z < to.z then from, to = to, from end
	return from, to, { x = 0, y = 0, z = STEP_HEIGHT }, maxs
end
