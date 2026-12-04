-- A physics flyer's locomotion, as nextbot2.components' interface: HL2's physics flyer
-- (CAI_BasePhysicsFlyingBot), whole in the binary. Making it adopts the bot's ground locomotion
-- (NextBotGroundLocomotion, which would move the body each tick) by the binary's
-- CLuaNextBotFlight (nextbot2.engine.AdoptFlight), which moves nothing and is never on the ground,
-- and gives the bot a physics box. Each tick its Update hands the binary the box: at HL2's NPC
-- think (THINK_INTERVAL) it works out the velocity it wants (toward where the engine asked it to
-- fly, a PathFollower's or a Lua loco:Approach's, else its order's goal along its course over the
-- map's air nodes, at least its hover height over the floor beneath, off what is near, with its
-- bob, held to its speed and to what its motor can stop from short of where it goes, against the
-- physics environment's gravity as it was when made), and every tick it pushes the box toward it
-- (Simulate and ClampMotorForces). GMod runs no Lua motion controller for a nextbot-type entity,
-- so the push is the binary's own, on the engine's IPhysicsObject. A binary that cannot adopt it
-- has the spawn refused, saying why.
--
--   New(bot, config) -> its locomotion; config: speed (its top), hover (its height over the floor
--     beneath its goal, and the least it keeps), mins and maxs (its box), hull (HULL_*: the air
--     node links it flies), random (draws from 0 to 1: its bob), look(bot) -> where it faces when
--     the engine says nothing (or nil: its way), alarmed(bot) -> whether it has an enemy; its
--     motor, optional: force (what each axis of its push is held to; the base flyer's 3000), turn
--     ({ calm, inspecting, alarmed }: how fast its head may turn, by whom it faces; unheld)
--   Routes(hull) -> the map's air routes for hull (maps/graphs/<map>.ain, read once a map), or nil
--     where the map has none
--   its orders Cmd_FlyTo(p), Cmd_Hover(); its intention's ways to move Pursue, Follow, Precise,
--     Chase, by base_nextbot2's tolerances (nextbot2.extensions.pursuit), a chased target led as
--     TF2's ChasePath leads it; it plans no nav path (PlanFollow, Path nil) and climbs nothing
local error, file, game, physenv, setmetatable            = error, file, game, physenv, setmetatable
local CurTime, FrameTime, IsValid                         = CurTime, FrameTime, IsValid
local FSOLID_NOT_STANDABLE, MOVETYPE_VPHYSICS, SOLID_BBOX = FSOLID_NOT_STANDABLE, MOVETYPE_VPHYSICS, SOLID_BBOX
local NextBot2                                            = nextbot2
local Pursuit                                             = nextbot2.extensions.pursuit
local Geometry                                            = math.geometry
local Graph                                               = nodegraph
module ("nextbot2.locomotion.flight")

-- Its intention's three ways to move, by base_nextbot2's tolerances.
local CHASE, FOLLOW, PRECISE = Pursuit.Mode ("chase"), Pursuit.Mode ("follow"), Pursuit.Mode ("precise")

-- The binary's engine, read as it is used: one a binary did not publish refuses, saying so.
local function Engine ()
	local engine = NextBot2.engine
	if not engine then error ("nextbot2.engine is not loaded: a flyer flies by the binary", 3) end
	return engine
end

-- By map, then hull: its air routes, or false where it has no graph to read.
local routesOf = {}

function Routes (hull)
	local map = game.GetMap ()
	if routesOf.map ~= map then routesOf = { map = map } end
	if routesOf [hull] == nil then
		local data = file.Read ("maps/graphs/" .. map .. ".ain", "GAME")
		local graph = data and Graph.Decode (data)
		routesOf [hull] = graph and Engine ().NodeRoutes (graph, "air", hull) or false
	end
	return routesOf [hull] or nil
end

-- A goal given as a point, or as an entity where it stands.
local function PointOf (goal) return goal.GetPos and goal:GetPos () or goal end

local Locomotor = {}
Locomotor.__index = Locomotor

-- What it keeps, by what each is about:
--   operator        the bot it flies
--   engine_flight   the binary's CLuaNextBotFlight, which flies it
--   config_speed    its top speed
--   config_look     where it faces when the engine says nothing: look(bot)
--   config_alarmed  whether it has an enemy: alarmed(bot)
-- Made each life (the base's Reset); an error where it cannot fly, which refuses the spawn.
function New (bot, config)
	local random = config.random
	local flight = Engine ().AdoptFlight (
		bot,
		{
			speed   = config.speed,
			hover   = config.hover,
			mins    = config.mins,
			maxs    = config.maxs,
			draws   = { random (), random (), random (), random () },
			at      = bot:GetPos (),
			yaw     = bot:GetAngles ().y,
			now     = CurTime (),
			force   = config.force,
			turn    = config.turn,
			gravity = -physenv.GetGravity ().z
		}
	)
	bot:PhysicsInitBox (config.mins, config.maxs)
	bot:SetMoveType (MOVETYPE_VPHYSICS)
	bot:SetSolid (SOLID_BBOX)
	bot:AddSolidFlags (FSOLID_NOT_STANDABLE)
	local phys = bot:GetPhysicsObject ()
	if not IsValid (phys) then error ("no physics object for its box", 2) end
	phys:Wake ()
	flight:SetRoutes (Routes (config.hull))
	return setmetatable (
		{
			operator       = bot,
			engine_flight  = flight,
			config_speed   = config.speed,
			config_look    = config.look,
			config_alarmed = config.alarmed
		},
		Locomotor
	)
end

-- A tick: the binary's flight of its physics box.
function Locomotor:Update (now)
	local bot = self.operator
	local phys = bot:GetPhysicsObject ()
	if not IsValid (phys) then return end
	self.engine_flight:Update (phys, now, FrameTime (), self.config_look (bot), self.config_alarmed (bot))
end

-- Its orders: fly to p (at least its hover height over the floor beneath it), or hold where it is.
function Locomotor:Cmd_FlyTo (p) self.engine_flight:FlyTo (p) end
function Locomotor:Cmd_Hover () self.engine_flight:Hover (self.operator:GetPos ()) end

-- Its intention's three ways to move, as base_nextbot2's answer them ("reached" once it is over
-- its goal within the tolerance, else "moving"), flown: to its goal along its course over the air
-- nodes. A chased target is led as TF2's ChasePath leads it (PredictSubjectPosition: where it will
-- be by the time the flyer gets there, at most Pursuit.LEAD_MAX ahead, at its top speed), and
-- reached once the flyer is over the target itself.
function Locomotor:Pursue (goal, tolerance)
	self:Cmd_FlyTo (goal)
	return self:Arrived (goal, tolerance) and "reached" or "moving"
end

function Locomotor:Follow (goal, tolerance, now)
	return self:Pursue (PointOf (goal), tolerance or FOLLOW.tolerance)
end

function Locomotor:Precise (goal, now) return self:Pursue (PointOf (goal), PRECISE.tolerance) end

function Locomotor:Chase (target, now)
	local at = target:GetPos ()
	local from = self.operator:GetPos ()
	self:Cmd_FlyTo (Pursuit.Lead (at, target:GetVelocity (), Geometry.Distance (from, at), self.config_speed))
	return self:Arrived (at, CHASE.tolerance) and "reached" or "moving"
end

-- Its route is planned as it flies, over air nodes rather than the nav mesh: it plans no nav path
-- ahead and has none to give (nil), and Repath plans its course again at its next think.
function Locomotor:PlanFollow (goal, tolerance, now) return nil end
function Locomotor:Path () return nil end
function Locomotor:Repath () self.engine_flight:Replan () end

-- Whether it is over goal: within `within` of it across the ground, as it hovers above.
function Locomotor:Arrived (goal, within)
	return Geometry.Distance2D (self.operator:GetPos (), goal) <= within
end

-- It climbs nothing (CanClimb), so no climb is begun on it: one asked of it is its caller's
-- mistake.
function Locomotor:Climb () return nil end
function Locomotor:CanClimb () return false end
function Locomotor:Begin (climb) error ("a flyer climbs nothing", 2) end
function Locomotor:EndClimb () end
function Locomotor:Pace (speed, now) self.operator.loco:SetDesiredSpeed (speed) end
function Locomotor:Land (now) end
function Locomotor:Hold (seconds, now) end
