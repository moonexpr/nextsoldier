-- Body (IBody): its hull and posture, its animation, where it looks from. Where the binary
-- has CLuaNextBotBody (engine.NextBotBody) the hull, posture, attention and the choice of
-- animation are Rust's, as its IBody: BodyHost is what it asks of this bot and its class
-- (hold type, scramble, jump acts) and the Lua below it its fallback.
-- What it holds and where it aims are a class's (BodyAim, HoldType: base_nextsoldier's
-- sv_aim and sv_weapons). Its state is self.state.body.

local JumpActs = nextsoldier.body.jump

local CROUCH_HEIGHT = ENT.CrouchHeight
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

-- What CLuaNextBotBody asks of its bot and class (engine.NextBotBody's host): each method is
-- called with its table and the bot, then its own arguments.
local BodyHost = {}

function BodyHost.OnGround(_, bot) return bot.loco:IsOnGround() end
function BodyHost.Moving(_, bot) return bot:IsMoving() end
function BodyHost.Activity(_, bot) return bot:GetActivity() end
function BodyHost.StartActivity(_, bot, act) bot:StartActivity(act) end
function BodyHost.SetPlaybackRate(_, bot, rate) bot:SetPlaybackRate(rate) end
function BodyHost.FrameAdvance(_, bot) bot:FrameAdvance() end
function BodyHost.BodyMoveXY(_, bot) bot:BodyMoveXY() end
function BodyHost.SetCollisionBounds(_, bot, mins, maxs) bot:SetCollisionBounds(mins, maxs) end

-- The scramble under way: what it plays (act, rate), whether it plays its jump, and when it began.
function BodyHost.Scramble(_, bot)
	local scramble = bot.state.loco.scramble
	if not scramble then return nil end
	return { act = scramble.act, rate = scramble.rate, jumps = scramble.jumps, began = scramble.began }
end

function BodyHost.Dying(_, bot) return bot.state.life.deathSequence ~= nil end
function BodyHost.Refresh(_, bot) bot:RefreshCache() end
function BodyHost.Aim(_, bot, now) bot:BodyAim(now) end
function BodyHost.PlaysJump(_, bot) return bot:PlaysJump() end

-- The act its model plays for a phase of a jump: 0 its start, 1 the fall.
function BodyHost.JumpAct(_, bot, phase)
	return bot:JumpAct(phase == 0 and JumpActs.START or JumpActs.FLOAT)
end

function BodyHost.ClassAnimation(_, bot)
	local act, rate = bot:OnUpdateAnimation()
	if act == nil then return nil end
	return { act = act, rate = rate }
end

function BodyHost.DefaultAnimation(_, bot)
	local act, rate = bot:DefaultAnimation()
	return { act = act, rate = rate }
end

-- Its body as the binary's CLuaNextBotBody, or nil where the binary has none (or refuses it,
-- which is said once).
local refusedNative
local function NativeBody(bot, hullMins, hullMaxs)
	local engine = nextsoldier.engine
	if not (engine and engine.NextBotBody) then return nil end
	local ok, native = pcall(engine.NextBotBody, bot, {
		body = BodyHost,
		mins = hullMins,
		maxs = hullMaxs,
		solidMask = bot:GetSolidMask(),
	})
	if ok then return native end
	if not refusedNative then
		refusedNative = true
		ErrorNoHalt("base_nextbot2: no native body, its body is Lua's: " .. tostring(native) .. "\n")
	end
	return nil
end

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
		-- its CLuaNextBotBody, where the binary has one: it keeps its posture and what it
		-- looks at, and chooses its animation
		native = NativeBody(bot, hullMins, hullMaxs),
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
	if self.native then
		self.native:Tick()
		return
	end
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
-- The ENT's body (TF2's IBody and its posture, as NextBot's)

function ENT:SetScale(scale) self:SetModelScale(scale) end

-- Where its upper body aims, each tick before its animation: nowhere of its own (a class
-- that holds a gun aims it: base_nextsoldier's sv_aim).
function ENT:BodyAim(now) end

-- The hold type its acts are chosen for: none of its own (a class that holds a weapon says
-- which: base_nextsoldier's sv_aim).
function ENT:HoldType() return HOLD_DEFAULT end

-- Posture (IBody's): crouched, the hull a crouching player's.
function ENT:IsCrouching()
	local body = self.state.body
	if body.native then return body.native:IsCrouching() end
	return body.crouching
end

function ENT:SetCrouching(crouching)
	crouching = crouching == true
	local body = self.state.body
	if body.native then
		body.native:SetCrouching(crouching)
		body.crouching = crouching
		return
	end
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
