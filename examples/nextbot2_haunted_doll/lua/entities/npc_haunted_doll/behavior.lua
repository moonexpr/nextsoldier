-- What npc_haunted_doll does, as the actions the engine runs. Stalking is always at the bottom
-- of the stack. It suspends for an approach; the approach becomes an attack or a retreat, an
-- attack becomes a retreat, and a retreat that is done gives the doll back to its stalking.
-- Each action decides for itself when it is over and what comes of it.
local Rules = ENT.Rules

local Stalking = Action ("HauntedDollStalking", "Action")
local Approaching = Action ("HauntedDollApproaching", "Action")
local Attacking = Action ("HauntedDollAttacking", "Action")
local Retreating = Action ("HauntedDollRetreating", "Action")

local function WatchedCooldown ()
	return Rules.Cooldown (Rules.WATCHED_COOLDOWN_MIN, Rules.WATCHED_COOLDOWN_MAX, math.random ())
end

-------------------------------------------------------------------------------
-- Stalking: from hiding place to hiding place, making sounds, until one goes unnoticed.

-- It has no hiding place yet, and looks for one.
function Stalking:Unsettle ()
	self.settled = false
	self.vanishAt = CurTime () + WatchedCooldown ()
end

-- To a new hiding place, where it has NOTICE_WINDOW to be noticed.
function Stalking:Settle (me, prey, now, watched)
	if not me:Hide (prey, watched) then return end
	me:StartStalkSound ()
	self.settled, self.noticed, self.vanishAt = true, false, nil
	self.noticeBy = now + Rules.NOTICE_WINDOW
end

function Stalking:OnStart (me)
	self:Unsettle ()
	return self:Continue ()
end

-- Back from an approach, however it ended: it starts over.
function Stalking:OnResume (me, interruptingAction)
	self:Unsettle ()
	return self:Continue ()
end

function Stalking:Update (me, interval)
	local prey, now = me:Prey (), CurTime ()
	if not prey then return self:Continue () end
	local watched = me:IsWatched ()
	if not self.settled then
		if Rules.MayTeleport (watched, now, self.vanishAt) then self:Settle (me, prey, now, watched) end
		return self:Continue ()
	end
	if watched then
		-- noticed: its sound fades, it holds, and it vanishes only once its cooldown is out
		me:FadeStalkSound ()
		self.noticed = true
		self.vanishAt = self.vanishAt or now + WatchedCooldown ()
		if Rules.MayTeleport (true, now, self.vanishAt) then self:Settle (me, prey, now, true) end
		return self:Continue ()
	end
	if self.noticed then
		-- noticed, and now looked away from: off to another hiding place, unseen
		self:Settle (me, prey, now, false)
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
	local prey, now = me:Prey (), CurTime ()
	if not prey then return self:ChangeTo (Retreating:New (), "Nobody to haunt") end
	local distance = me:GetRangeTo (prey)
	if me:IsWatched () then
		if Rules.InCriticalStep (distance) then
			return self:ChangeTo (Retreating:New (), "Noticed in the last step")
		end
		me:Halt ()
		return self:Continue ()
	end
	if Rules.InReach (distance) then return self:ChangeTo (Attacking:New (), "Reached them unnoticed") end
	if me:ChasePath (prey) == "unreachable" then return self:ChangeTo (Retreating:New (), "No way to them") end
	if now >= self.nextStep then
		me:StepSound ()
		self.nextStep = now + Rules.Cooldown (Rules.WALK_SOUND_MIN, Rules.WALK_SOUND_MAX, math.random ())
	end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Attacking: one blow, a moment over its prey, and away.

function Attacking:OnStart (me)
	local prey = me:Prey ()
	if prey then me:Strike (prey) end
	self.doneAt = CurTime () + Rules.ATTACK_PAUSE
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
	self.vanishAt = CurTime () + WatchedCooldown ()
	return self:Continue ()
end

function Retreating:Update (me, interval)
	local now = CurTime ()
	if self.restUntil then
		if now >= self.restUntil then return self:Done ("Rested") end
		return self:Continue ()
	end
	me:Halt ()
	local prey, watched = me:Prey (), me:IsWatched ()
	if prey and Rules.MayTeleport (watched, now, self.vanishAt) and me:Hide (prey, watched) then
		self.restUntil = now + Rules.Cooldown (Rules.RETREAT_COOLDOWN_MIN, Rules.RETREAT_COOLDOWN_MAX, math.random ())
	end
	return self:Continue ()
end
