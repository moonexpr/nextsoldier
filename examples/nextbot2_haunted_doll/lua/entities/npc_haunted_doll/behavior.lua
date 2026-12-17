-- What npc_haunted_doll does, as the actions the engine runs. Stalking is always at the bottom
-- of the stack. It suspends for an approach; the approach becomes an attack or a retreat, an
-- attack becomes a retreat, and a retreat that is done gives the doll back to its stalking.
-- Each action decides for itself when it is over and what comes of it.

local Stalking = Action ("HauntedDollStalking", "Action")
local Approaching = Action ("HauntedDollApproaching", "Action")
local Attacking = Action ("HauntedDollAttacking", "Action")
local Retreating = Action ("HauntedDollRetreating", "Action")

-- How long it holds still, watched, before it vanishes.
local function WatchedCooldown (me)
	return math.Rand (me.WATCHED_COOLDOWN_MIN, me.WATCHED_COOLDOWN_MAX)
end

-------------------------------------------------------------------------------
-- Stalking: from hiding place to hiding place, making sounds, until one goes unnoticed.

-- It has no hiding place yet, and looks for one.
function Stalking:Unsettle (me)
	self.settled = false
	self.vanishAt = CurTime () + WatchedCooldown (me)
end

-- To a new hiding place, where it has NOTICE_WINDOW to be noticed.
function Stalking:Settle (me, enemy, now, watched)
	if not me:Hide (enemy, watched) then return end
	me:StartStalkSound ()
	self.settled, self.noticed, self.vanishAt = true, false, nil
	self.noticeBy = now + me.NOTICE_WINDOW
end

function Stalking:OnStart (me)
	self:Unsettle (me)
	return self:Continue ()
end

-- Back from an approach, however it ended: it starts over.
function Stalking:OnResume (me, interruptingAction)
	self:Unsettle (me)
	return self:Continue ()
end

function Stalking:Update (me, interval)
	local enemy, now = me:GetEnemy (), CurTime ()
	if not enemy then return self:Continue () end
	local watched = me:IsWatched ()
	if not self.settled then
		if not watched or now >= self.vanishAt then self:Settle (me, enemy, now, watched) end
		return self:Continue ()
	end
	if watched then
		-- noticed: its sound fades, it holds, and it vanishes only once its cooldown is out
		me:FadeStalkSound ()
		self.noticed = true
		self.vanishAt = self.vanishAt or now + WatchedCooldown (me)
		if now >= self.vanishAt then self:Settle (me, enemy, now, true) end
		return self:Continue ()
	end
	if self.noticed then
		-- noticed, and now looked away from: off to another hiding place, unseen
		self:Settle (me, enemy, now, false)
		return self:Continue ()
	end
	if now >= self.noticeBy then
		return self:SuspendFor (Approaching:New (), "Nobody noticed where it went")
	end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Approaching: fast, in bursts, and only while nobody looks.

function Approaching:OnStart (me)
	me:FadeStalkSound ()
	self.nextStep = 0
	return self:Continue ()
end

function Approaching:Update (me, interval)
	local enemy, now = me:GetEnemy (), CurTime ()
	if not enemy then return self:ChangeTo (Retreating:New (), "Nobody to haunt") end
	local distance = me:DistanceTo (enemy)
	if me:IsWatched () then
		if distance <= me.CRITICAL_RANGE then
			return self:ChangeTo (Retreating:New (), "Noticed in the last step")
		end
		me:Halt ()
		return self:Continue ()
	end
	if distance <= me.ATTACK_RANGE then return self:ChangeTo (Attacking:New (), "Reached them unnoticed") end
	me:ChasePath (enemy)
	if now >= self.nextStep then
		me:StepSound ()
		self.nextStep = now + math.Rand (me.WALK_SOUND_MIN, me.WALK_SOUND_MAX)
	end
	return self:Continue ()
end

-- Its locomotion found no way to its enemy.
function Approaching:OnMoveToFailure (me, move, reason)
	return self:TryChangeTo (Retreating:New (), Action.RESULT_IMPORTANT, "No way to them")
end

function Approaching:OnEnd (me)
	me:StopMoving ()
end

-------------------------------------------------------------------------------
-- Attacking: one blow, a moment over its enemy, and away.

function Attacking:OnStart (me)
	local enemy = me:GetEnemy ()
	if enemy then me:Strike (enemy) end
	self.doneAt = CurTime () + me.ATTACK_PAUSE
	return self:Continue ()
end

function Attacking:Update (me, interval)
	me:Halt ()
	if CurTime () >= self.doneAt then return self:ChangeTo (Retreating:New (), "Struck") end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Retreating: away to a hiding place, then a rest. Done, the doll stalks again.

function Retreating:OnStart (me)
	me:Halt ()
	self.vanishAt = CurTime () + WatchedCooldown (me)
	return self:Continue ()
end

function Retreating:Update (me, interval)
	local now = CurTime ()
	if self.restUntil then
		if now >= self.restUntil then return self:Done ("Rested") end
		return self:Continue ()
	end
	me:Halt ()
	local enemy, watched = me:GetEnemy (), me:IsWatched ()
	if enemy and (not watched or now >= self.vanishAt) and me:Hide (enemy, watched) then
		self.restUntil = now + math.Rand (me.RETREAT_COOLDOWN_MIN, me.RETREAT_COOLDOWN_MAX)
	end
	return self:Continue ()
end
