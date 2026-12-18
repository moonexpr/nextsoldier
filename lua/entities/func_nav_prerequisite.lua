-- func_nav_prerequisite: TF2's brush (CFuncNavPrerequisite) GMod lacks, as NextBot2 keeps it: one
-- must_pass annotation (docs/nav-annotations-plan.md) over the nav areas in its volume, held by the
-- map's info_annotator, so an actor's route goes through it first: to its centre, visited once the
-- actor stands within its larger half-width. TeamNum (2 RED, 3 BLU; else every team) binds that
-- team's actors alone; StartDisabled, Enable and Disable as TF2's. TF2's Task, Entity and Value
-- (destroy an entity, move to one, wait there) are not kept: here it is the volume gone through.
--- `"brush"`: a brush entity, as TF2's is.
ENT.Type = "brush"
--- `"base_brush"`, GMod's own brush base.
ENT.Base = "base_brush"

local function ParseNumber (value) return tonumber (value) end
-- as Source reads a flag (atoi): a whole number other than 0
local function ParseFlag (value) return (tonumber (value) or 0) ~= 0 end

-- Its keyvalues by their lower-case names (a map's are case-free), each with its parser.
local KEYVALUES =
{
	teamnum       = ParseNumber,
	startdisabled = ParseFlag
}

--- Reads one of its keyvalues, `TeamNum` and `StartDisabled`, whose names are case-free. GMod sets a
--- map's keyvalues before `Initialize`.
---@param key string The keyvalue's name.
---@param value string Its value, as the map gives it.
---@return nil
function ENT:KeyValue (key, value)
	key = string.lower (key)
	-- GMod sets a map's keyvalues before Initialize
	self.kv = self.kv or {}
	if KEYVALUES [key] then self.kv [key] = KEYVALUES [key] (value) end
end

--- Sets the brush up with no solid and no movement, and drops its annotation unless it starts disabled.
---@return nil
function ENT:Initialize ()
	self.kv = self.kv or {}
	self:SetSolid (SOLID_NONE)
	self:SetMoveType (MOVETYPE_NONE)
	if not self.kv.startdisabled then self:InputEnable () end
end

--- The `Enable` input: drops its `must_pass` annotation over the nav areas in its volume, once. It
--- binds the actors of its `TeamNum` alone where that is 2 or 3, and every actor otherwise.
---@return nil
function ENT:InputEnable ()
	if self.note then return end
	local mins, maxs = self:WorldSpaceAABB ()
	local areas = {}
	for _, area in ipairs (navmesh.FindInBox (mins, maxs)) do areas [#areas + 1] = area:GetID () end
	local team = self.kv.teamnum
	self.note = nav_notes.Annotator ():Drop (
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

--- The `Disable` input: removes its annotation.
---@return nil
function ENT:InputDisable ()
	if not self.note then return end
	self.note:Remove ()
	self.note = nil
end

-- Its inputs by their lower-case names (a map's I/O is case-free).
local INPUTS =
{
	enable  = ENT.InputEnable,
	disable = ENT.InputDisable
}

--- Routes an input to its `Input` method. Input names are case-free.
---@param name string The input's name.
---@param activator Entity What set the input off.
---@param caller Entity What fired the input.
---@param value string The input's parameter.
---@return boolean accepted True where it has the input.
function ENT:AcceptInput (name, activator, caller, value)
	local input = INPUTS [string.lower (name)]
	if not input then return false end
	input (self, value, activator, caller)
	return true
end

--- Removes its annotation as the brush is removed.
---@return nil
function ENT:OnRemove () self:InputDisable () end
