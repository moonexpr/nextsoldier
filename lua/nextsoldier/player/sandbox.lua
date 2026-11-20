-- The default AI of a sandbox player: a CLuaNextBotPlayer class (sandbox_player) that plays
-- sandbox as a player would, on a mission. Its tree, as TF2's CTFBot's
-- (CTFBotMainAction > CTFBotTacticalMonitor > CTFBotScenarioMonitor), is the binary's acts
-- (addons/nextsoldier/native/src/behavior/), each a config made by its engine constructor:
--   SandboxMainAction  its root (main_sandbox): its pace each update, a spent battery's retreat
--   TacticalMonitor    CTFBot's (monitor_nextsoldier_tactical), reused, its scenario the mission
--   MissionMonitor     the mission it is on (monitor_sandbox_mission): ChooseMission, its
--                      profile's, as a place in the missions registered; another chosen, it
--                      begins again on that one
-- A mission is registered by name (RegisterMission) with what makes its first action's config:
-- wander (sandbox_wander.rs: SandboxGoToHidingSpot, then SandboxHide, and on) the first; a base
-- built and defended, a jeep driven at the NPCs and players about, to come. Where the binary
-- has no SandboxMainAction, it runs the base's root alone, and says why (state.unbound).
--
-- The acts read the bot through its methods (act_bind.rs's SoldierLua, held to this class by
-- tests/nextsoldier_player_sandbox_test.lua): the base's (IsAlive, CalcDesiredSpeed,
-- IsExhausted, SpendBattery, SetPace, Movement, StopMoving) and its own below. Its hiding spots
-- are addressed by their place in the world's HidingSpots, from 1.
--
-- What it reads of the world comes through WORLD, installed by the mode hosting it
-- (nextsoldier/sh_init.lua installs the navmesh part's over GMod's on the server):
--   HidingSpots() -> the map's hiding spots, a list of points
--   PlanRoute(from, goal) -> the points of a route from one to the other (a teleporter's entry
--     marked `teleport`), or nil
--   CanWalk(from, to) -> whether a straight walk from one to the other is clear
--   Random(low, high) -> a whole number drawn from low to high
local Player = nextsoldier.player
local Puppets = nextsoldier.player.puppets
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

-- The missions by place, and the place of each name.
local missions, places = {}, {}

-- Registers a mission under name: first(me) makes its first action's config. A name registered
-- again is replaced, in its place.
function RegisterMission (name, first)
	if type (name) ~= "string" then error ("a sandbox mission is registered by a name, not " .. tostring (name), 2) end
	if type (first) ~= "function" then error ("sandbox mission " .. name .. " needs what makes its first action", 2) end
	local place = places [name] or #missions + 1
	places [name], missions [place] = place, first
end

-- What makes the first action of the mission named; an unknown one refused.
function Mission (name)
	return missions [places [name]] or error ("no sandbox mission " .. tostring (name), 2)
end

-- The place of the mission named (MissionMonitor's choose), or nil for none registered.
function Place (name) return places [name] end

-- wander: from hiding spot to hiding spot, hiding a while at each.
local function Wander (engine)
	local function GoTo ()
		return engine.SandboxGoToHidingSpot ({ hide = function () return engine.SandboxHide ({ go = GoTo }) end })
	end
	return GoTo ()
end

RegisterMission ("wander", function (me) return Wander (Player.current.Engine) end)

-------------------------------------------------------------------------------
-- The class

local SANDBOX =
{
	Base = Player.ROOT_CLASS,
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

-- Its tree, as the binary's configs; the base's root where the binary has none.
function SANDBOX:RootAction ()
	local engine = Player.current.Engine
	if not engine.SandboxMainAction then
		self.state.unbound = "nextsoldier.engine has no SandboxMainAction"
		return Player.Get (Player.ROOT_CLASS).RootAction (self)
	end
	return engine.SandboxMainAction (
		{
			tactical = engine.TacticalMonitor (
				{
					scenario = engine.MissionMonitor (
						{
							choose = function (me) return Place (me:ChooseMission ()) end,
							missions = missions
						}
					)
				}
			)
		}
	)
end

-- The mission it is on: its profile's (a class weighs its own state).
function SANDBOX:ChooseMission () return self.SandboxDefaults.Mission end

-- The world it reads (WORLD).
function SANDBOX:World () return current or error ("no sandbox world installed (nextsoldier.player.sandbox.Install)", 2) end

-- Its locomotion's routes: the world's.
function SANDBOX:PlanRoute (from, goal) return self:World ().PlanRoute (from, goal) end
function SANDBOX:CanWalk (from, to) return self:World ().CanWalk (from, to) end

-- A whole number drawn from low to high: the world's.
function SANDBOX:Random (low, high) return self:World ().Random (low, high) end

-- What a mission keeps of this life (its last hiding spot, the spots it could not reach).
function SANDBOX:Memory ()
	local state = self.state
	state.sandbox = state.sandbox or { avoid = {} }
	return state.sandbox
end

-- Its hiding spots, by place: how many, the last it hid at, those it could not reach, and a
-- walk to one (false when no route reaches it).
function SANDBOX:HidingSpotCount () return #self:World ().HidingSpots () end
function SANDBOX:LastSpot () return self:Memory ().last end
function SANDBOX:SetLastSpot (spot) self:Memory ().last = spot end
function SANDBOX:Avoided (spot) return self:Memory ().avoid [spot] == true end
function SANDBOX:Avoid (spot) self:Memory ().avoid [spot] = true end
function SANDBOX:ForgetAvoided () self:Memory ().avoid = {} end
function SANDBOX:MoveToSpot (spot) return self:MoveTo (self:World ().HidingSpots () [spot]) end

-- Whether it crouches, through its body's puppet.
function SANDBOX:Crouch (on) Puppets.Body:SetDesiredPosture (self, on and Puppets.Body.CROUCH or Puppets.Body.STAND) end

CLASS = SANDBOX
CLASS_NAME = "sandbox_player"
Player.Register (CLASS_NAME, SANDBOX)
