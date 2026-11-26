-- The soldier's aim: where its gun points and the hold its acts are chosen for (base_nextbot2's
-- BodyAim and HoldType), its state the body's aim and hand (Initialize). What it holds is
-- sv_weapons'.

local PlayerBody = nextsoldier.body.player_body
local Weapons = nextsoldier.body.weapons
local Host = nextsoldier.host

-- The hold with no weapon.
local HOLD_DEFAULT = "normal"
-- Its hold with no enemy: a long gun carried low, a pistol or a melee weapon as no weapon, as
-- DrGBase's soldiers carry them.
local CALM_HOLDS = {
	ar2 = "passive",
	smg = "passive",
	shotgun = "passive",
	pistol = "normal",
	revolver = "normal",
	melee = "normal",
	melee2 = "normal",
	fist = "normal",
	knife = "normal",
	duel = "normal",
}

-- The hold type it carries its weapon in, as its acts are chosen: calm with no enemy.
function ENT:HoldType()
	local weapon = self:GetActiveWeapon()
	local hold = IsValid(weapon) and weapon:GetHoldType() or HOLD_DEFAULT
	if not self:HasEnemy() then hold = CALM_HOLDS[hold] or hold end
	return hold
end

-- Its upper body aims as a hand does (nextsoldier.body.player_body's Pan, its host's
-- marksmanship): at the enemy in sight, panned onto where it believes the enemy's centre is
-- (its vision's estimate, of the centre; a projectile's meeting point, Weapons.Lead), shown apart from its
-- legs by the model's aim_yaw and aim_pitch (held to their ranges); with none, straight
-- ahead, its hand at rest. Its gun fires along it (RangeAttack). The clients turn its head to
-- the enemy where it really is (the networked enemy).
function ENT:BodyAim(now)
	local body = self.state.body
	local vision = self.vision
	local enemy = self:GetEnemy()
	local fighting = enemy ~= nil and vision:Visible(enemy)
	local facing = self:GetAngles().y
	local aim, hand = body.aim, body.hand
	if fighting then
		local eye = self:GetEyePosition()
		-- the vision tracks the enemy's centre (nextsoldier.senses.sight's World): its
		-- estimate is the point to aim at, whatever the enemy's size
		local at, moving = vision:Estimate(enemy, now)
		local point = { x = at.x, y = at.y, z = at.z }
		local projectile = self:ProjectileOf(self:GetActiveWeapon())
		if projectile then point = Weapons.Lead(eye, point, moving, projectile.speed) end
		local own = self.loco:GetVelocity()
		local relative = {
			x = moving.x - own.x,
			y = moving.y - own.y,
			z = moving.z - own.z,
		}
		local to = (Vector(point.x, point.y, point.z) - eye):Angle()
		local pitchRate, yawRate = PlayerBody.AngularRate(eye, point, relative)
		aim.pitch, aim.yaw = PlayerBody.Pan(hand, aim.pitch, aim.yaw, math.NormalizeAngle(to.p), to.y, pitchRate, yawRate,
			engine.TickInterval(), Host.current:Marksmanship().pan)
		aim.at = point
	else
		hand.pitch, hand.yaw = 0, 0
		aim.pitch, aim.yaw, aim.at = 0, facing, nil
	end
	self:SetPoseParameter("aim_yaw", math.NormalizeAngle(aim.yaw - facing))
	self:SetPoseParameter("aim_pitch", aim.pitch)
	local net = self.state.net
	net.fighting = fighting
	net.enemy = fighting and enemy or NULL
end

-- Where its gun, at src, points: at the point its eyes aim at, at the range it believes the
-- enemy is.
function ENT:AimedFrom(src)
	local aim = self.state.body.aim
	local eye = self:GetEyePosition()
	local reach = eye:Distance(Vector(aim.at.x, aim.at.y, aim.at.z))
	return (eye + Angle(aim.pitch, aim.yaw, 0):Forward() * reach - src):GetNormalized()
end
