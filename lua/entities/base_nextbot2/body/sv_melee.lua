-- Melee: what an NPC measures of a victim for a swing's blow (nextsoldier.body.
-- melee_interval's MeleeInterval decides by them), as INextBot and TF2's
-- Horseless Headless Horsemann measure it (CHeadlessHatmanAttack::AttackTarget).

--- The distance from its feet to the nearest point of a target's bounds.
---@param target Entity The target.
---@return number range In units.
-- INextBot::GetRangeTo.
function ENT:GetMeleeRange(target)
	local feet = self:GetPos()
	return (target:NearestPoint(feet) - feet):Length()
end

--- How squarely it faces a target: the dot product of its forward and the way from its centre to
--- the target's.
---@param target Entity The target.
---@return number facing From -1, its back to the target, to 1, facing it.
function ENT:GetMeleeFacing(target)
	local toward = (target:WorldSpaceCenter() - self:WorldSpaceCenter()):GetNormalized()
	return self:GetForward():Dot(toward)
end

--- Whether nothing that blocks sight lies between its centre and a target's.
---@param target Entity The target.
---@return boolean clear
function ENT:IsMeleeClear(target)
	local trace = util.TraceLine({
		start = self:WorldSpaceCenter(),
		endpos = target:WorldSpaceCenter(),
		filter = { self, target },
		mask = MASK_BLOCKLOS,
	})
	return not trace.Hit
end

--- Whether a swing's blow lands on a target now, by the range, facing and clearance above.
---@param target Entity The target.
---@param interval nextbot2.body.melee_interval.Interval The swing.
---@return boolean lands True where it lands.
function ENT:CanMeleeLand(target, interval)
	return interval:Lands(self:GetMeleeRange(target), self:GetMeleeFacing(target), self:IsMeleeClear(target))
end
