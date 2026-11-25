-- nextbot_cscanner: HL2's city scanner (npc_cscanner) on base_nextbot2, from source-sdk-2013's
-- hl2/npc_scanner.cpp and npc_basescanner.cpp. What it does is nextsoldier.behavior.cscanner's (its
-- monitor over a patrol, and the family's follow, attack and evacuate, each answering ShouldFollow,
-- ShouldEvacuate and ShouldAttack); this file is the body those actions drive, their port
-- (cscanner.PORT):
--   flight     NextBot's locomotion walks; HL2's scanner flies (NAV_FLY, MOVETYPE_VPHYSICS). Gravity
--              off, it is flown by its own velocity each tick toward its goal, HOVER_HEIGHT over the
--              ground beneath it (SCANNER_NOSPOTLIGHT_FLY_HEIGHT), at most FLY_SPEED (SCANNER_MAX_SPEED),
--              twice that with an enemy (CNPC_BaseScanner::MoveExecute_Alive)
--   whom       HL2's relationships (hl2_gamerules.cpp): it hates players and rebels and is neutral to
--              the rest; it inspects the nearest player or passive citizen it sees within
--              INSPECT_RANGE that it neither likes nor fights (CNPC_CScanner::BestInspectTarget)
--   its flash  a photograph (NPC_CScanner.TakePhoto) or its attack's (NPC_CScanner.AttackFlash),
--              each whiting out a player facing it in clear sight (CNPC_CScanner::BlindFlashTarget)
--   health     sk_scanner_health, as HL2 reads it
--
-- Not yet tried on a live server: the flight above is the riskiest part (NextBot's ground
-- locomotion may hold a bot to the ground whatever its velocity), and its centred hull is not one
-- the base's (on its feet) was written for. Dying, HL2's scanner dive-bombs and breaks into gibs;
-- this one bursts.
AddCSLuaFile()
DEFINE_BASECLASS("base_nextbot2")

ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "City Scanner"
ENT.Category = "NextSoldier"
ENT.Spawnable = true
ENT.AdminOnly = true

ENT.NextBotDefaults = {
	-- sk_scanner_health's in its place, where the server has one (OnProfile)
	SpawnHealth = 30,
	RagdollOnDeath = false,
}
ENT.LocomotionDefaults = {
	WalkSpeed = 250,
	RunSpeed = 250,
	SprintJumps = false,
}
ENT.BodyDefaults = {
	Model = "models/combine_scanner.mdl",
	IdleAnimation = ACT_IDLE,
	WalkAnimation = ACT_IDLE,
	RunAnimation = ACT_IDLE,
}

-- HULL_TINY_CENTERED (ai_hull.cpp): about its middle, not on its feet as the base's.
local HULL_MINS, HULL_MAXS = Vector(-8, -8, -4), Vector(8, 8, 4)
-- How high over the ground beneath its goal it hovers, how fast it flies, and how sharply it slows
-- as it nears its goal (speed per unit of distance left: this port's own).
local HOVER_HEIGHT, FLY_SPEED, FLY_GAIN = 72, 250, 2.5
-- Whom it inspects: within SCANNER_CIT_INSPECT_FLY_DIST.
local INSPECT_RANGE = 1500
-- Its flash: how far off a player's eyes must face it (dot), how bright it whites them out at most
-- (SCANNER_FLASH_MAX_VALUE, scaled by that dot), for how long, and held how long.
local FLASH_FACING, FLASH_MAX, FLASH_FADE, FLASH_HOLD = 0.5, 240, 3, 0.5

function ENT:_Hull() return HULL_MINS, HULL_MAXS end

if CLIENT then return end

local Scanner = nextsoldier.behavior.cscanner

function ENT:OnProfile()
	local health = GetConVar("sk_scanner_health")
	if health and health:GetInt() > 0 then self.NextBotDefaults.SpawnHealth = health:GetInt() end
end

function ENT:Initialize()
	BaseClass.Initialize(self)
	-- refused by its base (no binary): it is being removed
	if not (self.state and self.state.debug) then return end
	Scanner.PORT:Check(self)
	self.loco:SetGravity(0)
	self.flyGoal = nil
	self.holdAt = self:GetPos()
end

function ENT:InitialAction() return Scanner.ScannerMonitor:New() end

-------------------------------------------------------------------------------
-- Whom it inspects and whom it fights

function ENT:Now() return CurTime() end
function ENT:Random() return math.random() end
function ENT:MaxHealth() return self:GetMaxHealth() end
function ENT:Position() return self:GetPos() end

-- HL2's: CLASS_SCANNER hates CLASS_PLAYER and CLASS_CITIZEN_REBEL and is neutral to the rest
-- (players ignored while ai_ignoreplayers is on).
function ENT:Disposition(other)
	if other:IsPlayer() then
		if GetConVar("ai_ignoreplayers"):GetBool() then return D_NU, 0 end
		return D_HT, 0
	end
	if other:IsNPC() and other:Classify() == CLASS_CITIZEN_REBEL then return D_HT, 0 end
	return D_NU, 0
end

function ENT:OnInjured(dmg)
	self.hurtAt = CurTime()
	local attacker = dmg:GetAttacker()
	self.hurtFrom = IsValid(attacker) and attacker ~= self and attacker:WorldSpaceCenter() or dmg:GetDamagePosition()
	BaseClass.OnInjured(self, dmg)
end

function ENT:HurtSince(t) return self.hurtAt ~= nil and self.hurtAt > t end
function ENT:HurtFrom() return self.hurtFrom end

function ENT:Enemy()
	local enemy = self.vision:Enemy()
	if IsValid(enemy) and enemy:Health() > 0 then return enemy end
end

function ENT:EnemyPosition()
	local enemy = self:Enemy()
	return enemy and enemy:WorldSpaceCenter()
end

-- Whom HL2's scanner inspects: a player or a passive citizen, alive, targetable and in sight.
local function Inspectable(ent)
	if not (ent:IsPlayer() or (ent:IsNPC() and ent:Classify() == CLASS_CITIZEN_PASSIVE)) then return false end
	return ent:Health() > 0 and not ent:IsFlagSet(FL_NOTARGET)
end

-- The nearest it sees within INSPECT_RANGE, by its eyes, that it neither likes nor fights: found
-- once a tick, which its actions and its flight each ask.
function ENT:Target()
	local now = CurTime()
	if self.targetAt ~= now then self.target, self.targetAt = self:FindTarget(), now end
	if IsValid(self.target) then return self.target end
end

function ENT:FindTarget()
	local here = self:WorldSpaceCenter()
	local best, bestDistance = nil, INSPECT_RANGE * INSPECT_RANGE
	for _, ent in ipairs(ents.FindInSphere(here, INSPECT_RANGE)) do
		if ent ~= self and Inspectable(ent) and self.vision:Visible(ent) and self:Disposition(ent) == D_NU then
			local distance = here:DistToSqr(ent:EyePos())
			if distance < bestDistance then best, bestDistance = ent, distance end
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

-- A spot on the nav mesh near it, or nil where there is none.
local PATROL_RADIUS = 768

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
	local enemy = self:Enemy()
	local top = enemy and FLY_SPEED * 2 or FLY_SPEED
	if distance < 1 then
		self.loco:SetVelocity(vector_origin)
	else
		self.loco:SetVelocity(delta:GetNormalized() * math.min(top, distance * FLY_GAIN))
	end
	local facing = enemy or self:Target()
	if facing then self:FaceTowards(facing) elseif self.flyGoal then self:FaceTowards(self.flyGoal) end
end

function ENT:Think()
	local result = BaseClass.Think(self)
	if self.state and self.state.debug and self:IsAlive() then self:Fly() end
	return result
end

-------------------------------------------------------------------------------
-- Its flash

-- A player facing it, nothing opaque between, whited out by how squarely they face it.
function ENT:Blind(who)
	if not (IsValid(who) and who:IsPlayer()) then return end
	local eyes = who:EyePos()
	local facing = who:GetAimVector():Dot((self:GetPos() - eyes):GetNormalized())
	if facing <= FLASH_FACING then return end
	local tr = util.TraceLine({ start = self:GetPos(), endpos = eyes, mask = MASK_OPAQUE, filter = { self, who } })
	if tr.StartSolid or tr.Fraction < 1 then return end
	who:ScreenFade(SCREENFADE.IN, Color(255, 255, 255, FLASH_MAX * facing), FLASH_FADE, FLASH_HOLD)
end

function ENT:Photograph(who)
	self:EmitSound("NPC_CScanner.TakePhoto")
	self:Blind(who)
end

function ENT:Flash(who)
	self:EmitSound("NPC_CScanner.AttackFlash")
	self:Blind(who)
end

function ENT:OnDeath()
	self:EmitSound("NPC_CScanner.Die")
	local effect = EffectData()
	effect:SetOrigin(self:GetPos())
	util.Effect("Explosion", effect)
end
