-- What a CLuaNextBotPlayer's components answer the engine by default (nextbot2.engine.Actor):
-- a bot player's ILocomotion, IBody and IVision are GMod's plain ones, which answer nothing of
-- their own. As TF2's PlayerLocomotion and PlayerBody do for CTFBot, these turn what the engine
-- asks (a path follower's Approach, an action's AimHeadTowards) into what the bot means to do,
-- kept on its input controller's state (loco, body, vision), which its user command is made from
-- each tick (base_nextbot_player's ComposeUserCmd); and they answer its questions from the bot's
-- profile.
--
-- Each bot's actor is its input controller's own: a table whose inputController field is the
-- bot's input controller, reading through to the class's actor (base_nextbot_player's
-- ActorComponents), so what it keeps is the input controller's (self.inputController.state) and
-- what it answers from is the input controller's profile. An actor's method is called (actor,
-- ply, ...) with what the engine passed. One answering nil leaves the call to the
-- component's own; one returning nothing to the engine (Approach) has done all of it when it
-- answers true. A class with actors of its own returns them from its Actor(me, kind), extending
-- these (setmetatable(own, { __index = Actors.Body })).
local Player = nextbot2.player
-- base_nextbot2's locomotion model, whose rules a bot player steers by as base_nextbot2's own
-- bodies do: a server's alone (no client walks a bot).
local Model = include ("entities/base_nextbot2/locomotion/sv_model.lua")
local G, setmetatable = _G, setmetatable
module ("nextbot2.player.actors")

-- How the engine's components go: ILocomotion.
Locomotion = {}

-- Moves toward goal (the engine calls this each update a path is followed); until it is there,
-- stopped or sent elsewhere.
function Locomotion:Approach (ply, goal) self.inputController.state.loco.goal = goal return true end
function Locomotion:DriveTo (ply, pos) self.inputController.state.loco.goal = pos return true end
-- Its body turns toward target this tick.
function Locomotion:FaceTowards (ply, target) self.inputController.state.body.face = target return true end
-- Jumps at its next command.
function Locomotion:Jump (ply) self.inputController.state.loco.jump = true return true end
function Locomotion:Run (ply) self.inputController.state.loco.running = true return true end
function Locomotion:Walk (ply) self.inputController.state.loco.running = false return true end
function Locomotion:Stop (ply) self.inputController.state.loco.goal = nil return true end
function Locomotion:IsRunning (ply) return self.inputController.state.loco.running end
function Locomotion:SetDesiredSpeed (ply, speed) self.inputController.state.loco.speed = speed return true end
function Locomotion:GetDesiredSpeed (ply)
	local inputController = self.inputController
	return inputController.state.loco.speed or inputController:CalcDesiredSpeed (ply)
end
function Locomotion:IsAttemptingToMove (ply) return self.inputController.state.loco.goal ~= nil end
function Locomotion:IsOnGround (ply) return ply:IsOnGround () end
function Locomotion:IsClimbingOrJumping (ply) return not ply:IsOnGround () end
function Locomotion:GetSpeed (ply) return ply:GetVelocity ():Length2D () end
-- What a path is planned by: its profile's.
function Locomotion:GetRunSpeed (ply) return self.inputController.LocomotionDefaults.RunSpeed end
function Locomotion:GetWalkSpeed (ply) return self.inputController.LocomotionDefaults.WalkSpeed end
function Locomotion:GetStepHeight (ply) return self.inputController.LocomotionDefaults.StepHeight end
function Locomotion:GetMaxJumpHeight (ply) return self.inputController.LocomotionDefaults.MaxJumpHeight end
function Locomotion:GetDeathDropHeight (ply) return self.inputController.LocomotionDefaults.DeathDropHeight end

-- Steering along a route by the locomotion model (base_nextbot2's Steering), kept a bot, its
-- traces the realm's against its hull: what a path delegate's walker asks of it
-- (nextbot2.locomotion.path_delegate). Not the engine's: no actor call reaches these.
local steerings = setmetatable ({}, { __mode = "k" })
local function Hull (ply) return ply:GetHull () end

function Locomotion:Steering (ply)
	local steering = steerings [ply]
	if not steering then
		steering = Model.Steering ({ util = G.util, Vector = G.Vector, mask = G.MASK_PLAYERSOLID }, ply, Hull)
		steerings [ply] = steering
	end
	return steering
end

-- The point it makes for from pos, its route's next being point, and whether it is stepping off
-- a drop: off the drop's ledge, else off a jamb.
function Locomotion:Steer (ply, pos, point) return self:Steering (ply):Steer (pos, point) end

-- Its route with each point it cannot stand on moved to where it can (going: as StandOnRoute's),
-- and with each turn rounded until clear(a, b) says its body passes.
function Locomotion:StandOnRoute (ply, points, going) return self:Steering (ply):StandOnRoute (points, going) end
function Locomotion:RoundCorners (ply, points, clear) return Model.RoundCorners (points, clear) end

-- Its head, posture and hull: IBody.
Body = {}

-- NextBot's PostureType and ArousalType.
Body.STAND, Body.CROUCH, Body.SIT, Body.CRAWL, Body.LIE = 0, 1, 2, 3, 4
Body.NEUTRAL, Body.ALERT, Body.INTENSE = 0, 1, 2

-- An aim of priority (NextBot's LookAtPriorityType: higher wins) lasting duration seconds, taken
-- unless a higher one still holds; at is a point, entity an entity.
local function Aim (inputController, aim)
	local body, now = inputController.state.body, Player.current.Now ()
	local held = body.aim
	if held and held.priority > aim.priority and now <= held.expires then return true end
	aim.expires = now + aim.duration
	body.aim = aim
	return true
end

function Body:AimHeadTowards (ply, at, priority, duration, reason)
	return Aim (self.inputController, { at = at, priority = priority, duration = duration, reason = reason })
end
function Body:AimHeadTowardsEntity (ply, entity, priority, duration, reason)
	return Aim (self.inputController, { entity = entity, priority = priority, duration = duration, reason = reason })
end
-- Its eyes are set where it aims at its next command.
function Body:IsHeadAimingOnTarget (ply) return self.inputController.state.body.onTarget == true end
function Body:IsHeadSteady () return true end
function Body:SetDesiredPosture (ply, posture) self.inputController.state.body.posture = posture return true end
function Body:GetDesiredPosture (ply) return self.inputController.state.body.posture or Body.STAND end
function Body:GetActualPosture (ply) return ply:Crouching () and Body.CROUCH or Body.STAND end
function Body:SetArousal (ply, arousal) self.inputController.state.body.arousal = arousal return true end
function Body:GetArousal (ply) return self.inputController.state.body.arousal or Body.NEUTRAL end
function Body:GetHullWidth (ply) return self.inputController.BodyDefaults.HullWidth end
function Body:GetHullHeight (ply) return self.inputController.BodyDefaults.HullHeight end
function Body:GetStandHullHeight (ply) return self.inputController.BodyDefaults.HullHeight end
function Body:GetCrouchHullHeight (ply) return self.inputController.BodyDefaults.CrouchHullHeight end

-- What it sees: IVision.
Vision = {}

function Vision:GetMaxVisionRange (ply) return self.inputController.VisionDefaults.MaxVisionRange end
function Vision:GetMinRecognizeTime (ply) return self.inputController.VisionDefaults.MinRecognizeTime end
function Vision:GetDefaultFieldOfView (ply) return self.inputController.VisionDefaults.FieldOfView end
function Vision:GetFieldOfView (ply)
	local inputController = self.inputController
	return inputController.state.vision.fov or inputController.VisionDefaults.FieldOfView
end
function Vision:SetFieldOfView (ply, fov) self.inputController.state.vision.fov = fov return true end
-- Whether it pays an entity no heed: its class's IsIgnoring, else the component's own.
function Vision:IsIgnored (ply, entity) return self.inputController:IsIgnoring (ply, entity) end

-- The default actor of each kind, by the engine's name for it.
DEFAULTS =
{
	locomotion = Locomotion,
	body = Body,
	vision = Vision
}
