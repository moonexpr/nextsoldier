-- nextbot_cscanner: HL2's city scanner (npc_cscanner) on base_nextbot2, from source-sdk-2013's
-- hl2/npc_scanner.cpp and npc_basescanner.cpp. What it does is nextsoldier.behavior.cscanner's (its
-- monitor over a patrol, and the family's follow, attack and evacuate, each answering ShouldFollow,
-- ShouldEvacuate and ShouldAttack); this file is the body those actions drive, their port
-- (cscanner.PORT):
--   flight     HL2's physics flyer (CAI_BasePhysicsFlyingBot, nextsoldier.locomotion.flight): a
--              physics box (VPhysicsInitNormal (SOLID_BBOX, FSOLID_NOT_STANDABLE)) pushed toward the
--              velocity it wants by Simulate and ClampMotorForces' push. GMod runs no Lua motion
--              controller for a nextbot-type entity (PhysicsSimulate is never called: the Wine
--              smoke run's), so each think applies that push over the tick itself (Push); and each
--              think that velocity is steered toward its goal,
--              HOVER_HEIGHT over the ground beneath it (SCANNER_NOSPOTLIGHT_FLY_HEIGHT), off what is
--              near, with its bob, and held to FLY_SPEED (SCANNER_MAX_SPEED; MoveExecute_Alive)
--   routes     over the map's air nodes (maps/graphs/<map>.ain, read once a map: the nodegraph
--              feature's or a mapper's), by the links its hull flies (nextsoldier.locomotion.airways);
--              straight at its goal where it can fly there, or where the map has none
--   whom       HL2's relationships (hl2_gamerules.cpp): it hates players and rebels and is neutral to
--              the rest; it inspects the nearest player or passive citizen it sees within
--              INSPECT_RANGE that it neither likes nor fights (CNPC_CScanner::BestInspectTarget)
--   its flash  a photograph (NPC_CScanner.TakePhoto) or its attack's (NPC_CScanner.AttackFlash),
--              each whiting out a player facing it in clear sight (CNPC_CScanner::BlindFlashTarget)
--   health     sk_scanner_health, as HL2 reads it
--
-- Its ground locomotion (NextBotGroundLocomotion), which would move the body each tick, is taken
-- over by the binary's CLuaNextBotFlight (engine.NextBotLocomotion), which moves nothing and is
-- never on the ground, so the physics object alone moves it. Not yet tried on a live server; its
-- centred hull is not one the base's (on its feet) was written for. Dying, HL2's scanner dive-bombs
-- and breaks into gibs; this one bursts.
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
-- How high over the ground beneath its goal it hovers (and the least height it keeps:
-- MinGroundDist), and how fast it flies.
local HOVER_HEIGHT, FLY_SPEED = 72, 250
-- Whom it inspects: within SCANNER_CIT_INSPECT_FLY_DIST.
local INSPECT_RANGE = 1500
-- Its flash: how far off a player's eyes must face it (dot), how bright it whites them out at most
-- (SCANNER_FLASH_MAX_VALUE, scaled by that dot), for how long, and held how long.
local FLASH_FACING, FLASH_MAX, FLASH_FADE, FLASH_HOLD = 0.5, 240, 3, 0.5

function ENT:_Hull() return HULL_MINS, HULL_MAXS end

-- A flyer never crouches; the native body's frame still takes a crouch inside the hull (more than
-- nothing, less than its top), which a player's 36 over a hull 4 high is not.
ENT.CrouchHeight = HULL_MAXS.z / 2

if CLIENT then return end

local Scanner = nextsoldier.behavior.cscanner
local Flight = nextsoldier.locomotion.flight
local Airways = nextsoldier.locomotion.airways

-- By map: its air nodes' airways for the scanner's hull, or false where it has no graph to read.
local airwaysOf = {}

local function MapAirways()
	local map = game.GetMap()
	if airwaysOf[map] == nil then
		local data = file.Read("maps/graphs/" .. map .. ".ain", "GAME")
		local graph = data and nodegraph.Decode(data)
		airwaysOf[map] = graph and Airways.New(graph, HULL_TINY_CENTERED) or false
	end
	return airwaysOf[map] or nil
end

function ENT:OnProfile()
	local health = GetConVar("sk_scanner_health")
	if health and health:GetInt() > 0 then self.NextBotDefaults.SpawnHealth = health:GetInt() end
end

function ENT:Initialize()
	BaseClass.Initialize(self)
	-- refused by its base (no binary): it is being removed
	if not (self.state and self.state.debug) then return end
	Scanner.PORT:Check(self)
	local flies, why = self:SetupFlight()
	if not flies then
		ErrorNoHalt("nextbot_cscanner: " .. why .. "; removed\n")
		SafeRemoveEntityDelayed(self, 0)
	end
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

-- Its physics body and controller (CAI_BasePhysicsFlyingBot::CreateVPhysics), its ground
-- locomotion taken over so it moves the body no more, and what its flight keeps: the velocity it
-- wants, its bob (CNPC_BaseScanner::Spawn's), its banking and where it faces. False and why where
-- it cannot fly.
function ENT:SetupFlight()
	local taken, why = pcall(nextsoldier.engine.NextBotLocomotion, self)
	if not taken then return false, "its locomotion was refused: " .. tostring(why) end
	self:PhysicsInitBox(HULL_MINS, HULL_MAXS)
	self:SetMoveType(MOVETYPE_VPHYSICS)
	self:SetSolid(SOLID_BBOX)
	self:AddSolidFlags(FSOLID_NOT_STANDABLE)
	local phys = self:GetPhysicsObject()
	if not IsValid(phys) then return false, "no physics object for its hull" end
	phys:Wake()
	self.flyGoal, self.holdAt = nil, self:GetPos()
	self.course = Airways.Course(MapAirways())
	self.flight = {
		velocity = Vector(0, 0, 0),
		mod = Flight.NoiseMod(math.random),
		banking = Vector(0, 0, 0),
		headYaw = self:GetAngles().y,
		at = CurTime(),
	}
	return true
end

-- Where it flies now: HOVER_HEIGHT over the ground beneath its goal.
function ENT:FlightPoint()
	local goal = self.flyGoal or self.holdAt or self:GetPos()
	local from = Vector(goal.x, goal.y, math.max(goal.z, self:GetPos().z) + HOVER_HEIGHT)
	local ground = util.TraceLine({ start = from, endpos = from - Vector(0, 0, 4096), mask = MASK_SOLID_BRUSHONLY })
	return Vector(goal.x, goal.y, ground.HitPos.z + HOVER_HEIGHT)
end

-- What VelocityToAvoidObstacles traces: its hull along the velocity it wants this think (the
-- normal of what it meets, or nil), and down its least height (the fraction at which it meets the
-- ground, or nil).
function ENT:FlightTraces(velocity, interval)
	local pos = self:GetPos()
	local ahead = util.TraceEntity({ start = pos, endpos = pos + velocity * interval,
		mask = bit.bor(MASK_NPCSOLID, CONTENTS_WATER), filter = self }, self)
	if ahead.Hit then return ahead.HitNormal, nil end
	local down = util.TraceLine({ start = pos, endpos = pos - Vector(0, 0, HOVER_HEIGHT),
		mask = bit.bor(MASK_NPCSOLID_BRUSHONLY, CONTENTS_WATER), filter = self })
	if down.Hit then return nil, down.Fraction end
	return nil, nil
end

local function ToVector(p) return Vector(p.x, p.y, p.z) end

-- Whether its hull flies straight from a to b, nothing in the way.
function ENT:Reaches(a, b)
	return not util.TraceHull({ start = ToVector(a), endpos = ToVector(b), mins = HULL_MINS, maxs = HULL_MAXS,
		mask = MASK_NPCSOLID, filter = self }).Hit
end

-- Each think, the velocity it wants (MoveToTarget, then MoveExecute_Alive's avoiding, bob and
-- limits), and where its head faces: its enemy, whom it inspects, else its way.
function ENT:Fly()
	local flight, now = self.flight, CurTime()
	local interval = now - flight.at
	flight.at = now
	if interval <= 0 then return end
	local enemy = self:Enemy()
	local pos = self:GetPos()
	local toward = self.course:Toward(pos, self:FlightPoint(), now, function(a, b) return self:Reaches(a, b) end)
	local velocity, dir = Flight.Steer(flight.velocity, pos, toward, interval)
	velocity = ToVector(velocity)
	flight.banking = ToVector(Flight.Banking(dir, self:GetRight(), velocity:Length(), FLY_SPEED))
	velocity = velocity + ToVector(Flight.Avoid(velocity, self:FlightTraces(velocity, interval)))
	velocity = Flight.Noise(velocity, flight.mod, now, Flight.NOISE_SCALE)
	local limits = Flight.Limits(FLY_SPEED, enemy ~= nil)
	flight.velocity = ToVector(Flight.Limit(velocity, limits.speed, limits.fall))
	local facing = enemy or self:Target()
	local look = facing and facing:GetPos() or ToVector(toward)
	flight.headYaw = (look - pos):Angle().y
	local phys = self:GetPhysicsObject()
	if IsValid(phys) then phys:Wake() end
end

-- Its controller's push toward the velocity it wants (Simulate, ClampMotorForces), applied to its
-- physics object over dt: the linear push as world velocity, the angular as its own.
function ENT:Push(phys, dt)
	local flight = self.flight
	local angles = phys:GetAngles()
	local linear, angular = Flight.Thrust({
		want = flight.velocity,
		velocity = phys:GetVelocity(),
		angles = { p = angles.p, y = angles.y, r = angles.r },
		angularVelocity = phys:GetAngleVelocity(),
		banking = flight.banking,
		headYaw = flight.headYaw,
	}, dt)
	phys:AddVelocity(ToVector(linear) * dt)
	phys:AddAngleVelocity(ToVector(angular) * dt)
end

function ENT:Think()
	local result = BaseClass.Think(self)
	if self.flight and self:IsAlive() then
		-- the velocity it wants at HL2's NPC think; its push toward it every tick
		local now = CurTime()
		if now >= (self.flight.thinkAt or 0) then
			self.flight.thinkAt = now + Flight.THINK_INTERVAL
			self:Fly()
		end
		local phys, dt = self:GetPhysicsObject(), FrameTime()
		if IsValid(phys) and dt > 0 then self:Push(phys, dt) end
	end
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
