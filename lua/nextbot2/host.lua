-- What a NextBot on base_nextbot2 needs of the mode hosting it, which NextBot2 does not read
-- for itself: the mode installs a host as it loads, before any bot is made. A soldier's mode
-- answers more (nextsoldier.host's SOLDIER); a host for plain NextBots answers this alone.
--
-- NEXTBOT:
--   Movement() -> stepHeight, jumpHeight: how a body steps and jumps
--   PathClearance(bot) -> the hull's clearance a path is priced by, whether the body fits each
--     area and opening: nextbot2.locomotion.clearance's OfBody, under the mode's mask; nil: every
--     one fits. The mode says when what stands on the mesh changes (its ForgetVerdicts)
--   PathDebug() -> what records a watched path search: NewCostRecorder(),
--     NewPathReport(report); nextbot2.debug.model, the debug layer's own, for a host
--     that shows it (nb2_*)
--   Marksmanship() -> { track, pan }: how a bot's eyes read where an enemy is going
--     (CLuaNextBotVision's track) and how a bot player's hand pans its aim onto it
--     (nextbot2.body.player_body's Pan)
--   SolidMask() -> what a body collides with on this map, player clips or not
--   TeamOf(ent) -> the team ent fights for, as CBaseEntity::GetTeamNumber: what each
--     body in every bot's world carries (nextbot2.senses.sight), which a vision
--     hostile by teams reads (game teams apart are enemies)
local Port = core.port
module ("nextbot2.host")

NEXTBOT = Port.New ("NextBot host", { "Movement", "PathClearance", "PathDebug", "Marksmanship", "SolidMask", "TeamOf" })

-- The installed host, read as nextbot2.host.current: held to NEXTBOT.
function Install (host)
	current = NEXTBOT:Check (host)
	return current
end
