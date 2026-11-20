-- The default AI of a sandbox player: a CLuaNextBotPlayer class (sandbox_player) that plays
-- sandbox as a player would, on a mission. Its tree, as TF2's CTFBot's
-- (CTFBotMainAction > CTFBotTacticalMonitor > CTFBotScenarioMonitor):
--   SandboxMainAction  its root, the base's NextBotPlayer (its pace each update) over
--                      everything it does
--   TacticalMonitor    what it does whatever its mission (none yet of its own)
--   MissionMonitor     the mission it is on (ChooseMission, its profile's), changing to another
--                      when it chooses another
-- The monitors are not registered (Action.Monitor): a monitor's name is shared across modes
-- (the war's TacticalMonitor is wartactics.bridge's), and only what is registered is claimed.
--
-- A mission is registered by name (RegisterMission) with what makes its first action: its
-- parts, wander (from hiding spot to hiding spot, hiding a while at each) the first; a base
-- built and defended, a jeep driven at the NPCs and players about, to come.
--
-- What it reads of the world comes through WORLD, installed by the mode hosting it
-- (nextsoldier/sh_init.lua installs the navmesh part's over GMod's on the server):
--   HidingSpots() -> the map's hiding spots, a list of points
--   PlanRoute(from, goal) -> the points of a route from one to the other, or nil
--   CanWalk(from, to) -> whether a straight walk from one to the other is clear
--   Random(low, high) -> a whole number drawn from low to high
local Player = nextsoldier.player
local Puppets = nextsoldier.player.puppets
local Action = nextsoldier.behavior.action
local Port = core.port
local error, ipairs, tostring, type = error, ipairs, tostring, type
module ("nextsoldier.player.sandbox")

WORLD = Port.New ("Sandbox world", { "HidingSpots", "PlanRoute", "CanWalk", "Random" })

-- The installed world is read as nextsoldier.player.sandbox.current.
function Install (world)
	current = WORLD:Check (world)
	return world
end

-------------------------------------------------------------------------------
-- Missions

local missions = {}

-- Registers a mission under name: first(me) makes its first action. A name registered again
-- is replaced.
function RegisterMission (name, first)
	if type (name) ~= "string" then error ("a sandbox mission is registered by a name, not " .. tostring (name), 2) end
	if type (first) ~= "function" then error ("sandbox mission " .. name .. " needs what makes its first action", 2) end
	missions [name] = first
end

-- What makes the first action of the mission named; an unknown one refused.
function Mission (name)
	return missions [name] or error ("no sandbox mission " .. tostring (name), 2)
end

-------------------------------------------------------------------------------
-- The tree

-- The mission it is on, the one it chose as it began; once it chooses another, it begins again
-- on that one.
MissionMonitor = Action.Monitor ("MissionMonitor", function () end)

function MissionMonitor:InitialContainedAction (me)
	self.mission = me:ChooseMission ()
	return Mission (self.mission) (me)
end

function MissionMonitor:Update (me)
	if me:ChooseMission () ~= self.mission then return self:ChangeTo (MissionMonitor:New (), "Another mission") end
	return self:Continue ()
end

TacticalMonitor = Action.Monitor ("TacticalMonitor", function () return MissionMonitor:New () end)

-- Its root: the base's NextBotPlayer, whose update sets its pace, over its tactics.
MainAction = Action.Extend ("SandboxMainAction", "NextBotPlayer")

function MainAction:InitialContainedAction () return TacticalMonitor:New () end

-------------------------------------------------------------------------------
-- The class

local SANDBOX =
{
	Base = Player.ROOT_CLASS,
	Behavior = "SandboxMainAction",
	-- its mission (a registered one's name), and how long it hides at a spot, in seconds
	SandboxDefaults =
	{
		Mission = "wander",
		HideMin = 8,
		HideMax = 25
	}
}

do
	local tables = {}
	for _, key in ipairs (Player.Get (Player.ROOT_CLASS).ProfileTables) do tables [#tables + 1] = key end
	tables [#tables + 1] = "SandboxDefaults"
	SANDBOX.ProfileTables = tables
end

-- The mission it is on: its profile's (a class weighs its own state).
function SANDBOX:ChooseMission () return self.SandboxDefaults.Mission end

-- The world it reads (WORLD), and the game's time.
function SANDBOX:World () return current or error ("no sandbox world installed (nextsoldier.player.sandbox.Install)", 2) end
function SANDBOX:Now () return Player.current.Now () end

-- What a mission keeps of this life (its last hiding spot, the spots it could not reach).
function SANDBOX:Memory ()
	local state = self.state
	state.sandbox = state.sandbox or { avoid = {} }
	return state.sandbox
end

-- Its body, through its puppets: where it goes, and whether it crouches.
function SANDBOX:MoveToward (point) Puppets.Locomotion:Approach (self, point) end
function SANDBOX:StopMoving () Puppets.Locomotion:Stop (self) end
function SANDBOX:Crouch (on) Puppets.Body:SetDesiredPosture (self, on and Puppets.Body.CROUCH or Puppets.Body.STAND) end

CLASS = SANDBOX
CLASS_NAME = "sandbox_player"
Player.Register (CLASS_NAME, SANDBOX)
