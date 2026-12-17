-- npc_haunted_doll: a doll that comes for a player only while nobody looks at it. An example
-- NPC on base_nextbot2 (NextBot2), which needs its binary module on the server.
--   shared.lua    what it is, on both realms
--   init.lua      the server's: what its actions ask of it, and who looks at it
--   behavior.lua  the server's: its four actions
--   cl_init.lua   the client's: whether this player sees it, and drawing it frozen while it does
-- Its rules are haunted_doll/rules.lua: plain Lua, tested without the game.
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Haunted Doll"
ENT.Category = "NextBot2 examples"
ENT.Spawnable = true

ENT.Rules = include ("haunted_doll/rules.lua")

-- The profile: only what the doll changes of base_nextbot2's.
ENT.NextBotDefaults = { SpawnHealth = 1000, RagdollOnDeath = false }
ENT.LocomotionDefaults =
{
	WalkSpeed = ENT.Rules.APPROACH_SPEED,
	RunSpeed = ENT.Rules.APPROACH_SPEED,
	ClimbLedges = false,
	SprintJumps = false,
	PassBeside = false
}
ENT.BodyDefaults =
{
	Model = "models/maxofs2d/companion_doll.mdl",
	CollisionBounds = Vector (8, 8, 24)
}

-- It needs no eyes of its own: who looks at it is asked of the players, not of a vision.
ENT.Cut = { vision = true }

-- The net message a client says "I see it" or "I no longer see it" in: the doll, and a boolean.
ENT.SeenMessage = "haunted_doll.seen"
-- The NW2 int counting the times it has vanished while watched.
ENT.VanishedKey = "haunted_doll_vanished"
