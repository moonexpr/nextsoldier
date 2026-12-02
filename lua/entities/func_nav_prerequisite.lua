-- func_nav_prerequisite: TF2's brush (CFuncNavPrerequisite) GMod lacks, as NextBot2 keeps it: one
-- must_pass annotation (docs/nav-annotations-plan.md) over the nav areas in its volume, held by the
-- map's info_annotator, so a bot's route goes through it first: to its centre, visited once the
-- bot stands within its larger half-width. TeamNum (2 RED, 3 BLU; else every team) binds that
-- team's bots alone; StartDisabled, Enable and Disable as TF2's. TF2's Task, Entity and Value
-- (destroy an entity, move to one, wait there) are not kept: here it is the volume gone through.
ENT.Type = "brush"
ENT.Base = "base_brush"

function ENT:KeyValue (key, value)
	-- GMod sets a map's keyvalues before Initialize
	self.keyvalues = self.keyvalues or {}
	if key == "TeamNum" then
		self.keyvalues.team = tonumber (value)
	elseif key == "StartDisabled" then
		self.keyvalues.disabled = value == "1"
	end
end

function ENT:Initialize ()
	self.keyvalues = self.keyvalues or {}
	self:SetSolid (SOLID_NONE)
	self:SetMoveType (MOVETYPE_NONE)
	if not self.keyvalues.disabled then self:Enable () end
end

-- Its must_pass annotation dropped, once.
function ENT:Enable ()
	if self.note then return end
	local mins, maxs = self:WorldSpaceAABB ()
	local areas = {}
	for _, area in ipairs (navmesh.FindInBox (mins, maxs)) do areas [#areas + 1] = area:GetID () end
	local team = self.keyvalues.team
	self.note = nextbot2.world.Annotator ():Drop (
		{
			kind = "must_pass",
			pos = Vector ((mins.x + maxs.x) * 0.5, (mins.y + maxs.y) * 0.5, (mins.z + maxs.z) * 0.5),
			radius = math.max (maxs.x - mins.x, maxs.y - mins.y) * 0.5,
			areas = areas,
			filter = (team == 2 or team == 3) and { teams = { team } } or nil,
			reason = "func_nav_prerequisite"
		}
	)
end

function ENT:Disable ()
	if not self.note then return end
	self.note:Remove ()
	self.note = nil
end

function ENT:AcceptInput (name, activator, caller, value)
	if name == "Enable" then
		self:Enable ()
	elseif name == "Disable" then
		self:Disable ()
	else
		return false
	end
	return true
end

function ENT:OnRemove () self:Disable () end
