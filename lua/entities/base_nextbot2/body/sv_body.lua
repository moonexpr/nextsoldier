-- Body (IBody): its hull and posture, its animation, its head's attention. self.body is the
-- NPC's CLuaNextBotBody, in Rust (engine.SetupBody: nextsoldier's native/src/nb_body/nextbot_body.rs):
-- it keeps its posture and hull, picks what its animation plays each tick and keeps what its
-- head is asked to look at; this file is what that body asks of an NPC and its class
-- (BodyHost), and the class's own hooks for it (OnBodyAim, GetHoldType: base_nextsoldier's sv_aim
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
-- and aim). self.body is whatever implements nextbot2.components' body interface: this
-- native one (Body.NATIVE), a stand-in, or a class's own; the rest of the NPC reaches it only
-- through the ENT methods below.

local Acts = nextbot2.body.acts
local JumpActs = include("sv_jump.lua")
local Stride = include("sv_stride.lua")

-- Its eyes where its model has none (TF2's VEC_VIEW and VEC_DUCK_VIEW, near enough).
local EYE_HEIGHT, CROUCH_EYE_HEIGHT = 64, 28
-- Faster than its walk by this, it runs (the run acts).
local RUN_OVER_WALK = 10
-- The scheme its acts are named in: a player model's, ACT_HL2MP_<MOVE>_<HOLD>, the plain
-- hold's (no weapon) ACT_HL2MP_<MOVE> (nextbot2.body.acts); and the hold with no weapon.
local SCHEME = Acts.HL2MP
local HOLD_DEFAULT = Acts.PLAIN_HOLD

-- The hold type its acts are chosen for (the class's GetHoldType).
local function HoldOf(bot) return bot:GetHoldType() end

-- What CLuaNextBotBody asks of its NPC and class (engine.SetupBody's host): each method is
-- called with its table and the NPC, then its own arguments.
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
	if bot.DebugTraced then bot:DebugStep("body", "plays", bot:GetSequenceActivityName(sequence)) end
end
function BodyHost.SetPlaybackRate(_, bot, rate) bot:SetPlaybackRate(rate) end
function BodyHost.FrameAdvance(_, bot) bot:FrameAdvance() end
-- Moving: its legs run the way it moves (an HL2 model's move_yaw, Stride), then GMod's
-- BodyMoveXY (a player model's move_x and move_y, its rate to its speed, a frame).
function BodyHost.BodyMoveXY(_, bot)
	local model = bot:GetModel()
	if bot.strideModel ~= model then
		bot.strideModel, bot.strideYaw = model, bot:LookupPoseParameter("move_yaw")
	end
	if bot.strideYaw >= 0 then
		local velocity = bot.loco:GetVelocity()
		bot:SetPoseParameter("move_yaw", Stride.MoveYaw(velocity.x, velocity.y, bot:GetAngles().y))
	end
	bot:BodyMoveXY()
end
function BodyHost.SetCollisionBounds(_, bot, mins, maxs) bot:SetCollisionBounds(mins, maxs) end

-- The climb under way: what it plays (act, rate), whether it plays its jump, and when it began.
function BodyHost.Climb(_, bot)
	local climb = bot:GetClimb()
	if not climb then return nil end
	return { act = climb.act, rate = climb.rate, jumps = climb.jumps, began = climb.began }
end

function BodyHost.Dying(_, bot) return bot.state.life.deathSequence ~= nil end
function BodyHost.Refresh(_, bot) bot:RefreshCache() end
function BodyHost.Aim(_, bot, now) bot:OnBodyAim(now) end
function BodyHost.PlaysJump(_, bot) return bot:ShouldPlayJump() end

-- The act its model plays for a phase of a jump: 0 its start, 1 the fall.
function BodyHost.JumpAct(_, bot, phase)
	return bot:GetJumpAct(phase == 0 and JumpActs.START or JumpActs.FLOAT)
end

function BodyHost.ClassAnimation(_, bot)
	local act, rate = bot:GetAnimation()
	if act == nil then return nil end
	return { act = act, rate = rate }
end

function BodyHost.DefaultAnimation(_, bot)
	local act, rate = bot:GetDefaultAnimation()
	return { act = act, rate = rate }
end

-- What a body plays on a ladder, the first its model has: a player model's
-- climbing loop, an HL2 NPC's climb; TF2's bodies have no climb (TF2 has no
-- ladders), and hang as they do in a jump.
local LADDER_DOWN_ACT = ACT_CLIMB_DOWN
local LADDER_ACTS = { ACT_ZOMBIE_CLIMB_UP, ACT_CLIMB_UP, ACT_MP_JUMP_FLOAT_PRIMARY }

-- self.state.body: what a class keeps of its own on its body, and what other components ask
-- of the body.
local BodyState = {}
BodyState.__index = BodyState

-- What it plays on a ladder -> act, rate: going down, its own climb down; else the first
-- climb its model has, played backward going down; nil for a body with none.
function BodyState:LadderAnimation(down)
	local bot = self.bot
	local function Has(act) return bot:SelectWeightedSequence(act) >= 0 end
	if down and Has(LADDER_DOWN_ACT) then return LADDER_DOWN_ACT, 1 end
	for _, act in ipairs(LADDER_ACTS) do
		if Has(act) then return act, down and -1 or 1 end
	end
	return nil
end

local Body = {}

-- Its form from its profile (BodyDefaults): its model, its blood, and its hull standing
-- (sh_helpers' _Hull), whatever implements its body. What it returns is the state a class
-- adds its own fields to (self.state.body).
function Body.Form(bot)
	local profile = bot.BodyDefaults
	bot:SetModel(profile.Model)
	if profile.BloodColor then bot:SetBloodColor(profile.BloodColor) end
	local hullMins, hullMaxs = bot:_Hull()
	bot:SetCollisionBounds(hullMins, hullMaxs)
	return setmetatable({ bot = bot }, BodyState)
end

-- The native body, as nextbot2.components.Parts takes it: CLuaNextBotBody over its form's
-- hull (Body.Form first), which it needs: an error where the binary has none or refuses it.
Body.NATIVE = {
	make = function(bot)
		local engine = nextbot2.engine
		if not (engine and engine.SetupBody) then
			error("nextbot2.engine has no SetupBody" .. (engine and engine.refused and ": " .. engine.refused or ""), 0)
		end
		local hullMins, hullMaxs = bot:_Hull()
		return engine.SetupBody(bot, {
			body = BodyHost,
			mins = hullMins,
			maxs = hullMaxs,
			crouchHeight = bot.CrouchHeight,
			solidMask = bot:GetSolidMask(),
		})
	end,
}

-------------------------------------------------------------------------------
-- The ENT's body (TF2's IBody and its posture, as NextBot's)

--- Sets its model's scale (`SetModelScale`).
---@param scale number The scale, 1 for its own size.
---@return nil
function ENT:SetScale(scale) self:SetModelScale(scale) end

--- A hook: its body is being aimed, each tick before its animation. Nothing by default; a class that
--- holds a gun aims it here, as `base_nextsoldier` does.
---@param now number The time, in seconds.
---@return nil
function ENT:OnBodyAim(now) end

--- A hook for the hold type its animations are chosen for: `"normal"`, the hold with no weapon, by
--- default. A class that holds a weapon says which.
---@return string hold The hold type.
function ENT:GetHoldType() return HOLD_DEFAULT end

--- Whether it is crouched.
---@return boolean crouching
function ENT:IsCrouching() return self.body:IsCrouching() end
--- Crouches it or stands it up. Its hull changes with it, to a crouching player's.
---@param crouching boolean True to crouch, false to stand.
---@return nil
function ENT:SetCrouching(crouching)
	crouching = crouching == true
	if self.DebugTraced and crouching ~= self:IsCrouching() then
		self:DebugStep("body", crouching and "crouches" or "stands")
	end
	self.body:SetCrouching(crouching)
end

--- Where it looks from: its model's eyes, else a player's eye height.
---@return Vector eyes The point.
-- A NextBot's EyePos is its hips.
function ENT:GetEyePosition()
	local eyes = self.state.cache.eyes
	if eyes then return self:GetAttachment(eyes).Pos end
	return self:GetPos() + Vector(0, 0, self:IsCrouching() and CROUCH_EYE_HEIGHT or EYE_HEIGHT)
end

--- Where its eyes are for other NPCs' looks, computed cheaply: its eyes attachment's offset from its
--- origin, found once, turned with it and lowered as it crouches.
---@return Vector eyes The point.
-- Every tick for every NPC (nextbot2.vision's snapshot), so no bone setup, as GetEyePosition's
-- attachment costs.
function ENT:GetEyePoint()
	local cache = self.state.cache
	local offset = cache.eyeOffset
	if offset == nil then
		offset = false
		if cache.eyes then offset = self:WorldToLocal(self:GetAttachment(cache.eyes).Pos) end
		cache.eyeOffset = offset
	end
	if not offset then return self:GetPos() + Vector(0, 0, self:IsCrouching() and CROUCH_EYE_HEIGHT or EYE_HEIGHT) end
	if self:IsCrouching() then
		return self:LocalToWorld(Vector(offset.x, offset.y, offset.z * CROUCH_EYE_HEIGHT / EYE_HEIGHT))
	end
	return self:LocalToWorld(offset)
end

--- The activity its model plays for a phase of a jump, holding what it holds, found once for each
--- hold and phase.
---@param phase string `"START"`, `"FLOAT"` or `"LAND"`.
---@return integer? act The activity, or nil for a model with none.
function ENT:GetJumpAct(phase)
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

--- The sequence of the activity its model plays for a phase of a jump (`GetJumpAct`).
---@param phase string `"START"`, `"FLOAT"` or `"LAND"`.
---@return integer? sequence The sequence, or nil for a model with none.
function ENT:GetJumpSequence(phase)
	local act = self:GetJumpAct(phase)
	return act and self:SelectWeightedSequence(act)
end

--- A hook for whether being off the ground counts as a jump, for its animation: true by default. A
--- class says when it does not.
---@return boolean jumps
function ENT:ShouldPlayJump() return true end

-- The first act there is of the names a move has for a hold (Acts.Names): the hold's
-- (ACT_HL2MP_RUN_AR2), or, for the plain hold or one with no such act, the plain hold's
-- (ACT_HL2MP_RUN).
local function NamedHoldAct(scheme, move, hold)
	for _, name in ipairs(Acts.Names(scheme, move, hold)) do
		local act = _G[name]
		if act then return act end
	end
	return nil
end

-- Each scheme's and move's act for each hold, found once: the ACT_ constants never change.
local holdActs = {}

-- The act of a move for the hold type a bot has.
local function HoldAct(bot, scheme, move)
	local hold = HoldOf(bot)
	local moves = holdActs[scheme]
	if not moves then
		moves = {}
		holdActs[scheme] = moves
	end
	local acts = moves[move]
	if not acts then
		acts = {}
		moves[move] = acts
	end
	local act = acts[hold]
	if act == nil then
		act = NamedHoldAct(scheme, move, hold)
		acts[hold] = act
	end
	return act
end

--- Its hold type's activity named with a prefix, `ACT_HL2MP_RUN_AR2` for `"ACT_HL2MP_RUN_"` and the
--- hold `"ar2"`; for the plain hold, or one with no such activity, the plain hold's (`ACT_HL2MP_RUN`).
--- The prefix is one of a move `nextbot2.body.acts` names; any other is refused.
---@param prefix string The activity's name up to its hold, ending in `_`.
---@return integer? act The activity, or nil where none is named so.
function ENT:GetHoldAct(prefix)
	return HoldAct(self, Acts.ParsePrefix(prefix))
end

--- Its animation now: its profile's `IdleAnimation`, `WalkAnimation` or `RunAnimation` where it sets
--- them (a vortigaunt), else a player model's activities for its hold type, crouched or standing,
--- idle, walking or running.
---@return integer act The activity.
---@return number rate Its playback rate, 1.
function ENT:GetDefaultAnimation()
	local body = self.BodyDefaults
	local speed = self.loco:GetVelocity():Length2D()
	local running, moving = speed > self.LocomotionDefaults.WalkSpeed + RUN_OVER_WALK, speed > 1
	if body.IdleAnimation then
		if running then return body.RunAnimation, 1 end
		if moving then return body.WalkAnimation, 1 end
		return body.IdleAnimation, 1
	end
	if self:IsCrouching() then
		return HoldAct(self, SCHEME, moving and "WALK_CROUCH" or "IDLE_CROUCH"), 1
	end
	if running then return HoldAct(self, SCHEME, "RUN"), 1 end
	if moving then return HoldAct(self, SCHEME, "WALK"), 1 end
	return HoldAct(self, SCHEME, "IDLE"), 1
end

return Body
