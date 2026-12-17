-- npc_haunted_doll: a doll that comes for a player only while nobody looks at it. An example
-- NPC on base_nextbot2 (NextBot2), which needs its binary module on the server.
--   shared.lua    what it is, its tunables, and whether a view has it in sight, on both realms
--   init.lua      the server's: what its actions ask of it, and who looks at it
--   behavior.lua  the server's: its four actions
--   cl_init.lua   the client's: whether this player sees it, and drawing it frozen while it does
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Haunted Doll"
ENT.Category = "NextBot2 examples"
ENT.Spawnable = true

-------------------------------------------------------------------------------
-- Tunables

-- Stalking: how far from its enemy it hides, and how long a new hiding place has to be noticed.
ENT.STALK_MIN, ENT.STALK_MAX = 1000, 2500
ENT.NOTICE_WINDOW = 8

-- Watched, it holds still this long (drawn between the two) before it vanishes.
ENT.WATCHED_COOLDOWN_MIN, ENT.WATCHED_COOLDOWN_MAX = 4, 9

-- Approaching: how fast its bursts are, in units a second, and how often it is heard.
ENT.APPROACH_SPEED = 420
ENT.WALK_SOUND_MIN, ENT.WALK_SOUND_MAX = 2, 4

-- The critical step: from CRITICAL_RANGE in it must not be noticed; at ATTACK_RANGE it strikes.
ENT.CRITICAL_RANGE, ENT.ATTACK_RANGE = 100, 50

-- Its blow takes this share of the health its enemy has, and it gloats this long after.
ENT.ATTACK_SHARE = 0.5
ENT.ATTACK_PAUSE = 1

-- Retreating: how long it stays away before it stalks again.
ENT.RETREAT_COOLDOWN_MIN, ENT.RETREAT_COOLDOWN_MAX = 6, 12

-- Looked at: degrees added round a view, so the doll stops just before it comes on screen.
ENT.VIEW_MARGIN = 8
-- The server does not know a player's screen: it takes the widest common one.
ENT.SERVER_ASPECT = 16 / 9

-- Latency. The server keeps HISTORY_SPAN seconds of where the doll was; a player sees the
-- doll DRAW_DELAY behind what its client last heard (base_nextbot2's smoothing: DELAY in its
-- body/cl_smooth.lua); a doll found to have moved more than REWIND_TOLERANCE since a player
-- began seeing it is put back; and a player's claim to see it is believed when the server's own
-- test agrees within CLAIM_MARGIN degrees more.
ENT.HISTORY_SPAN = 1
ENT.DRAW_DELAY = 0.15
ENT.REWIND_TOLERANCE = 16
ENT.CLAIM_MARGIN = 15

-- Reports: a client sends two at least REPORT_SPACING apart, and says "I see it" again every
-- REPORT_REPEAT while it does, so one refused or lost is made good; the server hears up to
-- REPORTS_A_SECOND from one player, more than that sends, since a network bunches them.
ENT.REPORT_SPACING = 0.05
ENT.REPORT_REPEAT = 0.25
ENT.REPORTS_A_SECOND = 40

-------------------------------------------------------------------------------
-- Its profile, and the names it goes by on the network

-- The profile: only what the doll changes of base_nextbot2's.
ENT.NextBotDefaults = { SpawnHealth = 1000, RagdollOnDeath = false }
ENT.LocomotionDefaults =
{
	WalkSpeed = ENT.APPROACH_SPEED,
	RunSpeed = ENT.APPROACH_SPEED,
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
ENT.NextBotFeatures = { vision = false }

-- The net message a client says "I see it" or "I no longer see it" in: the doll, and a boolean.
ENT.SeenMessage = "haunted_doll.seen"
-- The NW2 int counting the times it has vanished while watched.
ENT.VanishedKey = "haunted_doll_vanished"

-------------------------------------------------------------------------------
-- Looked at: the server asks this of every player, and a client of its own view

-- The half angle of the cone round a whole view: out to its corners, which lie farther from its
-- centre than its sides, and VIEW_MARGIN more. fov is the view's true width in degrees, aspect
-- its width over its height.
function ENT:ViewHalfAngle (fov, aspect)
	local across = math.tan (math.rad (fov) / 2)
	local up = across / aspect
	return math.deg (math.atan (math.sqrt (across * across + up * up))) + self.VIEW_MARGIN
end

-- Whether nothing that blocks sight lies between viewer's eye and a point.
function ENT:ClearLine (eye, point, viewer)
	local trace = util.TraceLine ({ start = eye, endpos = point, filter = { viewer, self }, mask = MASK_VISIBLE })
	return not trace.Hit
end

-- Whether viewer, looking from eye along forward, has a point in sight: within halfAngle degrees
-- of the way it looks, and with a clear line to it.
function ENT:InSight (eye, forward, halfAngle, point, viewer)
	local way = point - eye
	if not way:IsZero () and way:GetNormalized ():Dot (forward) < math.cos (math.rad (halfAngle)) then return false end
	return self:ClearLine (eye, point, viewer)
end
