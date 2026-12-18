-- The soldier's aim: where its gun points and the hold its acts are chosen for (base_nextbot2's
-- OnBodyAim and GetHoldType), its state the body's aim and hand (Initialize). What it holds is
-- sv_weapons'.

local PlayerBody = nextbot2.body.player_body
local Weapons = nextsoldier.body.weapons
local Host = nextbot2.host

-- The hold with no weapon.
local HOLD_DEFAULT = "normal"
-- Its hold with no enemy: a long gun carried low, a pistol or a melee weapon as no weapon, as
-- DrGBase's soldiers carry them.
local CALM_HOLDS =
{
	ar2 = "passive",
	smg = "passive",
	shotgun = "passive",
	pistol = "normal",
	revolver = "normal",
	melee = "normal",
	melee2 = "normal",
	fist = "normal",
	knife = "normal",
	duel = "normal"
}

--- The hold type it carries its weapon in, as its acts are chosen. With no enemy it is calm: a long gun
--- carried low, and a pistol or a melee weapon as no weapon.
---@return string hold The hold type, `"normal"` with no weapon.
function ENT:GetHoldType ()
	local weapon = self:GetActiveWeapon ()
	local hold = IsValid (weapon) and weapon:GetHoldType () or HOLD_DEFAULT
	if not self:HasEnemy () then hold = CALM_HOLDS [hold] or hold end
	return hold
end

--- Aims its upper body as a hand does, panned by the host's `Marksmanship ()`, at the enemy in sight:
--- onto where its vision believes the enemy's centre is, or for a projectile where it will meet the
--- enemy. The aim shows apart from its legs by the model's `aim_yaw` and `aim_pitch`. With no enemy in
--- sight it aims straight ahead, its hand at rest. Its gun fires along this aim, and the clients turn
--- its head to the enemy where the enemy really is.
-- nextbot2.body.player_body's Pan; the projectile's point is nextsoldier.body.weapons.Lead's
---@param now number The time, in seconds.
---@return nil
function ENT:OnBodyAim (now)
	local body = self.state.body
	local enemy = self:GetEnemy ()
	local fighting = enemy ~= nil and self:CanSeeEntity (enemy)
	local facing = self:GetAngles ().y
	local aim, hand = body.aim, body.hand
	if fighting then
		local eye = self:GetEyePosition ()
		-- the vision tracks the enemy's centre (nextbot2.vision's roster): its
		-- estimate is the point to aim at, whatever the enemy's size
		local at, moving = self:PredictEntityMotion (enemy, now)
		local point = { x = at.x, y = at.y, z = at.z }
		local projectile = self:ProjectileOf (self:GetActiveWeapon ())
		if projectile then point = Weapons.Lead (eye, point, moving, projectile.speed) end
		local own = self.loco:GetVelocity ()
		local relative =
		{
			x = moving.x - own.x,
			y = moving.y - own.y,
			z = moving.z - own.z
		}
		local to = (Vector (point.x, point.y, point.z) - eye):Angle ()
		local pitchRate, yawRate = PlayerBody.AngularRate (eye, point, relative)
		aim.pitch, aim.yaw = PlayerBody.Pan (hand, aim.pitch, aim.yaw, math.NormalizeAngle (to.p), to.y, pitchRate, yawRate,
			engine.TickInterval (), Host.current:Marksmanship ().pan)
		aim.at = point
	else
		hand.pitch, hand.yaw = 0, 0
		aim.pitch, aim.yaw, aim.at = 0, facing, nil
	end
	self:SetPoseParameter ("aim_yaw",   math.NormalizeAngle (aim.yaw - facing))
	self:SetPoseParameter ("aim_pitch", aim.pitch)
	local net = self.state.net
	net.fighting = fighting
	net.enemy = fighting and enemy or NULL
end

--- Where its gun points: at the point its eyes aim at, at the range it believes the enemy is. It is
--- read while it aims at something.
---@param src Vector Where the gun is, its muzzle.
---@return Vector dir The direction from `src`, of length 1.
function ENT:AimedFrom (src)
	local aim = self.state.body.aim
	local eye = self:GetEyePosition ()
	local reach = eye:Distance (Vector (aim.at.x, aim.at.y, aim.at.z))
	return (eye + Angle (aim.pitch, aim.yaw, 0):Forward () * reach - src):GetNormalized ()
end
