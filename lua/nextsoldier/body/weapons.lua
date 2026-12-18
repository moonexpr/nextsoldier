-- The soldiers' own guns (issue #8 L3): HL2's, fired by a NextBot as the
-- body fires (base_nextsoldier's RangeAttack), not DrGBase's weapons. A
-- gun's state is its magazine, as TF2 keeps it on the weapon: it fires at
-- its interval, empties, and reloads for its reload time before firing
-- again.
local error, setmetatable, type = error, setmetatable, type
local deg, atan = math.deg, math.atan
local Geometry = math.geometry
module ("nextsoldier.body.weapons")

local PARTS = { "damage", "bullets", "interval", "clip", "reload", "sound", "tracer", "hold", "spread" }
local SWEP_FIELDS =
{
	damage = "SoldierDamage",
	bullets = "SoldierBullets",
	interval = "SoldierInterval",
	clip = "SoldierClip",
	reload = "SoldierReload",
	sound = "SoldierSound",
	tracer = "SoldierTracer",
	hold = "SoldierHoldType",
	spread = "SoldierSpread"
}

--- Reads one value of a gun's stats. A CS:S weapon, which sets `CStrikeWeapon`, keeps its soldier's
--- stats on itself as `SoldierDamage`, `SoldierClip` and the like, and those are read in its place.
---@param stats table A gun's stats, as `Stats` makes them, or a CS:S weapon.
---@param key string The stat, one of `Stats`' fields.
---@return any value The stat's value, or nil where a CS:S weapon has no field for it.
function Stat (stats, key)
	if stats.CStrikeWeapon then
		local field = SWEP_FIELDS [key]
		return field and stats [field] or nil
	end
	return stats [key]
end

--- Makes a gun's stats, once. A spec missing a field, with a damage that is no number above 0 or a
--- projectile whose speed is no number above 0 is refused with an error, blamed on the caller.
---@param spec table `{ damage, bullets, interval, clip, reload, sound, tracer, hold, spread, projectile? }`:
--- a bullet's damage, a shot's bullets, the seconds between shots, the clip, the seconds of a reload, the
--- fire sound, the tracer, the hold type the body's acts read, the degrees across its cone, and
--- `{ class, speed }` for a gun that throws a projectile in place of a bullet, as HL2's crossbow does.
---@return table stats The stats, the spec's fields alone.
function Stats (spec)
	local stats = {}
	for i = 1, #PARTS do
		local key = PARTS [i]
		if spec [key] == nil then error ("gun stats need " .. key, 2) end
		stats [key] = spec [key]
	end
	if type (stats.damage) ~= "number" or stats.damage <= 0 then error ("a gun's damage is a number above 0", 2) end
	local projectile = spec.projectile
	if projectile ~= nil then
		if not (type (projectile.speed) == "number" and projectile.speed > 0) then error ("a projectile's speed is above 0", 2) end
		stats.projectile = { class = projectile.class, speed = projectile.speed }
	end
	return stats
end

-- The degrees across a cone whose spread (FireBullets' Spread) is s.
local function Cone (s) return 2 * deg (atan (s)) end

--- The stats of the guns soldiers carry, by weapon class: HL2's AR2, SMG, shotgun, pistol, .357 and
--- crossbow. A soldier's body fires a gun whose class is not in it only where the gun carries its
--- stats itself, as a CS:S weapon does (`SoldierDamage` and the rest on the weapon).
-- HL2's guns as DrGBase's NextBots fire them (its SUPPORTED_GUNS: damage,
-- pellets, interval, spread; the crossbow's bolt's damage), which the AI
-- war's balance was set against; HL2's clips, reload times near its reload
-- animations, its fire sounds and tracers.
---@type table
STATS =
{
	weapon_ar2 = Stats ({ damage = 8, bullets = 1, interval = 0.1, clip = 30, reload = 1.6,
		sound = "Weapon_AR2.Single", tracer = "AR2Tracer", hold = "ar2", spread = Cone (0.02) }),
	weapon_smg1 = Stats ({ damage = 4, bullets = 1, interval = 0.065, clip = 45, reload = 1.5,
		sound = "Weapon_SMG1.Single", tracer = "Tracer", hold = "smg", spread = Cone (0.035) }),
	weapon_shotgun = Stats ({ damage = 8, bullets = 7, interval = 1.25, clip = 6, reload = 2.5,
		sound = "Weapon_Shotgun.Single", tracer = "Tracer", hold = "shotgun", spread = Cone (0.1) }),
	weapon_pistol = Stats ({ damage = 5, bullets = 1, interval = 0.75, clip = 18, reload = 1.4,
		sound = "Weapon_Pistol.Single", tracer = "Tracer", hold = "pistol", spread = Cone (0.015) }),
	weapon_357 = Stats ({ damage = 40, bullets = 1, interval = 1.25, clip = 6, reload = 3,
		sound = "Weapon_357.Single", tracer = "Tracer", hold = "revolver", spread = Cone (0.015) }),
	weapon_crossbow = Stats ({ damage = 100, bullets = 1, interval = 1.9, clip = 1, reload = 1.9,
		sound = "Weapon_Crossbow.Single", tracer = "Tracer", hold = "crossbow", spread = 0,
		projectile = { class = "crossbow_bolt", speed = 3500 } })
}

--- Where to aim a projectile so that it meets a moving target, to the first order: the target's place
--- after the projectile's flight time to where it is now.
---@param from table Where the projectile leaves, `{ x, y, z }`.
---@param target table Where the target is, `{ x, y, z }`.
---@param velocity table The target's velocity, `{ x, y, z }`.
---@param speed number The projectile's speed, above 0.
---@return table aim The point to aim at, `{ x, y, z }`.
function Lead (from, target, velocity, speed)
	local flight = Geometry.Distance (from, target) / speed
	return Geometry.Add (target, Geometry.Scale (velocity, flight))
end

--- A gun's magazine: it fires at the gun's interval, empties, and reloads for the gun's reload time
--- before it fires again.
---@class nextsoldier.body.weapons.Magazine
local Magazine_ = {}
Magazine_.__index = Magazine_

--- Makes a full magazine for a gun. Stats whose clip, interval or reload is no number are refused with an
--- error, blamed on the caller.
---@param stats table The gun's stats, as `Stats` makes them, or a CS:S weapon.
---@return nextsoldier.body.weapons.Magazine magazine The magazine.
function Magazine (stats)
	local clip, interval, reload = Stat (stats, "clip"), Stat (stats, "interval"), Stat (stats, "reload")
	if type (clip) ~= "number" or type (interval) ~= "number" or type (reload) ~= "number" then
		error ("a gun needs numeric clip, interval and reload stats", 2)
	end
	return setmetatable ({ stats = stats, rounds = clip, nextShot = nil, reloadedAt = nil }, Magazine_)
end

-- A reload that has run its time fills the magazine.
local function Settle (self, now)
	if self.reloadedAt and now >= self.reloadedAt then
		self.rounds, self.reloadedAt = Stat (self.stats, "clip"), nil
	end
end

--- Whether the magazine is reloading. A reload that has run its time fills it first.
---@param now number The time, in seconds.
---@return boolean reloading True while it reloads.
function Magazine_:Reloading (now)
	Settle (self, now)
	return self.reloadedAt ~= nil
end

--- Whether the gun may fire: it is not reloading, it holds a round, and its interval has passed since
--- the last shot.
---@param now number The time, in seconds.
---@return boolean ready True where it may.
function Magazine_:Ready (now)
	Settle (self, now)
	return self.reloadedAt == nil and self.rounds > 0 and (self.nextShot == nil or now >= self.nextShot)
end

--- Fires a round. The last round starts a reload. Firing a magazine that is not ready is our bug,
--- raised as an error.
---@param now number The time, in seconds.
---@return nil
function Magazine_:Fire (now)
	if not self:Ready (now) then error ("a gun fired when not ready", 2) end
	self.rounds = self.rounds - 1
	self.nextShot = now + Stat (self.stats, "interval")
	if self.rounds == 0 then self.reloadedAt = now + Stat (self.stats, "reload") end
end

--- The rounds left in the magazine.
---@return number rounds How many.
function Magazine_:Rounds () return self.rounds end
