-- npc_route_courier: a bot that walks where it is sent, to show the two ways its route is
-- shaped. An example NPC on base_nextbot2 (NextBot2), which needs its binary module on the
-- server.
--   shared.lua    what it is and its tunables, on both realms
--   init.lua      the server's: its own cost calculator, and the errand it is on
--   behavior.lua  the server's: its one action
-- The annotations it is steered by are dropped by lua/autorun/server/route_courier.lua.
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Route Courier"
ENT.Category = "NextBot2 examples"
ENT.Spawnable = true

-------------------------------------------------------------------------------
-- Tunables

-- What a step into an area an NPC has to crouch through adds to its cost, in units: a courier
-- goes round by anything shorter.
ENT.CROUCH_COST = 200

-- How near its goal it counts as arrived.
ENT.ARRIVE_TOLERANCE = 32

ENT.LocomotionDefaults = { WalkSpeed = 180, RunSpeed = 180 }
