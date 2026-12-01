-- What a CLuaNextBotPlayer's components answer the engine by default (nextsoldier.engine.Actor):
-- a bot player's ILocomotion, IBody and IVision are GMod's plain ones, which answer nothing of
-- their own. As TF2's PlayerLocomotion and PlayerBody do for CTFBot, these turn what the engine
-- asks (a path follower's Approach, an action's AimHeadTowards) into what the bot means to do,
-- kept on its state (loco, body, vision), which its user command is made from each tick
-- (base_nextbot_player's ComposeUserCmd); and they answer its questions from the bot's profile.
--
-- An actor's method is called (actor, ply, ...) with what the engine passed. One answering
-- nil leaves the call to the component's own; one returning nothing to the engine (Approach)
-- has done all of it when it answers true. A class with actors of its own returns them from
-- its Actor(kind), extending these (setmetatable(own, { __index = Actors.Body })).
local Player = nextsoldier.player
-- base_nextbot2's locomotion model, whose rules a bot player steers by as base_nextbot2's own
-- bodies do: a server's alone (no client walks a bot).
local Model = not CLIENT and include ("entities/base_nextbot2/locomotion/sv_model.lua") or nil
local G, setmetatable = _G, setmetatable
module ("nextsoldier.player.actors")

-- How the engine's components go: ILocomotion.
Locomotion = {}

-- Moves toward goal (the engine calls this each update a path is followed); until it is there,
-- stopped or sent elsewhere.
function Locomotion:Approach (ply, goal) ply.state.loco.goal = goal return true end
function Locomotion:DriveTo (ply, pos) ply.state.loco.goal = pos return true end
-- Its body turns toward target this tick.
function Locomotion:FaceTowards (ply, target) ply.state.body.face = target return true end
-- Jumps at its next command.
function Locomotion:Jump (ply) ply.state.loco.jump = true return true end
function Locomotion:Run (ply) ply.state.loco.running = true return true end
function Locomotion:Walk (ply) ply.state.loco.running = false return true end
function Locomotion:Stop (ply) ply.state.loco.goal = nil return true end
function Locomotion:IsRunning (ply) return ply.state.loco.running end
function Locomotion:SetDesiredSpeed (ply, speed) ply.state.loco.speed = speed return true end
function Locomotion:GetDesiredSpeed (ply) return ply.state.loco.speed or ply:CalcDesiredSpeed () end
function Locomotion:IsAttemptingToMove (ply) return ply.state.loco.goal ~= nil end
function Locomotion:IsOnGround (ply) return ply:IsOnGround () end
function Locomotion:IsClimbingOrJumping (ply) return not ply:IsOnGround () end
function Locomotion:GetSpeed (ply) return ply:GetVelocity ():Length2D () end
-- What a path is planned by: its profile's.
function Locomotion:GetRunSpeed (ply) return ply.LocomotionDefaults.RunSpeed end
function Locomotion:GetWalkSpeed (ply) return ply.LocomotionDefaults.WalkSpeed end
function Locomotion:GetStepHeight (ply) return ply.LocomotionDefaults.StepHeight end
function Locomotion:GetMaxJumpHeight (ply) return ply.LocomotionDefaults.MaxJumpHeight end
function Locomotion:GetDeathDropHeight (ply) return ply.LocomotionDefaults.DeathDropHeight end

-- Steering along a route by the locomotion model (base_nextbot2's Steering), kept a bot, its
-- traces the realm's against its hull: what a path delegate's walker asks of it
-- (nextsoldier.locomotion.path_delegate). Not the engine's: no actor call reaches these.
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
local function Aim (ply, aim)
	local body, now = ply.state.body, Player.current.Now ()
	local held = body.aim
	if held and held.priority > aim.priority and now <= held.expires then return true end
	aim.expires = now + aim.duration
	body.aim = aim
	return true
end

function Body:AimHeadTowards (ply, at, priority, duration, reason)
	return Aim (ply, { at = at, priority = priority, duration = duration, reason = reason })
end
function Body:AimHeadTowardsEntity (ply, entity, priority, duration, reason)
	return Aim (ply, { entity = entity, priority = priority, duration = duration, reason = reason })
end
-- Its eyes are set where it aims at its next command.
function Body:IsHeadAimingOnTarget (ply) return ply.state.body.onTarget == true end
function Body:IsHeadSteady () return true end
function Body:SetDesiredPosture (ply, posture) ply.state.body.posture = posture return true end
function Body:GetDesiredPosture (ply) return ply.state.body.posture or Body.STAND end
function Body:GetActualPosture (ply) return ply:Crouching () and Body.CROUCH or Body.STAND end
function Body:SetArousal (ply, arousal) ply.state.body.arousal = arousal return true end
function Body:GetArousal (ply) return ply.state.body.arousal or Body.NEUTRAL end
function Body:GetHullWidth (ply) return ply.BodyDefaults.HullWidth end
function Body:GetHullHeight (ply) return ply.BodyDefaults.HullHeight end
function Body:GetStandHullHeight (ply) return ply.BodyDefaults.HullHeight end
function Body:GetCrouchHullHeight (ply) return ply.BodyDefaults.CrouchHullHeight end

-- What it sees: IVision.
Vision = {}

function Vision:GetMaxVisionRange (ply) return ply.VisionDefaults.MaxVisionRange end
function Vision:GetMinRecognizeTime (ply) return ply.VisionDefaults.MinRecognizeTime end
function Vision:GetDefaultFieldOfView (ply) return ply.VisionDefaults.FieldOfView end
function Vision:GetFieldOfView (ply) return ply.state.vision.fov or ply.VisionDefaults.FieldOfView end
function Vision:SetFieldOfView (ply, fov) ply.state.vision.fov = fov return true end
-- Whether it pays an entity no heed: its class's IsIgnoring, else the component's own.
function Vision:IsIgnored (ply, entity) return ply:IsIgnoring (entity) end

-- The default actor of each kind, by the engine's name for it.
DEFAULTS =
{
	locomotion = Locomotion,
	body = Body,
	vision = Vision
}
