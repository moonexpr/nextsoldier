-- What a CLuaNextBotPlayer's components answer the engine by default (nextbot2.engine.OverrideComponent):
-- a bot player's ILocomotion, IBody and IVision are GMod's plain ones, which answer nothing of
-- their own. As TF2's PlayerLocomotion and PlayerBody do for CTFBot, these turn what the engine
-- asks (a path follower's Approach, an action's AimHeadTowards) into what the bot player means to do,
-- kept on its input controller's state (loco, body, vision), which its user command is made from
-- each tick (base_nextbot_player's ComposeVInputCmd); and they answer its questions from the bot player's
-- profile. They are tables of methods on the collection itself: nextbot2.player.Locomotion, Body and
-- Vision, and COMPONENTS by kind.
--
-- Each bot player's component is its input controller's own: a table whose inputController field is the
-- bot player's input controller, reading through to the class's table (base_nextbot_player's
-- SetupComponents), so what it keeps is the input controller's (self.inputController.state) and
-- what it answers from is the input controller's profile. A component's method is called
-- (component, ply, ...) with what the engine passed. One answering nil leaves the call to the
-- engine's own component; one returning nothing to the engine (Approach) has done all of it when it
-- answers true. A class with tables of its own returns them from its GetComponentClass(me, kind),
-- extending these (setmetatable(own, { __index = nextbot2.player.Body })).
local Player = nextbot2.player

--- A bot player's locomotion as the engine asks it, NextBot's `ILocomotion`: what the engine asks
--- of it (a path follower's `Approach`, `Jump`, `FaceTowards`) is kept on its input controller's
--- `state.loco` and `state.body`, and what it is asked of the bot player (its speeds, step and jump) is
--- answered from the player and its profile.
---@type table
Player.Locomotion = {}
local Locomotion = Player.Locomotion

--- Sends the bot player toward a goal. The engine calls it each update a path is followed, and the bot player goes on
--- toward the goal until it is there, stopped or sent elsewhere.
---@param ply Player The bot player.
---@param goal Vector Where it goes.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:Approach (ply, goal) self.inputController.state.loco.goal = goal return true end
--- Sends the bot player toward a point, as `Approach` does.
---@param ply Player The bot player.
---@param pos Vector Where it goes.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:DriveTo (ply, pos) self.inputController.state.loco.goal = pos return true end
--- Turns the bot player's body toward a point at its next command.
---@param ply Player The bot player.
---@param target Vector The point it turns toward.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:FaceTowards (ply, target) self.inputController.state.body.face = target return true end
--- Makes the bot player jump at its next command.
---@param ply Player The bot player.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:Jump (ply) self.inputController.state.loco.jump = true return true end
--- Makes the bot player run.
---@param ply Player The bot player.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:Run (ply) self.inputController.state.loco.running = true return true end
--- Makes the bot player walk.
---@param ply Player The bot player.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:Walk (ply) self.inputController.state.loco.running = false return true end
--- Lets go of the bot player's goal, so it stops moving toward it.
---@param ply Player The bot player.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:Stop (ply) self.inputController.state.loco.goal = nil return true end
--- Whether the bot player runs. It runs from the start of each life until it is told to walk.
---@param ply Player The bot player.
---@return boolean running True while it runs.
function Locomotion:IsRunning (ply) return self.inputController.state.loco.running end
--- Sets the speed the bot player's keys steer it at, in place of its pace, so a bot player set a run runs even
--- while its battery is exhausted. A kept move never reads this speed: the engine moves it along its
--- path at the speed its dispatched VInputs gave as the path was laid.
---@param ply Player The bot player.
---@param speed number The speed, in units a second.
---@return boolean done Always true, which tells the engine the call is answered.
function Locomotion:SetDesiredSpeed (ply, speed) self.inputController.state.loco.speed = speed return true end
--- The speed the bot player wants to move at: the one it was set, else its input controller's
--- `GetDesiredSpeed`. It may move at another. With no speed set, its keys steer it at its pace, which
--- its root holds to its walk while its battery is exhausted. With its VInputs dispatched along a
--- kept move, it keeps the speed their commands gave as its path was laid, its pace at that time,
--- until the path is laid again: a bot player exhausted along the way goes on at the run it was laid with.
---@param ply Player The bot player.
---@return number speed The speed, in units a second.
function Locomotion:GetDesiredSpeed (ply)
	local inputController = self.inputController
	return inputController.state.loco.speed or inputController:GetDesiredSpeed (ply)
end
--- Whether the bot player has a goal it moves toward.
---@param ply Player The bot player.
---@return boolean attempting True while it has one.
function Locomotion:IsAttemptingToMove (ply) return self.inputController.state.loco.goal ~= nil end
--- Whether the bot player stands on the ground.
---@param ply Player The bot player.
---@return boolean onGround True while it does.
function Locomotion:IsOnGround (ply) return ply:IsOnGround () end
--- Whether the bot player is off the ground.
---@param ply Player The bot player.
---@return boolean airborne True while it is.
function Locomotion:IsClimbingOrJumping (ply) return not ply:IsOnGround () end
--- How fast the bot player moves across the ground.
---@param ply Player The bot player.
---@return number speed The speed, in units a second.
function Locomotion:GetSpeed (ply) return ply:GetVelocity ():Length2D () end
--- The bot player's run speed, from its profile's `LocomotionDefaults`.
---@param ply Player The bot player.
---@return number speed The speed, in units a second.
function Locomotion:GetRunSpeed (ply) return self.inputController.LocomotionDefaults.RunSpeed end
--- The bot player's walk speed, from its profile's `LocomotionDefaults`.
---@param ply Player The bot player.
---@return number speed The speed, in units a second.
function Locomotion:GetWalkSpeed (ply) return self.inputController.LocomotionDefaults.WalkSpeed end
--- The highest step the bot player walks up, from its profile's `LocomotionDefaults`.
---@param ply Player The bot player.
---@return number height The height, in units.
function Locomotion:GetStepHeight (ply) return self.inputController.LocomotionDefaults.StepHeight end
--- The highest the bot player jumps, from its profile's `LocomotionDefaults`.
---@param ply Player The bot player.
---@return number height The height, in units.
function Locomotion:GetMaxJumpHeight (ply) return self.inputController.LocomotionDefaults.MaxJumpHeight end
--- The highest drop the bot player survives, from its profile's `LocomotionDefaults`.
---@param ply Player The bot player.
---@return number height The height, in units.
function Locomotion:GetDeathDropHeight (ply) return self.inputController.LocomotionDefaults.DeathDropHeight end

--- A bot player's head, posture and hull, NextBot's `IBody`: an aim the engine asks for is kept on
--- its input controller's `state.body`, taken unless one of higher priority still holds, and its hull
--- is answered from its profile.
---@type table
Player.Body = {}
local Body = Player.Body

--- The postures, as NextBot's `PostureType` numbers them: `STAND`, `CROUCH`, `SIT`, `CRAWL` and `LIE`.
Body.STAND, Body.CROUCH, Body.SIT, Body.CRAWL, Body.LIE = 0, 1, 2, 3, 4
--- The arousals, as NextBot's `ArousalType` numbers them: `NEUTRAL`, `ALERT` and `INTENSE`.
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

--- Aims the bot player's head at a point for a time, unless an aim of a higher priority still holds.
---@param ply Player The bot player.
---@param at Vector The point it aims at.
---@param priority number How pressing the aim is, as NextBot's `LookAtPriorityType` numbers it; the
--- higher wins.
---@param duration number How long the aim holds, in seconds.
---@param reason string Why it aims there.
---@return boolean done Always true, which tells the engine the call is answered.
function Body:AimHeadTowards (ply, at, priority, duration, reason)
	return Aim (self.inputController, { at = at, priority = priority, duration = duration, reason = reason })
end
--- Aims the bot player's head at an entity for a time, unless an aim of a higher priority still holds.
---@param ply Player The bot player.
---@param entity Entity The entity it aims at.
---@param priority number How pressing the aim is, as NextBot's `LookAtPriorityType` numbers it; the
--- higher wins.
---@param duration number How long the aim holds, in seconds.
---@param reason string Why it aims there.
---@return boolean done Always true, which tells the engine the call is answered.
function Body:AimHeadTowardsEntity (ply, entity, priority, duration, reason)
	return Aim (self.inputController, { entity = entity, priority = priority, duration = duration, reason = reason })
end
--- Whether the bot player's head is on what it aims at. Its eyes are set where it aims at its next command,
--- so this is true once that command was made with an aim.
---@param ply Player The bot player.
---@return boolean onTarget True while it is.
function Body:IsHeadAimingOnTarget (ply) return self.inputController.state.body.onTarget == true end
--- Whether the bot player's head is steady. A bot player's head turns at once, so it always is.
---@return boolean steady True.
function Body:IsHeadSteady () return true end
--- Sets the posture the bot player means to take.
---@param ply Player The bot player.
---@param posture number One of the postures, `Body.STAND` to `Body.LIE`.
---@return boolean done Always true, which tells the engine the call is answered.
function Body:SetDesiredPosture (ply, posture) self.inputController.state.body.posture = posture return true end
--- The posture the bot player means to take, `Body.STAND` where none was set.
---@param ply Player The bot player.
---@return number posture One of the postures.
function Body:GetDesiredPosture (ply) return self.inputController.state.body.posture or Body.STAND end
--- The posture the bot player has: `Body.CROUCH` while it crouches, else `Body.STAND`.
---@param ply Player The bot player.
---@return number posture One of the postures.
function Body:GetActualPosture (ply) return ply:Crouching () and Body.CROUCH or Body.STAND end
--- Sets how aroused the bot player is.
---@param ply Player The bot player.
---@param arousal number One of the arousals, `Body.NEUTRAL` to `Body.INTENSE`.
---@return boolean done Always true, which tells the engine the call is answered.
function Body:SetArousal (ply, arousal) self.inputController.state.body.arousal = arousal return true end
--- How aroused the bot player is, `Body.NEUTRAL` where none was set.
---@param ply Player The bot player.
---@return number arousal One of the arousals.
function Body:GetArousal (ply) return self.inputController.state.body.arousal or Body.NEUTRAL end
--- The width of the bot player's hull, from its profile's `BodyDefaults`.
---@param ply Player The bot player.
---@return number width The width, in units.
function Body:GetHullWidth (ply) return self.inputController.BodyDefaults.HullWidth end
--- The height of the bot player's hull, from its profile's `BodyDefaults`: the standing height, whether it
--- crouches or not.
---@param ply Player The bot player.
---@return number height The height, in units.
function Body:GetHullHeight (ply) return self.inputController.BodyDefaults.HullHeight end
--- The height of the bot player's hull standing, from its profile's `BodyDefaults`.
---@param ply Player The bot player.
---@return number height The height, in units.
function Body:GetStandHullHeight (ply) return self.inputController.BodyDefaults.HullHeight end
--- The height of the bot player's hull crouched, from its profile's `BodyDefaults`.
---@param ply Player The bot player.
---@return number height The height, in units.
function Body:GetCrouchHullHeight (ply) return self.inputController.BodyDefaults.CrouchHullHeight end

--- What a bot player sees, NextBot's `IVision`: its range, field of view and recognize time are
--- answered from its profile, and whom it ignores from its class's `IsIgnoring`.
---@type table
Player.Vision = {}
local Vision = Player.Vision

--- How far the bot player sees, from its profile's `VisionDefaults`.
---@param ply Player The bot player.
---@return number range The range, in units.
function Vision:GetMaxVisionRange (ply) return self.inputController.VisionDefaults.MaxVisionRange end
--- How long the bot player looks at something before it recognizes it, from its profile's `VisionDefaults`.
---@param ply Player The bot player.
---@return number seconds The time, in seconds.
function Vision:GetMinRecognizeTime (ply) return self.inputController.VisionDefaults.MinRecognizeTime end
--- The bot player's field of view from its profile's `VisionDefaults`, whatever it was set since.
---@param ply Player The bot player.
---@return number fov The field of view, in degrees.
function Vision:GetDefaultFieldOfView (ply) return self.inputController.VisionDefaults.FieldOfView end
--- The bot player's field of view: the one it was set, else its profile's.
---@param ply Player The bot player.
---@return number fov The field of view, in degrees.
function Vision:GetFieldOfView (ply)
	local inputController = self.inputController
	return inputController.state.vision.fov or inputController.VisionDefaults.FieldOfView
end
--- Sets the bot player's field of view.
---@param ply Player The bot player.
---@param fov number The field of view, in degrees.
---@return boolean done Always true, which tells the engine the call is answered.
function Vision:SetFieldOfView (ply, fov) self.inputController.state.vision.fov = fov return true end
--- Whether the bot player pays an entity no heed, as its input controller's `IsIgnoring` answers.
---@param ply Player The bot player.
---@param entity Entity The entity.
---@return boolean? ignored True or false as the input controller answers, or nil to leave it to the
--- engine's vision.
function Vision:IsIgnored (ply, entity) return self.inputController:IsIgnoring (ply, entity) end

--- The default table of each kind, by the engine's name for it: `locomotion`, `body` and `vision`.
--- A class's `GetComponentClass` returns one of these unless it has its own.
---@type table
Player.COMPONENTS =
{
	locomotion = Locomotion,
	body = Body,
	vision = Vision
}
