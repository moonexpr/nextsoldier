-- The body's weapons: what it holds, and its own shot (TF2's split: the
-- intention decides, the body fires). Its state is self.state.body's weapons,
-- active and magazines.

local Weapons = nextsoldier.body.weapons
local PlayerBody = nextbot2.body.player_body
local NPCs = nextbot2.npc

-- An enemy's half width its gun must be within to fire (a player's hull).
local AIM_RADIUS = 16
-- A shot is held unless this small a hull reaches the enemy from the muzzle.
local FIRE_HULL = Vector (5, 5, 5)
-- A melee weapon's hold types.
local MELEE_HOLDS =
{
	melee = true,
	melee2 = true,
	knife = true,
	fist = true
}

--- Gives it a weapon of a class, held in its hand and drawn only while it is the one it holds. A gun of
--- `nextsoldier.body.weapons.STATS`, or a CS:S weapon carrying a soldier's stats, gets a magazine.
---@param class string The weapon's class.
---@return Weapon? weapon The weapon, or nil where the class makes none.
function ENT:GiveWeapon (class)
	local weapon = ents.Create (class)
	if not IsValid (weapon) then return nil end
	weapon:SetPos (self:GetPos ())
	weapon:Spawn ()
	-- spawned, a weapon lies ready to be picked up (a physics object and a
	-- pickup trigger): held, it has neither, follows its holder's hand
	-- (bonemerged) and stops no bullet, its holder's or anyone's
	weapon:PhysicsDestroy ()
	weapon:SetMoveType (MOVETYPE_NONE)
	weapon:SetSolid (SOLID_NONE)
	weapon:SetTrigger (false)
	weapon:SetOwner (self)
	weapon:SetParent (self)
	weapon:SetLocalPos (vector_origin)
	weapon:SetLocalAngles (angle_zero)
	weapon:AddEffects (EF_BONEMERGE)
	weapon:SetNoDraw (true)
	local body = self.state.body
	body.weapons [class] = weapon
	local stats = weapon.SoldierDamage and weapon or Weapons.STATS [class]
	if stats then body.magazines [weapon] = Weapons.Magazine (stats) end
	self:_CacheMuzzle (weapon)
	return weapon
end

-- A weapon a soldier holds is no one else's to pick up.
hook.Add ("PlayerCanPickupWeapon", "base_nextsoldier", function (_, weapon)
	local holder = weapon:GetOwner ()
	if IsValid (holder) and NPCs [holder] then return false end
end)

--- Its weapons by class, as DrGBase's contract has them.
---@return table weapons Each valid weapon by its class, a new table.
function ENT:GetWeapons ()
	local held = {}
	for class, weapon in pairs (self.state.body.weapons) do
		if IsValid (weapon) then held [class] = weapon end
	end
	return held
end

--- The weapon it holds.
---@return Weapon? weapon The weapon, or nil for none.
function ENT:GetActiveWeapon () return self.state.body.active end

--- Makes a weapon the one it holds, showing it and hiding the one before. The class hears
--- `OnWeaponChange`, and its ranges are read again. A weapon it does not have, or already holds, is
--- left alone.
---@param weapon Weapon|string The weapon, or the class of one it has.
---@return nil
function ENT:SelectWeapon (weapon)
	local body = self.state.body
	if isstring (weapon) then weapon = body.weapons [weapon] end
	if not IsValid (weapon) or weapon == body.active then return end
	local old = body.active
	if IsValid (old) then old:SetNoDraw (true) end
	weapon:SetNoDraw (false)
	body.active = weapon
	self:OnWeaponChange (old, weapon)
	self:ReadRanges ()
end

--- Takes a weapon away and removes it. Taking the one it holds leaves it holding none.
---@param class string The weapon's class.
---@return nil
function ENT:RemoveWeapon (class)
	local body = self.state.body
	local weapon = body.weapons [class]
	body.weapons [class] = nil
	if weapon == body.active then body.active = nil end
	if IsValid (weapon) then weapon:Remove () end
end

--- A gun's projectile, read from its magazine's stats.
---@param weapon Weapon? The gun.
---@return table? projectile `{ class, speed }`, or nil for a gun of bullets or no gun of its own.
function ENT:ProjectileOf (weapon)
	local magazine = IsValid (weapon) and self.state.body.magazines [weapon]
	return magazine and Weapons.Stat (magazine.stats, "projectile") or nil
end

--- Whether a weapon is a melee weapon, by its hold type.
---@param weapon Weapon? The weapon.
---@return boolean melee True for a valid weapon held as `melee`, `melee2`, `knife` or `fist`.
function ENT:IsMeleeWeapon (weapon)
	return IsValid (weapon) and MELEE_HOLDS [weapon:GetHoldType ()] == true
end

--- Fires one shot of its gun, as a player's is fired, when the magazine is ready, its aim is on the enemy
--- and its line of fire is clear: from the muzzle, its bullets by `Shoot` or its projectile by
--- `Throw`, with the gun's sound, its flash and the hold type's firing gesture. The last round plays a
--- reload. A weapon with no magazine of its own is not fired.
---@param enemy Entity The enemy.
---@param weapon Weapon? The gun.
---@return boolean? fired True when a shot left the gun, else nil.
function ENT:RangeAttack (enemy, weapon)
	if not IsValid (weapon) then return end
	local body = self.state.body
	local magazine = body.magazines [weapon]
	if not magazine then return end
	local now = CurTime ()
	if not magazine:Ready (now) then return end
	self:FaceTowards (enemy)
	local aim = body.aim
	local aimed = aim.at and PlayerBody.Aimed (self:GetEyePosition (), aim.at, AIM_RADIUS, aim.pitch, aim.yaw)
	if not aimed then return end
	local muzzle = self.state.cache.muzzles [weapon]
	local src = muzzle and weapon:GetAttachment (muzzle).Pos or self:GetEyePosition ()
	if not self:LineOfFire (src, enemy, weapon) then return end
	magazine:Fire (now)
	local stats = magazine.stats
	if Weapons.Stat (stats, "projectile") then
		self:Throw (stats, src, enemy)
	else
		self:Shoot (stats, src, enemy, weapon)
	end
	weapon:EmitSound (Weapons.Stat (stats, "sound"))
	weapon:MuzzleFlash ()
	self:AddGesture (self:GetHoldAct ("ACT_HL2MP_GESTURE_RANGE_ATTACK_"), true)
	-- the last round: it reloads, the hold type's reload played
	if magazine:Reloading (now) then self:AddGesture (self:GetHoldAct ("ACT_HL2MP_GESTURE_RELOAD_"), true) end
	return true
end

--- Whether a shot from a point reaches the enemy before anything else, traced with a small hull as
--- DrGBase's soldiers check before firing. A wall or a teammate in the way holds the shot.
---@param src Vector Where the shot leaves.
---@param enemy Entity The enemy.
---@param weapon Weapon The gun, which the trace passes through.
---@return boolean clear True where the enemy is the first thing hit.
function ENT:LineOfFire (src, enemy, weapon)
	local tr = util.TraceHull ({ start = src, endpos = enemy:WorldSpaceCenter (), mins = -FIRE_HULL, maxs = FIRE_HULL,
		mask = MASK_SHOT, filter = { self, weapon } })
	return tr.Entity == enemy
end

--- Fires a gun's projectile, as HL2's crossbow fires its bolt, along its aim, which leads the enemy. The
--- soldier owns the projectile, so the hit is its own.
---@param stats table The gun's stats, as `nextsoldier.body.weapons.Stats` makes them.
---@param src Vector Where the projectile leaves.
---@param enemy Entity The enemy.
---@return nil
function ENT:Throw (stats, src, enemy)
	local projectile = Weapons.Stat (stats, "projectile")
	local dir = self:AimedFrom (src)
	local thrown = ents.Create (projectile.class)
	thrown:SetPos (src)
	thrown:SetAngles (dir:Angle ())
	thrown:SetOwner (self)
	thrown:Fire ("SetDamage", tostring (Weapons.Stat (stats, "damage")))
	thrown:Spawn ()
	thrown:SetVelocity (dir * projectile.speed)
end

--- Fires a gun's bullets along its aim, within its spread. The gun is the inflictor, as a player's shot
--- is, which the kill feed's icon reads.
---@param stats table The gun's stats, as `nextsoldier.body.weapons.Stats` makes them.
---@param src Vector Where the bullets leave.
---@param enemy Entity The enemy.
---@param weapon Weapon The gun, which the bullets pass through.
---@return nil
function ENT:Shoot (stats, src, enemy, weapon)
	local spread = math.tan (math.rad (Weapons.Stat (stats, "spread") / 2))
	self:FireBullets (
		{
			Attacker = self,
			Damage = Weapons.Stat (stats, "damage"),
			Num = Weapons.Stat (stats, "bullets"),
			Src = src,
			Dir = self:AimedFrom (src),
			Spread = Vector (spread, spread, 0),
			Tracer = 1,
			TracerName = Weapons.Stat (stats, "tracer"),
			IgnoreEntity = weapon,
			-- struck by its gun, as a player's shot is (the kill feed's icon)
			Callback = function (_, _, dmg) dmg:SetInflictor (weapon) end
		}
	)
end

--- A melee strike, of which the base has none: a class strikes in `OnMeleeAttack`.
---@param enemy Entity The enemy.
---@param weapon Weapon The melee weapon.
---@return nil
function ENT:MeleeAttack (enemy, weapon) end
