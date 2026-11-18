-- Body (IBody): its hull and posture, its animation, where it looks from.
-- What it holds and where it aims are a class's (BodyAim, HoldType: base_nextsoldier's
-- sv_aim and sv_weapons). Its state is self.state.body.

local JumpActs = nextsoldier.body.jump

local CROUCH_HEIGHT = ENT.NSCrouchHeight
-- Its eyes where its model has none (TF2's VEC_VIEW and VEC_DUCK_VIEW, near enough).
local EYE_HEIGHT, CROUCH_EYE_HEIGHT = 64, 28
-- How long off the ground its feet count as a jump, and how long of that it plays
-- the jump's start before the fall.
local AIRBORNE, JUMP_START_TIME = 0.1, 0.2
-- Faster than its walk by this, it runs (the run acts).
local RUN_OVER_WALK = 10
-- A player model's acts for a hold type are named ACT_HL2MP_<MOVE>_<HOLD>,
-- the plain hold's (no weapon) ACT_HL2MP_<MOVE>; the hold types named
-- otherwise (false: the plain hold's name), and the hold with no weapon.
local HOLD_ACT_NAMES = {
	smg = "SMG1",
	normal = false,
}
local HOLD_DEFAULT = "normal"

local Body = {}
Body.__index = Body

-- Its body made from its profile (BodyDefaults): its model, its blood, and
-- its hull standing (sh_helpers' _Hull); the body's state, which a class adds its
-- own fields to after (base_nextsoldier's weapons and aim).
function Body.Initialize(bot)
	local profile = bot.BodyDefaults
	bot:SetModel(profile.Model)
	if profile.BloodColor then bot:SetBloodColor(profile.BloodColor) end
	local hullMins, hullMaxs = bot:_Hull()
	bot:SetCollisionBounds(hullMins, hullMaxs)
	return setmetatable({
		bot = bot,
		hullMins = hullMins,
		hullMaxs = hullMaxs,
		crouching = false,
		-- when its feet left the ground, or nil on it
		airSince = nil,
	}, Body)
end

-- The hold type its acts are chosen for (the class's HoldType).
local function HoldOf(bot) return bot:HoldType() end

-- What it plays in the air: its jump's start at first, then the fall, off the
-- ground AIRBORNE or more (a step's bump is no jump), or in a scramble that jumps.
function Body:AirAct(scramble, now)
	local bot = self.bot
	local since
	if scramble then
		if not scramble.jumps then return nil end
		since = scramble.began
	elseif bot.loco:IsOnGround() or not bot:PlaysJump() then
		self.airSince = nil
		return nil
	else
		self.airSince = self.airSince or now
		since = self.airSince
		if now - since < AIRBORNE then return nil end
	end
	return bot:JumpAct(now - since < JUMP_START_TIME and JumpActs.START or JumpActs.FLOAT)
end

-- Its animation each tick: a scramble's, its jump in the air, the class's
-- (OnUpdateAnimation -> act, rate), else its own; moving, its feet keep to
-- its speed. A death sequence plays out alone. Its cache is built again
-- first if its model has changed.
function Body:Update(now)
	local bot = self.bot
	bot:RefreshCache()
	if bot.state.life.deathSequence then
		bot:FrameAdvance()
		return
	end
	bot:BodyAim(now)
	local scramble = bot.state.loco.scramble
	local act, rate
	if scramble and scramble.act then
		act, rate = scramble.act, scramble.rate
	else
		act, rate = self:AirAct(scramble, now), 1
		if act == nil then act, rate = bot:OnUpdateAnimation() end
		if act == nil then act, rate = bot:DefaultAnimation() end
	end
	if bot:GetActivity() ~= act then bot:StartActivity(act) end
	if rate then bot:SetPlaybackRate(rate) end
	if bot:IsMoving() then bot:BodyMoveXY() else bot:FrameAdvance() end
end

-------------------------------------------------------------------------------
-- The ENT's body (nextsoldier.base's BODY and POSTURE methods)

function ENT:SetScale(scale) self:SetModelScale(scale) end

-- Where its upper body aims, each tick before its animation: nowhere of its own (a class
-- that holds a gun aims it: base_nextsoldier's sv_aim).
function ENT:BodyAim(now) end

-- The hold type its acts are chosen for: none of its own (a class that holds a weapon says
-- which: base_nextsoldier's sv_aim).
function ENT:HoldType() return HOLD_DEFAULT end

-- Posture (IBody's): crouched, the hull a crouching player's.
function ENT:IsCrouching() return self.state.body.crouching end

function ENT:SetCrouching(crouching)
	crouching = crouching == true
	local body = self.state.body
	if crouching == body.crouching then return end
	body.crouching = crouching
	local hull = body.hullMaxs
	self:SetCollisionBounds(body.hullMins, Vector(hull.x, hull.y, crouching and CROUCH_HEIGHT or hull.z))
end

-- Where it looks from: its model's eyes, else a player's eye height (a
-- NextBot's EyePos is its hips).
function ENT:GetEyePosition()
	local eyes = self.state.cache.eyes
	if eyes then return self:GetAttachment(eyes).Pos end
	return self:GetPos() + Vector(0, 0, self:IsCrouching() and CROUCH_EYE_HEIGHT or EYE_HEIGHT)
end

-- The act its model plays for this phase of a jump (nextsoldier.body.jump), holding
-- what it holds; nil for a model with none. Found once for each hold and
-- phase: its model does not change.
function ENT:JumpAct(phase)
	local hold = HoldOf(self)
	local known = self.state.cache.jumpActs
	local key = hold .. "/" .. phase
	local act = known[key]
	if act == nil then
		local name = JumpActs.Pick(hold, phase, function(candidate)
			local candidateAct = _G[candidate]
			return candidateAct ~= nil and self:SelectWeightedSequence(candidateAct) >= 0
		end)
		act = name and _G[name] or false
		known[key] = act
	end
	return act or nil
end

-- The sequence of that act, or nil.
function ENT:JumpSequence(phase)
	local act = self:JumpAct(phase)
	return act and self:SelectWeightedSequence(act)
end

-- Whether its feet off the ground are a jump: a class says when they are not.
function ENT:PlaysJump() return true end

-- The act named prefix .. HOLD (ACT_HL2MP_RUN_AR2), or, for the plain hold
-- or one with no such act, the plain hold's (prefix without its last _:
-- ACT_HL2MP_RUN).
local function NamedHoldAct(prefix, hold)
	local plain = prefix:sub(1, -2)
	local suffix = HOLD_ACT_NAMES[hold]
	if suffix == false then return _G[plain] end
	return _G[prefix .. (suffix or hold:upper())] or _G[plain]
end

-- Each prefix's act for each hold, found once: the ACT_ constants never change.
local holdActs = {}

-- Its hold type's act named prefix .. HOLD (its HoldType's: NamedHoldAct).
function ENT:HoldAct(prefix)
	local hold = HoldOf(self)
	local acts = holdActs[prefix]
	if not acts then
		acts = {}
		holdActs[prefix] = acts
	end
	local act = acts[hold]
	if act == nil then
		act = NamedHoldAct(prefix, hold)
		acts[hold] = act
	end
	return act
end

-- Its own animation: a profile's IdleAnimation, WalkAnimation and
-- RunAnimation when it has them (a vortigaunt), else a player model's acts
-- for its hold type, crouched or standing, idle, walking or running.
function ENT:DefaultAnimation()
	local body = self.BodyDefaults
	local speed = self.loco:GetVelocity():Length2D()
	local running, moving = speed > self.LocomotionDefaults.WalkSpeed + RUN_OVER_WALK, speed > 1
	if body.IdleAnimation then
		if running then return body.RunAnimation, 1 end
		if moving then return body.WalkAnimation, 1 end
		return body.IdleAnimation, 1
	end
	if self:IsCrouching() then
		return self:HoldAct(moving and "ACT_HL2MP_WALK_CROUCH_" or "ACT_HL2MP_IDLE_CROUCH_"), 1
	end
	if running then return self:HoldAct("ACT_HL2MP_RUN_"), 1 end
	if moving then return self:HoldAct("ACT_HL2MP_WALK_"), 1 end
	return self:HoldAct("ACT_HL2MP_IDLE_"), 1
end

return Body
