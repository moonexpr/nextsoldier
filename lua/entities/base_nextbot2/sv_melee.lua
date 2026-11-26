-- Melee: what a bot measures of a victim for a swing's blow (nextsoldier.body.
-- melee_interval's MeleeInterval decides by them), as INextBot and TF2's
-- Horseless Headless Horsemann measure it (CHeadlessHatmanAttack::AttackTarget).
--
--   ENT:MeleeRange(target) -> from its feet to the nearest point of target's
--     bounds (INextBot::GetRangeTo)
--   ENT:MeleeFacing(target) -> its forward . the way from its centre to target's
--   ENT:MeleeClear(target) -> nothing that blocks sight between their centres
--   ENT:MeleeLands(target, interval) -> whether interval's blow lands on target
--     now

function ENT:MeleeRange(target)
	local feet = self:GetPos()
	return (target:NearestPoint(feet) - feet):Length()
end

function ENT:MeleeFacing(target)
	local toward = (target:WorldSpaceCenter() - self:WorldSpaceCenter()):GetNormalized()
	return self:GetForward():Dot(toward)
end

function ENT:MeleeClear(target)
	local trace = util.TraceLine({
		start = self:WorldSpaceCenter(),
		endpos = target:WorldSpaceCenter(),
		filter = { self, target },
		mask = MASK_BLOCKLOS,
	})
	return not trace.Hit
end

function ENT:MeleeLands(target, interval)
	return interval:Lands(self:MeleeRange(target), self:MeleeFacing(target), self:MeleeClear(target))
end
