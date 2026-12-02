-- func_simpleladder: the brush Valve's nav generator builds a nav ladder from (CNavMesh::
-- BuildLadders), which GMod's server names but cannot spawn, so a map's are dropped and its mesh has
-- no ladders. NextBot2 keeps it as a mark: non-solid, beside the ladder-contents brush bodies climb.
-- Once the map's entities are up, the ladders its marks lack are built, joined and the mesh saved
-- (nextbot2.world.nav_ladders), so a mesh pays for it once. Open (1 or -1) names the side of its
-- thin axis it is climbed from; without it, the side with a nav area at its foot.
ENT.Type = "brush"
ENT.Base = "base_brush"

function ENT:KeyValue (key, value)
	-- GMod sets a map's keyvalues before Initialize
	self.keyvalues = self.keyvalues or {}
	if key:lower () == "open" then self.keyvalues.open = tonumber (value) end
end

function ENT:Initialize ()
	self.keyvalues = self.keyvalues or {}
	self:SetSolid (SOLID_NONE)
	self:SetMoveType (MOVETYPE_NONE)
end

function ENT:Open ()
	local open = self.keyvalues and self.keyvalues.open
	return (open == 1 or open == -1) and open or nil
end

-- The mesh loads after the map's entities: until it has, asked again each second, for a minute.
local RETRY = "nextbot2.world.nav_ladders"

local function Build ()
	local made = nextbot2.world.nav_ladders.Ensure ()
	if made == nil then return false end
	timer.Remove (RETRY)
	if made > 0 then print ("nextbot2: built " .. made .. " nav ladder(s) from func_simpleladder, saved") end
	return true
end

hook.Add ("InitPostEntity", RETRY, function ()
	if not Build () then timer.Create (RETRY, 1, 60, Build) end
end)
