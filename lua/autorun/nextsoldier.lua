-- NextBot2 and NextSoldier on any gamemode: foundation first (foundation/sh_init.lua, once
-- however often it is included), then each library, loading itself whole and sending its own
-- files to clients, and GMod's own answers as their host (nextsoldier.host.DEFAULT) until the
-- gamemode installs its own as it loads, before any entity reads it.
AddCSLuaFile()
if SERVER then AddCSLuaFile("foundation/sh_init.lua") end
include("foundation/sh_init.lua")
include("nextbot2/sh_init.lua")
include("nextsoldier/sh_init.lua")
nextsoldier.host.Install(nextsoldier.host.DEFAULT)
