-- What a NextBot on NextSoldier's base needs of the mode hosting it, which NextSoldier does
-- not read for itself: the mode installs a host as it loads, before any bot is made. Two
-- ports: what any base_nextbot2 needs (NEXTBOT), and what a soldier needs over it (SOLDIER).
-- A host for plain NextBots answers the first alone; base_nextsoldier asks for the second.
--
-- NEXTBOT:
--   Movement() -> stepHeight, jumpHeight: how a body steps and jumps
--   PathClearance(bot) -> the hull's clearance a path is priced by (the
--     navigation's: whether the body fits each area and opening)
--   PathDebug() -> what records a watched path search: NewCostRecorder(),
--     NewPathReport(report); nextsoldier.debug.model, the debug layer's own, for a host
--     that shows it (nextsoldier_nb_*)
--   Marksmanship() -> { track, pan }: how a bot's eyes read where an enemy is going
--     (CLuaNextBotVision's track) and how a soldier's hand pans its aim onto it
--     (nextsoldier.body.player_body's Pan)
--   SolidMask() -> what a body collides with on this map, player clips or not
--   TeamOf(ent) -> the team ent fights for, as CBaseEntity::GetTeamNumber: what each
--     body in every bot's world carries (nextsoldier.senses.sight), which a vision
--     hostile by teams reads (game teams apart are enemies)
-- SOLDIER:
--   PlayerFactions(ply) -> the factions a player is in, a list
--   FactionEnemy(faction) -> the faction this one is hostile to on sight, or nil
--   GazeUpdate(ent, facing, fighting, hint, team, urgent, enemy): turn a head
--     (client); enemy, where the one it fights is, or nil
local Port = core.port
local error, ipairs, type = error, ipairs, type
module ("nextsoldier.host")

NEXTBOT = Port.New ("NextBot host", { "Movement", "PathClearance", "PathDebug", "Marksmanship", "SolidMask", "TeamOf" })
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

-- The installed host, read as nextsoldier.host.current: held to NEXTBOT; a soldier's too
-- (soldier) where it answers SOLDIER.
function Install (host)
	current = NEXTBOT:Check (host)
	soldier = Answers (SOLDIER, host) and host or nil
	return current
end

-- The host as a soldier needs it, or an error saying what the mode's host lacks.
function Soldier ()
	if soldier == nil then
		error ("the mode's host answers NextBot's port alone: a soldier needs " ..
			"PlayerFactions, FactionEnemy and GazeUpdate", 2)
	end
	return soldier
end
