-- NextSoldier: the soldier itself, on NextBot2 (nextbot2/sh_init.lua, loaded before it) beside
-- the gamemode on foundation, which runs without the war's tactics engine (addons/wartactics).
-- It loads itself whole, and what it exports is its collections:
--   body        gestures, the response rules it speaks by, weapons
--   locomotion  the path strategies (ground, scatter, tfbot, hl2), and a strategy's walker as a
--               pricer of NextBot2's paths
--   behavior    the soldier port, NextLegs and its orders' behaviours, the MvM bomb carrier
--   squad       the squad above the leggings: its orders, radio, interactions and behaviours, and
--               its layer of nb2_debug (the squads, their leaders, orders and legs' modes)
-- The mode hosting it gives what it needs through nextsoldier.host (and nextbot2.host). One
-- line a file, never a loop; a collection comes after the ones its files read.
nextsoldier = nextsoldier or {}

-- The soldier's kinds of action, where the server has the binary (addons/nextsoldier/native/
-- nextsoldier): gmsv_nextsoldier adds TacticalMonitor, ScenarioMonitor and NextLegs to NextBot2's
-- engine (required before it, by nextbot2/sh_init.lua) and publishes their constructors at
-- nextsoldier.engine, or that table refused, saying why; and CreatePathWalker and
-- CreateSearchWalker, a strategy's walker registered with NextBot2's path pricers and with
-- foundation's (graph.meshsearch's).
if SERVER and util.IsBinaryModuleInstalled ("nextsoldier") then require ("nextsoldier") end

-- A file clients run too: only what a client's own files read (the host, which a soldier's view
-- reads), since clients simulate no soldier's input controller and what is sent them can be read and
-- tampered with there (tests/nextbot2_client_files_test.lua holds the list).
local function Load (path)
	if SERVER then AddCSLuaFile (path) end
	include (path)
end

-- A file only the server runs: not sent to clients, nor run on one (a harness outside GMod,
-- neither realm, runs it as the server does).
local function LoadServer (path)
	if not CLIENT then include (path) end
end

-- A file only clients run: sent to them, and run on none but a client.
local function LoadClient (path)
	if SERVER then AddCSLuaFile (path) end
	if CLIENT then include (path) end
end

if SERVER then AddCSLuaFile ("nextsoldier/sh_init.lua") end

Load ("nextsoldier/host.lua")

LoadServer ("nextsoldier/body/gestures.lua")
LoadServer ("nextsoldier/body/responserules.lua")
LoadServer ("nextsoldier/body/weapons.lua")

LoadServer ("nextsoldier/locomotion/path_walker.lua")
LoadServer ("nextsoldier/locomotion/path_ground.lua")
LoadServer ("nextsoldier/locomotion/path_scatter.lua")
LoadServer ("nextsoldier/locomotion/path_tfbot.lua")
LoadServer ("nextsoldier/locomotion/path_hl2.lua")

LoadServer ("nextsoldier/behavior.lua")
LoadServer ("nextsoldier/behavior/ctfbot.lua")
-- the squad above the leggings: the seam they look up its kinds of order in first, then its radio,
-- interactions and behaviours, each registering what it adds
LoadServer ("nextsoldier/squad/orders.lua")
LoadServer ("nextsoldier/behavior/group_identity.lua")
LoadServer ("nextsoldier/behavior/gib_behaviors.lua")
LoadServer ("nextsoldier/behavior/pace.lua")
LoadServer ("nextsoldier/behavior/danger.lua")
LoadServer ("nextsoldier/squad/comms/radio.lua")
LoadServer ("nextsoldier/squad/interactions/director.lua")
LoadServer ("nextsoldier/squad/interactions/command.lua")
LoadServer ("nextsoldier/squad/behaviors/legs.lua")
LoadServer ("nextsoldier/squad/behaviors/assault.lua")
LoadServer ("nextsoldier/squad/behaviors/ambush.lua")
LoadServer ("nextsoldier/squad/behaviors/occupy.lua")
LoadServer ("nextsoldier/squad/behaviors/fortify.lua")
LoadServer ("nextsoldier/squad/behaviors/snipe.lua")
LoadServer ("nextsoldier/squad/behaviors/member.lua")
-- its layer of nb2_debug (nextbot2.debug.model's first vacant addon slot): what it draws of the
-- squads, both realms', the server's half sending it and the client's drawing it
Load ("nextsoldier/squad/overlay.lua")
LoadServer ("nextsoldier/squad/sv_overlay.lua")
LoadClient ("nextsoldier/squad/cl_overlay.lua")

-- Every action NextSoldier registers answers its families' responders (action_registry.Responders):
-- one that does not is refused here, at load, naming it, before any soldier runs it (on the server:
-- a client has no actions)
if not CLIENT then action_registry.Check () end
