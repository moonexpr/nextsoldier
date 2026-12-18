-- What a CLuaNextBotPlayer's components answer the engine by default (nextbot2.engine.OverrideComponent):
-- a bot player's ILocomotion, IBody and IVision are GMod's plain ones, which answer nothing of
-- their own. As TF2's PlayerLocomotion and PlayerBody do for CTFBot, these turn what the engine
-- asks (a path follower's Approach, an action's AimHeadTowards) into what the bot means to do,
-- kept on its input controller's state (loco, body, vision), which its user command is made from
-- each tick (base_nextbot_player's ComposeUserCmd); and they answer its questions from the bot's
-- profile. They are tables of methods on the collection itself: nextbot2.player.Locomotion, Body and
-- Vision, and COMPONENTS by kind.
--
-- Each bot's component is its input controller's own: a table whose inputController field is the
-- bot's input controller, reading through to the class's table (base_nextbot_player's
-- SetupComponents), so what it keeps is the input controller's (self.inputController.state) and
-- what it answers from is the input controller's profile. A component's method is called
-- (component, ply, ...) with what the engine passed. One answering nil leaves the call to the
-- engine's own component; one returning nothing to the engine (Approach) has done all of it when it
-- answers true. A class with tables of its own returns them from its ComponentClass(me, kind),
-- extending these (setmetatable(own, { __index = nextbot2.player.Body })).
local Player = nextbot2.player

--- A bot player's locomotion as the engine asks it, NextBot's `ILocomotion`: what the engine asks
--- of it (a path follower's `Approach`, `Jump`, `FaceTowards`) is kept on its input controller's
--- `state.loco` and `state.body`, and what it is asked of the bot (its speeds, step and jump) is
--- answered from the player and its profile.
---@type table
Player.Locomotion = {}
local Locomotion = Player.Locomotion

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
	return inputController.state.loco.speed or inputController:GetDesiredSpeed (ply)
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

--- A bot player's head, posture and hull, NextBot's `IBody`: an aim the engine asks for is kept on
--- its input controller's `state.body`, taken unless one of higher priority still holds, and its hull
--- is answered from its profile.
---@type table
Player.Body = {}
local Body = Player.Body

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

--- What a bot player sees, NextBot's `IVision`: its range, field of view and recognize time are
--- answered from its profile, and whom it ignores from its class's `IsIgnoring`.
---@type table
Player.Vision = {}
local Vision = Player.Vision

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

--- The default table of each kind, by the engine's name for it: `locomotion`, `body` and `vision`.
--- A class's `ComponentClass` returns one of these unless it has its own.
---@type table
Player.COMPONENTS =
{
	locomotion = Locomotion,
	body = Body,
	vision = Vision
}
