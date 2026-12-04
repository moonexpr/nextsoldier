-- NextSoldier: the soldier itself, on NextBot2 (nextbot2/sh_init.lua, loaded before it) beside
-- the gamemode on foundation, which runs without the war's tactics engine (addons/wartactics).
-- It loads itself whole, and what it exports is its collections:
--   body        gestures, the response rules it speaks by, weapons
--   behavior    the soldier port, NextLegs and its orders' behaviours, the MvM bomb carrier,
--               HL2's city scanner
--   squad       the squad above the leggings: its orders, radio, interactions and behaviours
-- The mode hosting it gives what it needs through nextsoldier.host (and nextbot2.host). One
-- line a file, never a loop; a collection comes after the ones its files read.
nextsoldier = nextsoldier or {}

-- The soldier's kinds of action, where the server has the binary (addons/nextsoldier/native/
-- nextsoldier): gmsv_nextsoldier adds TacticalMonitor, ScenarioMonitor and NextLegs to NextBot2's
-- engine (required before it, by nextbot2/sh_init.lua) and publishes their constructors at
-- nextsoldier.engine, or that table refused, saying why.
if SERVER and util.IsBinaryModuleInstalled("nextsoldier") then require("nextsoldier") end

local function Load(path)
	-- TODO(Claude): Only send what the client absolutely needs to know about. Clients do not need the entire library available as this may result in system tampering.
	if SERVER then AddCSLuaFile(path) end
	include(path)
end

if SERVER then AddCSLuaFile("nextsoldier/sh_init.lua") end

Load("nextsoldier/host.lua")

Load("nextsoldier/body/gestures.lua")
Load("nextsoldier/body/responserules.lua")
Load("nextsoldier/body/weapons.lua")

Load("nextsoldier/behavior.lua")
Load("nextsoldier/behavior/ctfbot.lua")
-- HL2's city scanner, nextbot_cscanner's: a family of actions, each answering its three questions
Load("nextsoldier/behavior/cscanner.lua")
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

-- Every action NextSoldier registers answers its families' responders (action_registry.Responders):
-- one that does not is refused here, at load, naming it, before any soldier runs it
action_registry.Check()
