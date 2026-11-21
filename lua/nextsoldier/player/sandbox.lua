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
-- wander (sandbox_wander.rs: SandboxGoToHidingSpot, then SandboxHide, and on) the first; build
-- (sandbox_build.rs: SandboxGoToSite, SandboxBuild, SandboxDefend), a base blocked out
-- (sandbox/blockout) on open ground and held, the second (its class sandbox_builder); a jeep
-- driven at the NPCs and players about, to come. Where the binary has no SandboxMainAction, it
-- runs the base's root alone, and says why (state.unbound).
--
-- The acts read the bot through its methods (act_bind.rs's SoldierLua, held to this class by
-- tests/nb2_player_sandbox_test.lua): the base's (IsAlive, CalcDesiredSpeed,
-- IsExhausted, SpendBattery, SetPace, Movement, StopMoving) and its own below. Its hiding spots
-- are addressed by their place in the world's HidingSpots, and its base's blocks by their place
-- in its plan, both from 1.
--
-- What it reads of the world comes through WORLD, installed by the mode hosting it
-- (nextsoldier/sh_init.lua installs the navmesh part's over GMod's on the server):
--   HidingSpots() -> the map's hiding spots, a list of points
--   OpenGround(width) -> points with open ground at least width across about them
--   PlanRoute(from, goal) -> the points of a route from one to the other (a teleporter's entry
--     marked `teleport`), or nil
--   CanWalk(from, to) -> whether a straight walk from one to the other is clear
--   Random(low, high) -> a whole number drawn from low to high
-- and what it builds with through BUILDER (InstallBuilder; sh_init.lua's spawns frozen props):
--   Spawn(block, owner) -> a handle on the block placed ({ model, pos, ang }), or nil
--   Standing(handle) -> whether it still stands
local Player = nextsoldier.player
local Base = nextsoldier.player.base_nextbot_player
local Puppets = nextsoldier.player.puppets
local Port = core.port
local Blockout = nextsoldier.player.sandbox.blockout
local error, ipairs, tostring, type = error, ipairs, tostring, type
module ("nextsoldier.player.sandbox")

WORLD = Port.New ("Sandbox world", { "HidingSpots", "OpenGround", "PlanRoute", "CanWalk", "Random" })
BUILDER = Port.New ("Sandbox builder", { "Spawn", "Standing" })

-- The installed world is read as nextsoldier.player.sandbox.current.
function Install (world)
	current = WORLD:Check (world)
	return world
end

-- The installed builder is read as nextsoldier.player.sandbox.builder.
function InstallBuilder (with)
	builder = BUILDER:Check (with)
	return with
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

-- build: to a site, build a base there, hold it; back to building for repairs, to a site with
-- no base.
local function BuildMission (engine)
	local GoTo, Build, Defend
	function GoTo () return engine.SandboxGoToSite ({ build = Build }) end
	function Build () return engine.SandboxBuild ({ go = GoTo, defend = Defend }) end
	function Defend () return engine.SandboxDefend ({ go = GoTo, build = Build }) end
	return GoTo ()
end

RegisterMission ("build", function (me) return BuildMission (Player.current.Engine) end)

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
		HideMax = 25,
		-- its base: plates a side and rows, a plate's edge and model, seconds between plates
		BaseSize      = 3,
		BaseHeight    = 2,
		BlockSize     = 94.9,
		BlockModel    = "models/hunter/plates/plate2x2.mdl",
		BuildInterval = 0.5
	}
}

do
	local tables = {}
	for _, key in ipairs (Base.CLASS.ProfileTables) do tables [#tables + 1] = key end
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
function SANDBOX:World ()
	return current or error ("no sandbox world installed (nextsoldier.player.sandbox.Install)", 2)
end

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

-- Its base: blocked out (Spec, its profile's) on a site it claims, its blocks placed through
-- the builder, held facing out of its doorway.

-- Its blockout's spec, from its profile.
function Spec (me)
	local profile = me.SandboxDefaults
	return { size = profile.BaseSize, height = profile.BaseHeight, block = profile.BlockSize, model = profile.BlockModel }
end

function SANDBOX:Builder () return builder or error ("no sandbox builder installed (InstallBuilder)", 2) end

-- Claims open ground its base fits, not one given up (none: each another chance, and false),
-- facing a drawn quarter; plans the base there and walks to it. No route there: given up, false.
function SANDBOX:ClaimSite ()
	local memory, world, spec = self:Memory (), self:World (), Spec (self)
	memory.avoidSites = memory.avoidSites or {}
	local open, kept = world.OpenGround (Blockout.Footprint (spec)), {}
	for index, site in ipairs (open) do
		if not memory.avoidSites [index] then kept [#kept + 1] = index end
	end
	memory.base = nil
	if #kept == 0 then
		memory.avoidSites = {}
		return false
	end
	local index = kept [world.Random (1, #kept)]
	local site, yaw = open [index], world.Random (0, 3) * 90
	if not self:MoveTo (site) then
		memory.avoidSites [index] = true
		return false
	end
	memory.base = { index = index, site = site, yaw = yaw, blocks = Blockout.Plan (site, yaw, spec), placed = {} }
	return true
end

-- Gives its site up, and its base with it.
function SANDBOX:ForgetSite ()
	local memory = self:Memory ()
	if memory.base then
		memory.avoidSites = memory.avoidSites or {}
		memory.avoidSites [memory.base.index] = true
	end
	memory.base = nil
end

function SANDBOX:BlockCount ()
	local base = self:Memory ().base
	return base and #base.blocks or 0
end

function SANDBOX:BlockStanding (block)
	local base = self:Memory ().base
	local placed = base and base.placed [block]
	return placed ~= nil and self:Builder ().Standing (placed) == true
end

-- Places a block of its base, as its own: false with none to place, or the builder refusing.
function SANDBOX:PlaceBlock (block)
	local base = self:Memory ().base
	local plan = base and base.blocks [block]
	if not plan then return false end
	local placed = self:Builder ().Spawn (plan, self)
	base.placed [block] = placed
	return placed ~= nil
end

-- Holding its base, how long it looks out of its doorway (its defend holds it again sooner),
-- and how high: a standing player's eyes.
HOLD_LOOK = 5
EYE_HEIGHT = 64

-- Stands still, looking out of its base's doorway (a boring aim: anything else takes its eyes).
function SANDBOX:HoldBase ()
	self:StopMoving ()
	local base = self:Memory ().base
	if not base then return end
	local door = Blockout.Door (base.site, base.yaw, Spec (self))
	door.z = door.z + EYE_HEIGHT
	Puppets.Body:AimHeadTowards (self, door, 0, HOLD_LOOK, "Holding its base")
end

-- Whether it crouches, through its body's puppet.
function SANDBOX:Crouch (on) Puppets.Body:SetDesiredPosture (self, on and Puppets.Body.CROUCH or Puppets.Body.STAND) end

CLASS = SANDBOX
CLASS_NAME = "sandbox_player"
Player.Register (CLASS_NAME, SANDBOX)

-- A sandbox player on the build mission.
BUILDER_CLASS_NAME = "sandbox_builder"
Player.Register (BUILDER_CLASS_NAME, { Base = CLASS_NAME, SandboxDefaults = { Mission = "build" } })
