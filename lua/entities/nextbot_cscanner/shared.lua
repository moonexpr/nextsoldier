-- nextbot_cscanner: HL2's city scanner (npc_cscanner) on base_nextbot2, from source-sdk-2013's
-- hl2/npc_scanner.cpp and npc_basescanner.cpp. Its parts:
--   shared.lua    what it is, on both realms: its name, model and hull
--   init.lua      the server's: its measures for NextBot2's physics flyer
--                 (nextbot2.locomotion.flight, whose flight and air routes are the binary's),
--                 whom it inspects and fights, its flash
--   behavior.lua  what it does: its monitor over a patrol, and the family's follow, attack and
--                 evacuate (the engine's own actions), whose port init.lua's ENT implements
-- It is the test subject of NextBot2's aerial locomotion and routes. Dying, HL2's scanner
-- dive-bombs and breaks into gibs; this one bursts.
--- `"base_nextbot2"`, the NextBot base it is built on.
ENT.Base      = "base_nextbot2"
--- `"nextbot"`: a NextBot.
ENT.Type      = "nextbot"
--- Its name in the spawn menu.
ENT.PrintName = "City Scanner"
--- Its spawn menu category.
ENT.Category  = "NextSoldier"
--- True: it is in the spawn menu.
ENT.Spawnable = true
--- True: only admins may spawn it.
ENT.AdminOnly = true

--- Its profile's NextBot measures: 30 health, which the server's `sk_scanner_health` replaces where
--- it has one, and no ragdoll.
---@type table
ENT.NextBotDefaults =
{
	-- sk_scanner_health's in its place, where the server has one (OnProfile)
	SpawnHealth    = 30,
	RagdollOnDeath = false
}
--- Its profile's locomotion: 250 units a second, walking or running, and no climbs, sprint jumps or
--- passing beside, which a flyer does not need.
---@type table
ENT.LocomotionDefaults =
{
	WalkSpeed = 250,
	RunSpeed  = 250,
	-- a flyer climbs, jumps and goes round nothing: its locomotion is its own
	ClimbLedges = false,
	SprintJumps = false,
	PassBeside  = false
}
--- Its profile's body: HL2's scanner's model, idle in every gait.
---@type table
ENT.BodyDefaults =
{
	Model         = "models/combine_scanner.mdl",
	IdleAnimation = ACT_IDLE,
	WalkAnimation = ACT_IDLE,
	RunAnimation  = ACT_IDLE
}

--- Its hull's lower and upper corners, `Vector (-8, -8, -4)` and `Vector (8, 8, 4)`: a box about its
--- middle, where the base's stands on its feet.
---@type Vector
-- HULL_TINY_CENTERED (ai_hull.cpp).
ENT.HULL_MINS, ENT.HULL_MAXS = Vector (-8, -8, -4), Vector (8, 8, 4)

function ENT:_Hull () return self.HULL_MINS, self.HULL_MAXS end

--- A crouch height inside its small hull, half its top. A flyer never crouches, but the body still
--- needs a height above nothing and below its top, which a player's 36 is not.
---@type number
-- The native body's frame takes it.
ENT.CrouchHeight = ENT.HULL_MAXS.z / 2
