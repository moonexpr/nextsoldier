-- A physics flyer's locomotion, as nextbot2.components' interface: HL2's physics flyer
-- (CAI_BasePhysicsFlyingBot), whole in the binary. Making it adopts the bot's ground locomotion
-- (NextBotGroundLocomotion, which would move the body each tick) by the binary's
-- CLuaNextBotFlight (nextbot2.engine.SetupFlight), which moves nothing and is never on the ground,
-- and gives the bot a physics box. Each tick its Update hands the binary the box: at HL2's NPC
-- think (THINK_INTERVAL) it works out the velocity it wants (toward where the engine asked it to
-- fly, a PathFollower's or a Lua loco:Approach's, else its order's goal along its course over the
-- map's air nodes, at least its hover height over the floor beneath, off what is near, with its
-- bob, held to its speed and to what its motor can stop from short of where it goes, against the
-- physics environment's gravity as it was when made), and every tick it pushes the box toward it
-- (Simulate and ClampMotorForces). GMod runs no Lua motion controller for a nextbot-type entity,
-- so the push is the binary's own, on the engine's IPhysicsObject. A binary that cannot adopt it
-- has the spawn refused, saying why.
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

--- The map's air routes for a hull, read from `maps/graphs/<map>.ain` once a map and hull. An error is
--- raised where the map has a node graph and the binary is not loaded.
---@param hull number The hull whose air node links are flown (`HULL_*`).
---@return userdata|nil routes The routes' handle, or nil where the map has no node graph.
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

--- A physics flyer's locomotion, the binary's flight of its physics box. It answers the locomotion
--- interface of `nextbot2.components`, plans no nav path and climbs nothing.
---@class nextbot2.locomotion.flight.Locomotor
local Locomotor = {}
Locomotor.__index = Locomotor

-- What it keeps, by what each is about:
--   operator        the bot it flies
--   engine_flight   the binary's CLuaNextBotFlight, which flies it
--   config_speed    its top speed
--   config_look     where it faces when the engine says nothing: look(bot)
--   config_alarmed  whether it has an enemy: alarmed(bot)
-- Made each life (the base's Reset); an error where it cannot fly, which refuses the spawn.
--- Makes the bot's flight locomotion, each life: it adopts the bot's ground locomotion by the binary's
--- flyer (`nextbot2.engine.SetupFlight`) and gives the bot a physics box. An error is raised where
--- the binary cannot fly it, which refuses the spawn.
---@param bot NextBot The flyer.
---@param config table `speed`, its top speed; `hover`, its height over the floor beneath its goal,
--- and the least it keeps; `mins` and `maxs`, its box; `hull` (`HULL_*`), the air node links it
--- flies; `random`, a function drawing from 0 to 1, for its bob; `look (bot)`, where it faces when
--- the engine says nothing, or nil for its way; `alarmed (bot)`, whether it has an enemy; and,
--- optional, `force`, what each axis of its push is held to (3000 where not given), and `turn`,
--- `{ calm, inspecting, alarmed }`, how fast its head may turn by what it faces.
---@return nextbot2.locomotion.flight.Locomotor locomotion The flyer's locomotion.
function New (bot, config)
	local random = config.random
	local flight = Engine ().SetupFlight (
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

--- Flies the physics box a tick, toward the velocity the binary works out at each of HL2's NPC
--- thinks. It does nothing while the bot has no physics object.
---@param now number The time, in seconds.
---@return nil
function Locomotor:Update (now)
	local bot = self.operator
	local phys = bot:GetPhysicsObject ()
	if not IsValid (phys) then return end
	self.engine_flight:Update (phys, now, FrameTime (), self.config_look (bot), self.config_alarmed (bot))
end

--- Orders it to fly to a point, at least its hover height over the floor beneath it.
---@param p Vector Where it flies.
---@return nil
function Locomotor:Cmd_FlyTo (p) self.engine_flight:FlyTo (p) end
--- Orders it to hold where it is.
---@return nil
function Locomotor:Cmd_Hover () self.engine_flight:Hover (self.operator:GetPos ()) end

-- Its intention's three ways to move, as base_nextbot2's answer them ("reached" once it is over
-- its goal within the tolerance, else "moving"), flown: to its goal along its course over the air
-- nodes. A chased target is led as TF2's ChasePath leads it (PredictSubjectPosition: where it will
-- be by the time the flyer gets there, at most Pursuit.LEAD_MAX ahead, at its top speed), and
-- reached once the flyer is over the target itself.
--- Flies toward a point, as each of its ways to move does.
---@param goal Vector Where it flies.
---@param tolerance number How near across the ground counts, in units.
---@return string status `"reached"` once it is over the goal within `tolerance`, else `"moving"`.
function Locomotor:Pursue (goal, tolerance)
	self:Cmd_FlyTo (goal)
	return self:Arrived (goal, tolerance) and "reached" or "moving"
end

--- Flies toward a goal that stands, by `base_nextbot2`'s follow tolerance where none is given.
---@param goal Vector|Entity A point, or an entity where it stands.
---@param tolerance? number How near across the ground counts, in units.
---@param now number The time, in seconds.
---@return string status `"reached"` or `"moving"`.
function Locomotor:Follow (goal, tolerance, now)
	return self:Pursue (PointOf (goal), tolerance or FOLLOW.tolerance)
end

--- Flies to a spot to stop over exactly, by `base_nextbot2`'s precise tolerance.
---@param goal Vector|Entity A point, or an entity where it stands.
---@param now number The time, in seconds.
---@return string status `"reached"` or `"moving"`.
function Locomotor:Precise (goal, now) return self:Pursue (PointOf (goal), PRECISE.tolerance) end

--- Chases a moving target, leading it at its top speed, and is reached once it is over the target
--- itself.
---@param target Entity The target.
---@param now number The time, in seconds.
---@return string status `"reached"` or `"moving"`.
function Locomotor:Chase (target, now)
	local at = target:GetPos ()
	local from = self.operator:GetPos ()
	self:Cmd_FlyTo (Pursuit.Lead (at, target:GetVelocity (), Geometry.Distance (from, at), self.config_speed))
	return self:Arrived (at, CHASE.tolerance) and "reached" or "moving"
end

-- Its route is planned as it flies, over air nodes rather than the nav mesh: it plans no nav path
-- ahead and has none to give (nil), and Repath plans its course again at its next think.
--- Plans no nav path, since its course is planned over air nodes as it flies.
---@param goal Vector|Entity The goal.
---@param tolerance? number How near counts, in units.
---@param now number The time, in seconds.
---@return nil
function Locomotor:PlanFollow (goal, tolerance, now) return nil end
--- The nav path it follows, which is none.
---@return nil
function Locomotor:Path () return nil end
--- Has its course over the air nodes planned again at its next think.
---@return nil
function Locomotor:Repath () self.engine_flight:Replan () end

--- Whether it is over a goal: within `within` of it across the ground, as it hovers above.
---@param goal Vector The goal.
---@param within number How near counts, in units.
---@return boolean arrived True once it is over the goal.
function Locomotor:Arrived (goal, within)
	return Geometry.Distance2D (self.operator:GetPos (), goal) <= within
end

-- It climbs nothing (CanClimb), so no climb is begun on it: one asked of it is its caller's
-- mistake.
--- The climb under way, which is none.
---@return nil
function Locomotor:Climb () return nil end
--- Whether a climb may begin, which it never may.
---@return boolean can False.
function Locomotor:CanClimb () return false end
--- Refuses a climb with an error, since a flyer climbs nothing.
---@param climb table The climb.
---@return nil
function Locomotor:Begin (climb) error ("a flyer climbs nothing", 2) end
--- Does nothing, since no climb is under way.
---@return nil
function Locomotor:EndClimb () end
--- Sets its pace: the speed its engine locomotion is asked for.
---@param speed number The speed, in units a second.
---@param now number The time, in seconds.
---@return nil
function Locomotor:Pace (speed, now) self.operator.loco:SetDesiredSpeed (speed) end
--- Does nothing, since a flyer recovers from no landing.
---@param now number The time, in seconds.
---@return nil
function Locomotor:Land (now) end
--- Does nothing, since a flyer is never held still.
---@param seconds number How long it would stand still.
---@param now number The time, in seconds.
---@return nil
function Locomotor:Hold (seconds, now) end
