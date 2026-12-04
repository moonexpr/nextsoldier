-- nextbot_cscanner: HL2's city scanner (npc_cscanner) on base_nextbot2, from source-sdk-2013's
-- hl2/npc_scanner.cpp and npc_basescanner.cpp. Its parts:
--   shared.lua    what it is, on both realms: its name, model and hull
--   init.lua      the server's: its locomotion (FlightLocomotor, HL2's physics flyer over the
--                 ground locomotion the binary takes over), whom it inspects and fights, its flash
--   behavior.lua  what it does: its monitor over a patrol, and the family's follow, attack and
--                 evacuate (the engine's own actions), whose port init.lua's ENT implements
-- Its flight's maths and routes are a library of their own, includes/air_traversal (flight,
-- airways). Dying, HL2's scanner dive-bombs and breaks into gibs; this one bursts.
ENT.Base      = "base_nextbot2"
ENT.Type      = "nextbot"
ENT.PrintName = "City Scanner"
ENT.Category  = "NextSoldier"
ENT.Spawnable = true
ENT.AdminOnly = true

ENT.NextBotDefaults =
{
	-- sk_scanner_health's in its place, where the server has one (OnProfile)
	SpawnHealth    = 30,
	RagdollOnDeath = false
}
ENT.LocomotionDefaults =
{
	WalkSpeed = 250,
	RunSpeed  = 250,
	-- a flyer climbs, jumps and goes round nothing: its locomotion is its own
	ClimbLedges = false,
	SprintJumps = false,
	PassBeside  = false
}
ENT.BodyDefaults =
{
	Model         = "models/combine_scanner.mdl",
	IdleAnimation = ACT_IDLE,
	WalkAnimation = ACT_IDLE,
	RunAnimation  = ACT_IDLE
}

-- HULL_TINY_CENTERED (ai_hull.cpp): about its middle, not on its feet as the base's.
ENT.HULL_MINS, ENT.HULL_MAXS = Vector (-8, -8, -4), Vector (8, 8, 4)

function ENT:_Hull () return self.HULL_MINS, self.HULL_MAXS end

-- A flyer never crouches; the native body's frame still takes a crouch inside the hull (more than
-- nothing, less than its top), which a player's 36 over a hull 4 high is not.
ENT.CrouchHeight = ENT.HULL_MAXS.z / 2
