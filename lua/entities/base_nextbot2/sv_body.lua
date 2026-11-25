-- Body (IBody): its hull and posture, its animation, its head's attention. self.body is the
-- bot's CLuaNextBotBody, in Rust (engine.NextBotBody: nextsoldier's native/src/nextbot/body.rs):
-- it keeps its posture and hull, picks what its animation plays each tick and keeps what its
-- head is asked to look at; this file is what that body asks of a bot and its class
-- (BodyHost), and the class's own hooks for it (BodyAim, HoldType: base_nextsoldier's sv_aim
-- and sv_weapons).
--
-- What self.body answers (a handle, never a table of Lua's):
--   :Tick()                      its animation for this game time (once, however many ask)
--   :IsCrouching()  :SetCrouching(b)
--   :Attend(key, pos, priority, seconds)   its head to look at pos, kept under key
--   :Focus()                     what its head looks at: key, pos; or nil
--   :Forget(key)  :Reset()
--
-- self.state.body is what a class keeps of its own on its body (base_nextsoldier's weapons
-- and aim).

local JumpActs = nextsoldier.body.jump

-- Its eyes where its model has none (TF2's VEC_VIEW and VEC_DUCK_VIEW, near enough).
local EYE_HEIGHT, CROUCH_EYE_HEIGHT = 64, 28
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

-- The hold type its acts are chosen for (the class's HoldType).
local function HoldOf(bot) return bot:HoldType() end

-- What CLuaNextBotBody asks of its bot and class (engine.NextBotBody's host): each method is
-- called with its table and the bot, then its own arguments.
local BodyHost = {}

function BodyHost.OnGround(_, bot) return bot.loco:IsOnGround() end
function BodyHost.Moving(_, bot) return bot:IsMoving() end
-- Plays act on its model: the act's sequence, from its start. Not bot:StartActivity, which
-- on a NextBot is its body's IBody::StartActivity, CLuaNextBotBody's own, which asked this:
-- it would call itself until the stack ran out. A model with no sequence for the act keeps
-- the one it plays.
function BodyHost.StartActivity(_, bot, act)
	local sequence = bot:SelectWeightedSequence(act)
	if sequence < 0 then return end
	bot:ResetSequence(sequence)
end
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

-- A bot cut bodiless (ENT.Cut.body): its body's stand-in, in CLuaNextBotBody's place. The
-- engine's own IBody stays and calls BodyUpdate, where a class that wants its model animated
-- animates it; this plays nothing. It never crouches, and crouching it is refused (locomotion,
-- which crouches it on a ladder, needs a body). Its head is not there: asked to look at
-- something it looks at nothing, so its attention never has a focus and its clients turn its
-- head nowhere. It holds nothing, so every bodiless bot shares it.
local Headless = {}
function Headless:Tick() end
function Headless:IsCrouching() return false end
function Headless:SetCrouching(crouching)
	error("its body is cut (ENT.Cut.body): it has no posture to crouch", 2)
end
function Headless:Attend(key, pos, priority, seconds) end
function Headless:Focus() return nil end
function Headless:Forget(key) end
function Headless:Reset() end

local Body = {}

-- Its form from its profile (BodyDefaults): its model, its blood, and its hull standing
-- (sh_helpers' _Hull), which it has whether or not its body is cut.
local function Form(bot)
	local profile = bot.BodyDefaults
	bot:SetModel(profile.Model)
	if profile.BloodColor then bot:SetBloodColor(profile.BloodColor) end
	local hullMins, hullMaxs = bot:_Hull()
	bot:SetCollisionBounds(hullMins, hullMaxs)
	return hullMins, hullMaxs
end

-- Its body made from its profile: its form, and self.body, CLuaNextBotBody, which it needs: an
-- error where the binary has none or refuses it. What it returns is the state a class adds its
-- own fields to.
function Body.Initialize(bot)
	local hullMins, hullMaxs = Form(bot)
	local engine = nextsoldier.engine
	if not (engine and engine.NextBotBody) then
		error("nextsoldier.engine has no NextBotBody" .. (engine and engine.refused and ": " .. engine.refused or ""), 0)
	end
	bot.body = engine.NextBotBody(bot, {
		body = BodyHost,
		mins = hullMins,
		maxs = hullMaxs,
		crouchHeight = bot.CrouchHeight,
		solidMask = bot:GetSolidMask(),
	})
	return {}
end

-- Its body cut (ENT.Cut.body): its form, and self.body, the stand-in (Headless). What it
-- returns is the state a class adds its own fields to, as Initialize's.
function Body.Headless(bot)
	Form(bot)
	bot.body = Headless
	return {}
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
function ENT:IsCrouching() return self.body:IsCrouching() end
function ENT:SetCrouching(crouching) self.body:SetCrouching(crouching == true) end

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
