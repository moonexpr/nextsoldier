-- nextbot_cscanner on the server (shared.lua says what it is): its locomotion, FlightLocomotor,
-- and the port its actions (behavior.lua) drive it by.
--   its locomotion  ENT.Components.locomotion, nextbot2.components' interface: HL2's physics flyer
--                   (CAI_BasePhysicsFlyingBot, air_traversal.flight), a physics box
--                   (VPhysicsInitNormal (SOLID_BBOX, FSOLID_NOT_STANDABLE)) pushed toward the
--                   velocity it wants by Simulate and ClampMotorForces' push. GMod runs no Lua
--                   motion controller for a nextbot-type entity (PhysicsSimulate is never called:
--                   the Wine smoke run's), so the locomotion's Update, which the base calls each
--                   tick while it lives, applies that push over the tick itself; and at HL2's NPC
--                   think its flight movement update steers that velocity toward its goal,
--                   HOVER_HEIGHT over the ground beneath it (SCANNER_NOSPOTLIGHT_FLY_HEIGHT), off
--                   what is near, with its bob, held to FLY_SPEED (SCANNER_MAX_SPEED;
--                   MoveExecute_Alive). Its ground locomotion (NextBotGroundLocomotion), which would
--                   move the body each tick, is adopted by the binary's CLuaNextBotFlight
--                   (nextbot2.engine.AdoptFlight) as the locomotion is made: it moves nothing and is
--                   never on the ground, so the physics object alone moves it, and what the engine
--                   asks to steer it (Approach, DriveTo, FaceTowards) it keeps for this flight to
--                   fly by. A binary that cannot adopt it has its spawn refused, saying why
--   its routes      over the map's air nodes (maps/graphs/<map>.ain, read once a map: the nodegraph
--                   feature's or a mapper's), by the links its hull flies (air_traversal.airways);
--                   straight at its goal where it can fly there, or where the map has none
--   whom            HL2's relationships (hl2_gamerules.cpp): it hates players and rebels and is
--                   neutral to the rest; it inspects the nearest player or passive citizen it sees
--                   within INSPECT_RANGE that it neither likes nor fights
--                   (CNPC_CScanner::BestInspectTarget)
--   its flash       a photograph (NPC_CScanner.TakePhoto) or its attack's (NPC_CScanner.AttackFlash),
--                   each whiting out a player facing it in clear sight (CNPC_CScanner::BlindFlashTarget)
--   health          sk_scanner_health, as HL2 reads it
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("shared.lua")
include ("shared.lua")
include ("includes/air_traversal/flight.lua")
include ("includes/air_traversal/airways.lua")
local Scanner = include ("behavior.lua")
DEFINE_BASECLASS ("base_nextbot2")

local Flight   = air_traversal.flight
local Airways  = air_traversal.airways
local Pursuit  = nextbot2.extensions.pursuit
local Geometry = math.geometry

local HULL_MINS, HULL_MAXS = ENT.HULL_MINS, ENT.HULL_MAXS
-- How high over the ground beneath its goal it hovers (and the least height it keeps:
-- MinGroundDist), and how fast it flies.
local HOVER_HEIGHT, FLY_SPEED = 72, 250
-- Whom it inspects: within SCANNER_CIT_INSPECT_FLY_DIST.
local INSPECT_RANGE = 1500
-- Its flash: how far off a player's eyes must face it (dot), how bright it whites them out at most
-- (SCANNER_FLASH_MAX_VALUE, scaled by that dot), for how long, and held how long.
local FLASH_FACING, FLASH_MAX, FLASH_FADE, FLASH_HOLD = 0.5, 240, 3, 0.5
-- Its intention's three ways to move, by base_nextbot2's tolerances (nextbot2.extensions.pursuit).
local CHASE, FOLLOW, PRECISE = Pursuit.Mode ("chase"), Pursuit.Mode ("follow"), Pursuit.Mode ("precise")

-- By map: its air nodes' airways for the scanner's hull, or false where it has no graph to read.
local airwaysOf = {}

local function MapAirways ()
	local map = game.GetMap ()
	if airwaysOf [map] == nil then
		local data = file.Read ("maps/graphs/" .. map .. ".ain", "GAME")
		local graph = data and nodegraph.Decode (data)
		airwaysOf [map] = graph and Airways.New (graph, HULL_TINY_CENTERED) or false
	end
	return airwaysOf [map] or nil
end

local function ToVector (p) return Vector (p.x, p.y, p.z) end

-- A goal given as a point, or as an entity where it stands.
local function PointOf (goal) return goal.GetPos and goal:GetPos () or goal end

-------------------------------------------------------------------------------
-- Its locomotion: HL2's physics flyer, as nextbot2.components' locomotion interface

local FlightLocomotor = {}
FlightLocomotor.__index = FlightLocomotor

-- Its physics body and controller (CAI_BasePhysicsFlyingBot::CreateVPhysics), its ground
-- locomotion adopted by the binary's flight so it moves the body no more, and what its flight
-- keeps, by what each is about:
--   operator       the bot it flies
--   engine_flight  the binary's CLuaNextBotFlight, which keeps what the engine asks to steer it
--   route_goal     where it was ordered to fly (Cmd_FlyTo), or nil
--   route_holdAt   where it was ordered to hold (Cmd_Hover), or nil
--   route_course   its course over the air nodes toward its goal
--   motor_desiredVelocity  the velocity its controller pushes the body toward (HL2's
--                  m_vCurrentVelocity, worked out each think)
--   motor_bobRates its bob's rate on each axis (CNPC_BaseScanner::Spawn's noise mod)
--   motor_banking  how far it leans into its turns
--   motor_headYaw  the yaw its controller turns it to face
--   think_lastAt   when it last worked out the velocity it wants
--   think_nextAt   when it works it out next
-- Made each life (the base's Reset); an error where it cannot fly, which refuses the spawn.
function FlightLocomotor.New (bot)
	local flight = nextbot2.engine.AdoptFlight (bot)
	bot:PhysicsInitBox (HULL_MINS, HULL_MAXS)
	bot:SetMoveType (MOVETYPE_VPHYSICS)
	bot:SetSolid (SOLID_BBOX)
	bot:AddSolidFlags (FSOLID_NOT_STANDABLE)
	local phys = bot:GetPhysicsObject ()
	if not IsValid (phys) then error ("no physics object for its hull", 2) end
	phys:Wake ()
	local now = CurTime ()
	return setmetatable (
		{
			operator              = bot,
			engine_flight         = flight,
			route_goal            = nil,
			route_holdAt          = bot:GetPos (),
			route_course          = Airways.Course (MapAirways ()),
			motor_desiredVelocity = Vector (0, 0, 0),
			motor_bobRates        = Flight.NoiseMod (math.random),
			motor_banking         = Vector (0, 0, 0),
			motor_headYaw         = bot:GetAngles ().y,
			think_lastAt          = now,
			think_nextAt          = now
		},
		FlightLocomotor
	)
end

-- The velocity it wants at HL2's NPC think; its push toward it every tick.
function FlightLocomotor:Update (now)
	if now >= self.think_nextAt then
		self.think_nextAt = now + Flight.THINK_INTERVAL
		self:FlightMovementUpdate (now)
	end
	local phys, dt = self.operator:GetPhysicsObject (), FrameTime ()
	if IsValid (phys) and dt > 0 then self:Push (phys, dt) end
end

-- Its orders: fly to p (HOVER_HEIGHT over the ground beneath it), or hold where it is.
function FlightLocomotor:Cmd_FlyTo (p)
	self.route_goal   = Vector (p.x, p.y, p.z or 0)
	self.route_holdAt = nil
end

function FlightLocomotor:Cmd_Hover ()
	self.route_goal   = nil
	self.route_holdAt = self.route_holdAt or self.operator:GetPos ()
end

-- Where it flies over goal: HOVER_HEIGHT over the ground beneath it.
function FlightLocomotor:FlightPoint (goal)
	local from = Vector (goal.x, goal.y, math.max (goal.z, self.operator:GetPos ().z) + HOVER_HEIGHT)
	local ground = util.TraceLine ({ start = from, endpos = from - Vector (0, 0, 4096), mask = MASK_SOLID_BRUSHONLY })
	return Vector (goal.x, goal.y, ground.HitPos.z + HOVER_HEIGHT)
end

-- What VelocityToAvoidObstacles traces: its hull along the velocity it wants this think (the
-- normal of what it meets, or nil), and down its least height (the fraction at which it meets the
-- ground, or nil).
function FlightLocomotor:Traces (velocity, interval)
	local bot = self.operator
	local pos = bot:GetPos ()
	local ahead = util.TraceEntity (
		{
			start  = pos,
			endpos = pos + velocity * interval,
			mask   = bit.bor (MASK_NPCSOLID, CONTENTS_WATER),
			filter = bot
		},
		bot
	)
	if ahead.Hit then return ahead.HitNormal, nil end
	local down = util.TraceLine (
		{
			start  = pos,
			endpos = pos - Vector (0, 0, HOVER_HEIGHT),
			mask   = bit.bor (MASK_NPCSOLID_BRUSHONLY, CONTENTS_WATER),
			filter = bot
		}
	)
	if down.Hit then return nil, down.Fraction end
	return nil, nil
end

-- Whether its hull flies straight from a to b, nothing in the way.
function FlightLocomotor:Reaches (a, b)
	local trace = util.TraceHull (
		{
			start  = ToVector (a),
			endpos = ToVector (b),
			mins   = HULL_MINS,
			maxs   = HULL_MAXS,
			mask   = MASK_NPCSOLID,
			filter = self.operator
		}
	)
	return not trace.Hit
end

-- Where it steers this think: where the engine asked it to fly (its CLuaNextBotFlight's steering:
-- a PathFollower's, a Lua loco:Approach's), which routes it itself, straight there; else its
-- order's goal or hold, along its course over the air nodes.
function FlightLocomotor:Heading (pos, now)
	local toward = self.engine_flight:Steering ()
	if toward then return self:FlightPoint (toward) end
	local point = self:FlightPoint (self.route_goal or self.route_holdAt or pos)
	return self.route_course:Toward (pos, point, now, function (a, b) return self:Reaches (a, b) end)
end

-- Where its head faces, steering toward `toward`: where the engine asked it to face, else its
-- enemy, else whom it inspects, else its way.
function FlightLocomotor:LookAt (toward)
	local _, face = self.engine_flight:Steering ()
	if face then return face end
	local bot = self.operator
	local facing = bot:Enemy () or bot:Target ()
	return facing and facing:GetPos () or ToVector (toward)
end

-- Each think, the velocity it wants (MoveToTarget, then MoveExecute_Alive's avoiding, bob and
-- limits), and where its head faces (LookAt).
function FlightLocomotor:FlightMovementUpdate (now)
	local bot = self.operator
	local interval = now - self.think_lastAt
	self.think_lastAt = now
	if interval <= 0 then return end
	local enemy = bot:Enemy ()
	local pos = bot:GetPos ()
	local toward = self:Heading (pos, now)
	local velocity, dir = Flight.Steer (self.motor_desiredVelocity, pos, toward, interval)
	velocity = ToVector (velocity)
	self.motor_banking = ToVector (Flight.Banking (dir, bot:GetRight (), velocity:Length (), FLY_SPEED))
	velocity = velocity + ToVector (Flight.Avoid (velocity, self:Traces (velocity, interval)))
	velocity = Flight.Noise (velocity, self.motor_bobRates, now, Flight.NOISE_SCALE)
	local limits = Flight.Limits (FLY_SPEED, enemy ~= nil)
	self.motor_desiredVelocity = ToVector (Flight.Limit (velocity, limits.speed, limits.fall))
	self.motor_headYaw = (self:LookAt (toward) - pos):Angle ().y
	local phys = bot:GetPhysicsObject ()
	if IsValid (phys) then phys:Wake () end
end

-- Its controller's push toward the velocity it wants (Simulate, ClampMotorForces), applied to its
-- physics object over dt: the linear push as world velocity, the angular as its own.
function FlightLocomotor:Push (phys, dt)
	local angles = phys:GetAngles ()
	local linear, angular = Flight.Thrust (
		{
			want            = self.motor_desiredVelocity,
			velocity        = phys:GetVelocity (),
			angles          = { p = angles.p, y = angles.y, r = angles.r },
			angularVelocity = phys:GetAngleVelocity (),
			banking         = self.motor_banking,
			headYaw         = self.motor_headYaw
		},
		dt
	)
	phys:AddVelocity (ToVector (linear) * dt)
	phys:AddAngleVelocity (ToVector (angular) * dt)
end

-- Its intention's three ways to move, as base_nextbot2's answer them ("reached" once it is over
-- its goal within the tolerance, else "moving"), flown: it flies to its goal along its course over
-- the air nodes, and follows no nav path. A chased target is led as TF2's ChasePath leads it
-- (PredictSubjectPosition: where it will be by the time the scanner gets there, at most
-- Pursuit.LEAD_MAX ahead, at its top speed), and reached once the scanner is over the target itself.
function FlightLocomotor:Pursue (goal, tolerance)
	self:Cmd_FlyTo (goal)
	return self:Arrived (goal, tolerance) and "reached" or "moving"
end

function FlightLocomotor:Follow (goal, tolerance, now)
	return self:Pursue (PointOf (goal), tolerance or FOLLOW.tolerance)
end

function FlightLocomotor:Precise (goal, now) return self:Pursue (PointOf (goal), PRECISE.tolerance) end

function FlightLocomotor:Chase (target, now)
	local at = target:GetPos ()
	local lead = Pursuit.Lead (at, target:GetVelocity (), Geometry.Distance (self.operator:GetPos (), at), FLY_SPEED)
	self:Cmd_FlyTo (lead)
	return self:Arrived (at, CHASE.tolerance) and "reached" or "moving"
end

-- Its route is planned as it flies, over air nodes rather than the nav mesh: it plans no nav path
-- ahead and has none to give (nil), and Repath plans its course again at its next think.
function FlightLocomotor:PlanFollow (goal, tolerance, now) return nil end
function FlightLocomotor:Path () return nil end
function FlightLocomotor:Repath () self.route_course:Replan () end

-- Whether it is over goal: within `within` of it across the ground, as it hovers above.
function FlightLocomotor:Arrived (goal, within)
	return Geometry.Distance2D (self.operator:GetPos (), goal) <= within
end

-- It climbs nothing (CanClimb), so no climb is begun on it: one asked of it is its caller's
-- mistake.
function FlightLocomotor:Climb () return nil end
function FlightLocomotor:CanClimb () return false end
function FlightLocomotor:Begin (climb) error ("nextbot_cscanner flies: it climbs nothing", 2) end
function FlightLocomotor:EndClimb () end
function FlightLocomotor:Pace (speed, now) self.operator.loco:SetDesiredSpeed (speed) end
function FlightLocomotor:Land (now) end
function FlightLocomotor:Hold (seconds, now) end

ENT.Components =
{
	locomotion = { make = FlightLocomotor.New }
}

-------------------------------------------------------------------------------
-- The bot

function ENT:OnProfile ()
	local health = GetConVar ("sk_scanner_health")
	if health and health:GetInt () > 0 then self.NextBotDefaults.SpawnHealth = health:GetInt () end
end

function ENT:Initialize ()
	BaseClass.Initialize (self)
	-- refused by its base (no binary, or its flight): it is being removed
	if not (self.state and self.state.debug) then return end
	Scanner.PORT:Check (self)
end

function ENT:InitialAction () return Scanner.ScannerMonitor:New () end

-------------------------------------------------------------------------------
-- Whom it inspects and whom it fights

function ENT:Now () return CurTime () end
function ENT:Random () return math.random () end
function ENT:MaxHealth () return self:GetMaxHealth () end
function ENT:Position () return self:GetPos () end

-- HL2's: CLASS_SCANNER hates CLASS_PLAYER and CLASS_CITIZEN_REBEL and is neutral to the rest
-- (players ignored while ai_ignoreplayers is on).
function ENT:Disposition (other)
	if other:IsPlayer () then
		if GetConVar ("ai_ignoreplayers"):GetBool () then return D_NU, 0 end
		return D_HT, 0
	end
	if other:IsNPC () and other:Classify () == CLASS_CITIZEN_REBEL then return D_HT, 0 end
	return D_NU, 0
end

function ENT:OnInjured (dmg)
	self.hurtAt = CurTime ()
	local attacker = dmg:GetAttacker ()
	self.hurtFrom = IsValid (attacker) and attacker ~= self and attacker:WorldSpaceCenter () or dmg:GetDamagePosition ()
	BaseClass.OnInjured (self, dmg)
end

function ENT:HurtSince (t) return self.hurtAt ~= nil and self.hurtAt > t end
function ENT:HurtFrom () return self.hurtFrom end

function ENT:Enemy ()
	local enemy = self.vision:Enemy ()
	if IsValid (enemy) and enemy:Health () > 0 then return enemy end
end

function ENT:EnemyPosition ()
	local enemy = self:Enemy ()
	return enemy and enemy:WorldSpaceCenter ()
end

-- Whom HL2's scanner inspects: a player or a passive citizen, alive, targetable and in sight.
local function Inspectable (ent)
	if not (ent:IsPlayer () or ent:IsNPC () and ent:Classify () == CLASS_CITIZEN_PASSIVE) then return false end
	return ent:Health () > 0 and not ent:IsFlagSet (FL_NOTARGET)
end

-- The nearest it sees within INSPECT_RANGE, by its eyes, that it neither likes nor fights: found
-- once a tick, which its actions and its flight each ask.
function ENT:Target ()
	local now = CurTime ()
	if self.targetAt ~= now then self.target, self.targetAt = self:FindTarget (), now end
	if IsValid (self.target) then return self.target end
end

function ENT:FindTarget ()
	local here = self:WorldSpaceCenter ()
	local best, bestDistance = nil, INSPECT_RANGE * INSPECT_RANGE
	for _, ent in ipairs (ents.FindInSphere (here, INSPECT_RANGE)) do
		if ent ~= self and Inspectable (ent) and self.vision:Visible (ent) and self:Disposition (ent) == D_NU then
			local distance = here:DistToSqr (ent:EyePos ())
			if distance < bestDistance then best, bestDistance = ent, distance end
		end
	end
	return best
end

function ENT:TargetPosition ()
	local target = self:Target ()
	return target and target:WorldSpaceCenter ()
end

-- Its intention's answer: from the innermost action out.
function ENT:Ask (query) return nextbot2.engine.Query (self, query) end

-------------------------------------------------------------------------------
-- Where it flies: its locomotion's to keep

-- A spot on the nav mesh near it, or nil where there is none.
local PATROL_RADIUS = 768

function ENT:PatrolSpot ()
	local areas = navmesh.Find (self:GetPos (), PATROL_RADIUS, 512, 512)
	if #areas == 0 then return nil end
	return areas [math.random (#areas)]:GetRandomPoint ()
end

-- Its actions' orders (behavior.lua's port), given to its locomotion.
function ENT:FlyTo (p) self.state.loco:Cmd_FlyTo (p) end
function ENT:Hover () self.state.loco:Cmd_Hover () end

-------------------------------------------------------------------------------
-- Its flash

-- A player facing it, nothing opaque between, whited out by how squarely they face it.
function ENT:Blind (who)
	if not (IsValid (who) and who:IsPlayer ()) then return end
	local eyes = who:EyePos ()
	local facing = who:GetAimVector ():Dot ((self:GetPos () - eyes):GetNormalized ())
	if facing <= FLASH_FACING then return end
	local tr = util.TraceLine ({ start = self:GetPos (), endpos = eyes, mask = MASK_OPAQUE, filter = { self, who } })
	if tr.StartSolid or tr.Fraction < 1 then return end
	who:ScreenFade (SCREENFADE.IN, Color (255, 255, 255, FLASH_MAX * facing), FLASH_FADE, FLASH_HOLD)
end

function ENT:Photograph (who)
	self:EmitSound ("NPC_CScanner.TakePhoto")
	self:Blind (who)
end

function ENT:Flash (who)
	self:EmitSound ("NPC_CScanner.AttackFlash")
	self:Blind (who)
end

function ENT:OnDeath ()
	self:EmitSound ("NPC_CScanner.Die")
	local effect = EffectData ()
	effect:SetOrigin (self:GetPos ())
	util.Effect ("Explosion", effect)
end
