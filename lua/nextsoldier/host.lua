-- What a soldier on NextSoldier needs of the mode hosting it over what any NextBot does
-- (nextbot2.host's NEXTBOT): the mode installs one host for both as it loads, before any bot
-- is made, and base_nextsoldier asks for this part.
--
-- SOLDIER:
--   PlayerFactions(ply) -> the factions a player is in, a list
--   FactionEnemy(faction) -> the faction this one is hostile to on sight, or nil
--   GazeUpdate(ent, facing, fighting, hint, team, urgent, enemy): turn a head
--     (client); enemy, where the one it fights is, or nil
local Port = core.port
local NextBotHost = nextbot2.host
local Gaze = nextbot2.body.gaze
local nextbot2 = nextbot2
local error, ipairs, type = error, ipairs, type
-- the engine's, read as DEFAULT answers
local _G, math = _G, math
module ("nextsoldier.host")

SOLDIER = Port.New ("NextSoldier host", { "PlayerFactions", "FactionEnemy", "GazeUpdate" })

-- Both, as a soldier's mode gives them.
PORT = Port.New ("NextSoldier host",
	{
		"Movement",
		"PlayerFactions",
		"FactionEnemy",
		"PathClearance",
		"PathDebug",
		"GazeUpdate",
		"Marksmanship",
		"SolidMask",
		"TeamOf"
	}
)

-- Whether value answers every method of port.
local function Answers (port, value)
	for _, method in ipairs (port:Methods ()) do
		if type (value [method]) ~= "function" then return false end
	end
	return true
end

-- Installs host as NextBot2's (held to its NEXTBOT), and as a soldier's where it answers
-- SOLDIER too.
function Install (host)
	NextBotHost.Install (host)
	soldier = Answers (SOLDIER, host) and host or nil
	return host
end

-- The host as a soldier needs it, or an error saying what the mode's host lacks.
function Soldier ()
	if soldier == nil then
		error ("the mode's host answers NextBot's port alone: a soldier needs " ..
			"PlayerFactions, FactionEnemy and GazeUpdate", 2)
	end
	return soldier
end

-- DEFAULT: the host NextBot2 and NextSoldier run on when the mode hosting them installs none of
-- its own: GMod's own answers, so a NextBot or a soldier works on any gamemode (plain
-- Sandcastle, Sandbox). The addon's autorun installs it before the gamemode loads; a mode with a
-- host of its own (Wetsands' sh_nextsoldier_host.lua, Club Random's core/sh_nextsoldier.lua)
-- installs that over it as it loads, before any entity reads it.
DEFAULT = {}

-- GMod's player_default: a stair step, and how high a crouch jump reaches on the map's gravity
-- (its jump speed's apex, and the feet tucked by the standing hull over the crouching one).
local STEP_HEIGHT, JUMP_POWER, TUCKED, GRAVITY = 18, 200, 72 - 36, 600

function DEFAULT:Movement ()
	local gravity = _G.GetConVar ("sv_gravity")
	gravity = gravity and gravity:GetFloat () or GRAVITY
	if gravity <= 0 then gravity = GRAVITY end
	return STEP_HEIGHT, JUMP_POWER * JUMP_POWER / (2 * gravity) + TUCKED
end

-- No factions: nobody is anybody's enemy on sight.
function DEFAULT:PlayerFactions () return {} end

function DEFAULT:FactionEnemy () return nil end

-- A path is priced by its length alone: every area and opening fits.
local FITS_EVERYWHERE =
{
	Area = function () return true end,
	Link = function () return true end
}

function DEFAULT:PathClearance () return FITS_EVERYWHERE end

-- NextBot2's own debug layer records a watched bot's path searches (nb2_*).
function DEFAULT:PathDebug () return nextbot2.debug.model end

-- A soldier's head turns, at the gaze's rate (a snap when urgent), to its enemy in a fight,
-- else to where its attention looks, else ahead. Client only.
local NO_PEOPLE = {}

function DEFAULT:GazeUpdate (ent, facing, fighting, hint, team, urgent, enemy)
	local now = _G.CurTime ()
	local step = Gaze.Step (now - (ent.nb2GazeAt or now), urgent)
	local turned = math.NormalizeAngle (facing - (ent.nb2GazeFacing or facing))
	ent.nb2GazeAt, ent.nb2GazeFacing = now, facing
	local view = { fighting = fighting, enemy = enemy, eye = ent:EyePos (), facing = facing, hint = hint, people = NO_PEOPLE }
	local yaw, pitch = Gaze.Goal (view)
	ent.nb2HeadYaw = Gaze.Turn (ent.nb2HeadYaw or 0, yaw, step, turned)
	ent.nb2HeadPitch = Gaze.Approach (ent.nb2HeadPitch or 0, pitch, step)
	ent:SetPoseParameter ("head_yaw", ent.nb2HeadYaw)
	ent:SetPoseParameter ("head_pitch", ent.nb2HeadPitch)
	ent:InvalidateBoneCache ()
end

-- How a bot's eyes follow a moving target, and its hand its aim: TF2's normal difficulty.
local MARKSMANSHIP =
{
	track = { alpha = 0.5, beta = 0.2, gamma = 0.02 },
	pan = { frequency = 1.8, damping = 0.6, pursuit = 0.7 }
}

function DEFAULT:Marksmanship () return MARKSMANSHIP end

-- A body collides as an NPC does: NPC clips stop it, player clips do not.
function DEFAULT:SolidMask () return _G.MASK_NPCSOLID end

-- A player's team; anything else is on none, so a vision hostile by teams sees no enemy in it.
function DEFAULT:TeamOf (ent)
	if ent:IsPlayer () then return ent:Team () end
	return _G.TEAM_UNASSIGNED
end
