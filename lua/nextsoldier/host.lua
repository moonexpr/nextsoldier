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
local error, ipairs, type = error, ipairs, type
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
