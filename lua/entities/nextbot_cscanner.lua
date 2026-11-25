-- nextbot_cscanner: HL2's city scanner (npc_cscanner) on base_nextbot2. What it does is
-- nextsoldier.behavior.cscanner's (its monitor over a patrol, and the family's follow, attack and
-- evacuate, each answering ShouldFollow, ShouldEvacuate and ShouldAttack); this file is the body
-- those actions drive, their port (cscanner.PORT):
--   flight     NextBot's locomotion walks; a scanner hovers. Gravity off, it is flown by its own
--              velocity each tick toward its goal, at HOVER_HEIGHT over the ground beneath it
--   whom       it inspects the nearest player it sees within INSPECT_RANGE; it fights whoever hurt
--              it within GRUDGE_SECONDS (its Disposition), which its vision settles on as its enemy
--   its flash  a photograph or a blinding flash: its sound, and a white fade for a player facing it
--
-- Not yet tried on a live server: the flight above is the riskiest part (NextBot's ground
-- locomotion may hold a bot to the ground whatever its velocity), and the model's hull, activity
-- and the soundscript names are from memory of HL2's, not read from its files.
AddCSLuaFile()
DEFINE_BASECLASS("base_nextbot2")

ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "City Scanner"
ENT.Category = "NextSoldier"
ENT.Spawnable = true
ENT.AdminOnly = true

-- HL2's sk_scanner_health
ENT.NextBotDefaults = {
	SpawnHealth = 30,
	RagdollOnDeath = false,
}
ENT.LocomotionDefaults = {
	WalkSpeed = 200,
	RunSpeed = 200,
	SprintJumps = false,
}
ENT.BodyDefaults = {
	Model = "models/combine_scanner.mdl",
	-- its half width and height
	CollisionBounds = Vector(14, 14, 28),
	IdleAnimation = ACT_IDLE,
	WalkAnimation = ACT_IDLE,
	RunAnimation = ACT_IDLE,
}

-- How high over the ground beneath its goal it hovers, how fast it flies, and how sharply it slows
-- as it nears its goal (speed per unit of distance left).
local HOVER_HEIGHT, FLY_SPEED, FLY_GAIN = 96, 200, 2.5
-- Whom it inspects: the nearest player it sees within this range.
local INSPECT_RANGE = 1024
-- How long it holds being hurt against whoever did it.
local GRUDGE_SECONDS = 15
-- How far round it looks for a patrol spot on the nav mesh.
local PATROL_RADIUS = 768
-- Its flash: how long a player facing it is whited out, and how squarely they must face it.
local FLASH_FADE, FLASH_FACING = 1.2, 0.5

if CLIENT then return end

local Scanner = nextsoldier.behavior.cscanner

function ENT:Initialize()
	BaseClass.Initialize(self)
	-- refused by its base (no binary): it is being removed
	if not (self.state and self.state.debug) then return end
	Scanner.PORT:Check(self)
	self.loco:SetGravity(0)
	self.grudges = {}
	self.flyGoal = nil
	self.holdAt = self:GetPos()
end

function ENT:InitialAction() return Scanner.ScannerMonitor:New() end

-------------------------------------------------------------------------------
-- Whom it inspects and whom it fights

function ENT:Now() return CurTime() end
function ENT:MaxHealth() return self:GetMaxHealth() end
function ENT:Position() return self:GetPos() end

-- Hostile to whoever hurt it within GRUDGE_SECONDS; else to no one.
function ENT:Disposition(other)
	local at = self.grudges and self.grudges[other]
	if at and CurTime() - at <= GRUDGE_SECONDS then return D_HT, 1 end
	return D_NU, 0
end

function ENT:OnInjured(dmg)
	self.hurtAt = CurTime()
	local attacker = dmg:GetAttacker()
	if IsValid(attacker) and attacker ~= self then self.grudges[attacker] = CurTime() end
	BaseClass.OnInjured(self, dmg)
end

function ENT:HurtSince(t) return self.hurtAt ~= nil and self.hurtAt > t end

function ENT:Enemy()
	local enemy = self.vision:Enemy()
	if IsValid(enemy) and enemy:Health() > 0 then return enemy end
end

function ENT:EnemyPosition()
	local enemy = self:Enemy()
	return enemy and enemy:WorldSpaceCenter()
end

-- The nearest living player it sees within INSPECT_RANGE that it does not fight.
function ENT:Target()
	local here, best, bestDistance = self:GetPos(), nil, INSPECT_RANGE * INSPECT_RANGE
	for _, ply in ipairs(player.GetAll()) do
		if ply:Alive() and self.vision:Visible(ply) and self:Disposition(ply) == D_NU then
			local distance = here:DistToSqr(ply:GetPos())
			if distance <= bestDistance then best, bestDistance = ply, distance end
		end
	end
	return best
end

function ENT:TargetPosition()
	local target = self:Target()
	return target and target:WorldSpaceCenter()
end

-- Its intention's answer: from the innermost action out.
function ENT:Ask(query) return nextsoldier.engine.Query(self, query) end

-------------------------------------------------------------------------------
-- Flight

-- A spot on the nav mesh within PATROL_RADIUS, or nil where there is none.
function ENT:PatrolSpot()
	local areas = navmesh.Find(self:GetPos(), PATROL_RADIUS, 512, 512)
	if #areas == 0 then return nil end
	return areas[math.random(#areas)]:GetRandomPoint()
end

function ENT:FlyTo(p)
	self.flyGoal = Vector(p.x, p.y, p.z or 0)
	self.holdAt = nil
end

function ENT:Hover()
	self.flyGoal = nil
	self.holdAt = self.holdAt or self:GetPos()
end

-- Where it flies now: HOVER_HEIGHT over the ground beneath its goal.
function ENT:FlightPoint()
	local goal = self.flyGoal or self.holdAt or self:GetPos()
	local from = Vector(goal.x, goal.y, math.max(goal.z, self:GetPos().z) + HOVER_HEIGHT)
	local ground = util.TraceLine({ start = from, endpos = from - Vector(0, 0, 4096), mask = MASK_SOLID_BRUSHONLY })
	return Vector(goal.x, goal.y, ground.HitPos.z + HOVER_HEIGHT)
end

function ENT:Fly()
	local delta = self:FlightPoint() - self:GetPos()
	local distance = delta:Length()
	if distance < 1 then
		self.loco:SetVelocity(vector_origin)
	else
		self.loco:SetVelocity(delta:GetNormalized() * math.min(FLY_SPEED, distance * FLY_GAIN))
	end
	local facing = self:Enemy() or self:Target()
	if facing then self:FaceTowards(facing) elseif self.flyGoal then self:FaceTowards(self.flyGoal) end
end

function ENT:Think()
	local result = BaseClass.Think(self)
	if self.state and self.state.debug and self:IsAlive() then self:Fly() end
	return result
end

-------------------------------------------------------------------------------
-- Its flash

function ENT:Flash(who)
	self:EmitSound("NPC_CScanner.TakePhoto")
	if not (IsValid(who) and who:IsPlayer()) then return end
	local toMe = (self:GetPos() - who:EyePos()):GetNormalized()
	if who:GetAimVector():Dot(toMe) >= FLASH_FACING then
		who:ScreenFade(SCREENFADE.IN, Color(255, 255, 255, 220), FLASH_FADE, 0)
	end
end

function ENT:OnDeath()
	local effect = EffectData()
	effect:SetOrigin(self:GetPos())
	util.Effect("Explosion", effect)
end
