-- NextSoldier: the soldier itself, beside the gamemode on foundation, which
-- runs without the war's tactics engine (addons/wartactics). It loads itself
-- whole, and what it exports is its collections:
--   world       the map as a walker meets it: doors, portals, nav gaps, clips
--   body        gaze, gestures, noise, a player's body, weapons, voice
--   locomotion  routes walked, ladders, pursuit (base_nextbot2 keeps its own walker's
--               rules, and its jumps' acts, in its components)
--   senses      sight and hearing
--   behavior    the contract behaviours keep, relations, intention, monitors
-- The mode hosting it gives what it needs through nextsoldier.host. One line a
-- file, never a loop; a collection comes after the ones its files read.
nextsoldier = nextsoldier or {}

-- The engine's own statechart, where the server has the binary (addons/nextsoldier/native):
-- nextsoldier.engine, and player.CreateNextSoldier.
if SERVER and util.IsBinaryModuleInstalled("nextsoldier") then require("nextsoldier") end

-- The actions a NextBot's engine runs, registered by name as player classes are
-- (base_nextbot2's ENT.Behavior and ENT.Legs): a global, before the action contract
-- registers its root.
if SERVER then AddCSLuaFile("includes/modules/action_registry.lua") end
require("action_registry")

-- The live bots on this base, which others' noises reach; and, read through its metatable so
-- it is no key among them, ACTIVE_TARGET: how many agents active at once NextSoldier is built and
-- measured for, the reference its per-agent budgets are set against (docs/PERFORMANCE.md §3.2).
-- Nothing is refused past it.
nextsoldier.bots = nextsoldier.bots or setmetatable({}, { __mode = "k", __index = { ACTIVE_TARGET = 32 } })

local function Load(path)
	-- TODO(Claude): Only send what the client absolutely needs to know about. Clients do not need the entire library available as this may result in system tampering.
	if SERVER then AddCSLuaFile(path) end
	include(path)
end

-- A file only the server runs: not sent to clients, nor run on one (a harness outside GMod,
-- neither realm, runs it as the server does).
local function LoadServer(path)
	if not CLIENT then include(path) end
end

-- A file only clients run: sent to them, run on none but them.
local function LoadClient(path)
	if SERVER then AddCSLuaFile(path) end
	if CLIENT then include(path) end
end

if SERVER then AddCSLuaFile("nextsoldier/sh_init.lua") end

Load("nextsoldier/host.lua")

Load("nextsoldier/world.lua")
Load("nextsoldier/world/doors.lua")
Load("nextsoldier/world/portal.lua")
Load("nextsoldier/extensions/nav_gaps.lua")
Load("nextsoldier/world/nav_stairs.lua")

-- What a head attends to: native where the binary put it at its global (it keeps
-- the twin's contract), else its Lua twin, on the server alone: no client reads it.
if not (nextsoldier.body and nextsoldier.body.attention) then LoadServer("nextsoldier/body/attention.lua") end
Load("nextsoldier/body/gaze.lua")
Load("nextsoldier/body/gestures.lua")
Load("nextsoldier/body/noise.lua")
Load("nextsoldier/body/player_body.lua")
Load("nextsoldier/body/responserules.lua")
LoadServer("nextsoldier/body/sentences.lua")
LoadServer("nextsoldier/body/melee_interval.lua")
LoadServer("nextsoldier/body/watching.lua")
Load("nextsoldier/body/weapons.lua")

-- WetSands' walker modules, deprecated: each warns on its first call, and all leave NextSoldier
-- by nextsoldier.deprecated.REMOVAL (moonexpr/jaycemod#25)
Load("nextsoldier/deprecated.lua")
Load("nextsoldier/locomotion/probe.lua")
Load("nextsoldier/locomotion/reach_memo.lua")
Load("nextsoldier/locomotion/route_record.lua")
Load("nextsoldier/locomotion/route_walk.lua")
do
	local Deprecated, Locomotion = nextsoldier.deprecated, nextsoldier.locomotion
	local SEE = " (moonexpr/jaycemod#25)"
	Deprecated.Mark(Locomotion.probe, "nextsoldier.locomotion.probe",
		"npc_pathfollower's probe (nb2_probe) replaces it" .. SEE)
	Deprecated.Mark(Locomotion.route_record, "nextsoldier.locomotion.route_record",
		"nextsoldier.debug.route_record (nb2_routes) records base_nextbot2's searches instead" .. SEE)
	Deprecated.Mark(Locomotion.reach_memo, "nextsoldier.locomotion.reach_memo", "nothing replaces it" .. SEE)
	Deprecated.Mark(Locomotion.route_walk, "nextsoldier.locomotion.route_walk", "nothing replaces it" .. SEE)
end

-- Extensions to GMod's libraries: the nav mesh's sprint jumps and ladders, and Path's
-- followers calibrated by pursuit mode (each installs itself on the server).
LoadServer("nextsoldier/extensions/nav_ladder.lua")
LoadServer("nextsoldier/extensions/nav_area.lua")
LoadServer("nextsoldier/extensions/navmesh.lua")
Load("nextsoldier/extensions/pursuit.lua")
LoadServer("nextsoldier/extensions/path.lua")

Load("nextsoldier/senses.lua")
LoadServer("nextsoldier/senses/sight.lua")

Load("nextsoldier/behavior.lua")
Load("nextsoldier/behavior/intention.lua")
Load("nextsoldier/behavior/battery.lua")
Load("nextsoldier/behavior/action.lua")
Load("nextsoldier/behavior/ctfbot.lua")
-- the squad above the leggings: the seam they look up its kinds of order in first, then its radio,
-- interactions and behaviours, each registering what it adds
Load("nextsoldier/squad/orders.lua")
Load("nextsoldier/behavior/group_identity.lua")
Load("nextsoldier/behavior/gib_behaviors.lua")
Load("nextsoldier/squad/comms/radio.lua")
Load("nextsoldier/squad/interactions/director.lua")
Load("nextsoldier/squad/interactions/command.lua")
Load("nextsoldier/squad/behaviors/legs.lua")
Load("nextsoldier/squad/behaviors/assault.lua")
Load("nextsoldier/squad/behaviors/ambush.lua")
Load("nextsoldier/squad/behaviors/occupy.lua")
Load("nextsoldier/squad/behaviors/fortify.lua")
Load("nextsoldier/squad/behaviors/member.lua")

-- The debug layer (nextsoldier_nb_*, and a context menu on every bot): its rules and wire on both
-- realms, its controller on the server, its view and menu on clients
Load("nextsoldier/debug/model.lua")
Load("nextsoldier/debug/wire.lua")
LoadServer("nextsoldier/debug/sv.lua")
-- its operations on steps (nb2_select, nb2_track, nb2_watch, nb2_report, nb2_probe) and searches
-- (nb2_routes): rules, then commands
LoadServer("nextsoldier/debug/trace.lua")
LoadServer("nextsoldier/debug/route_record.lua")
LoadServer("nextsoldier/debug/sv_trace.lua")
LoadClient("nextsoldier/debug/cl.lua")
LoadClient("nextsoldier/debug/cl_menu.lua")

-- A base_nextbot2 bot's components: their interfaces, which implementation of each a class
-- builds (ENT.Cut, ENT.Components), and the stand-ins for those cut; on the server alone: no
-- client builds a bot
LoadServer("nextsoldier/components.lua")
LoadServer("nextsoldier/components/standins.lua")

-- The CLuaNextBotPlayer: a bot player run by a Lua class, as a CLuaNextBot is by its ENT; its
-- components answer the engine from Lua (nextsoldier.engine.Actor)
Load("nextsoldier/player.lua")
Load("nextsoldier/player/usercmd.lua")
Load("nextsoldier/player/commands.lua")
Load("nextsoldier/player/actors.lua")
Load("nextsoldier/player/base_nextbot_player.lua")

-- What its bots reach the game through, on the server: the engine's bot players where the binary
-- is bound, else plain ones run from Lua alone
if SERVER then
	nextsoldier.player.Install({
		CreateBot = function(name) return (player.CreateNextSoldier or player.CreateNextBot)(name) end,
		Engine = nextsoldier.engine or { refused = "gmsv_nextsoldier is not installed" },
		Now = CurTime,
		Angle = Angle,
		RunConCommand = concommand.Run,
		AddHook = hook.Add,
	})
end
