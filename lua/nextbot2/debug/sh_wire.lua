-- The NextBot debug layer's wire (nextbot2.debug.wire), both realms: what
-- the controller (sv.lua) sends an admin's view (cl.lua), as one net message
-- carrying an event's name and its fields (vectors stay vectors). Sandcastle's
-- wetsands defines each event's fields bit by bit; here they go as tables, so
-- the controller keeps what it sends small (sv.lua's COST_AREAS).
--
--   Wire.Allowed (ply)                     who may run the nb2_* commands
--   Wire.Send (name, fields, recipients)   server (sv_wire.lua): to a player or a list
--   Wire.Listen (name, fn)                 client (cl_wire.lua): fn (fields) on each one
--
-- Events: state, path, cost, behavior, nav, notes, npc_removed, mark.

nextbot2.debug = nextbot2.debug or {}
local NbDebug = nextbot2.debug.wire or {}
nextbot2.debug.wire = NbDebug

NbDebug.MESSAGE = "nextbot2.debug"

-- Superadmins (the commands change what the server records of its actors).
function NbDebug.Allowed (ply)
	return IsValid (ply) and ply:IsSuperAdmin ()
end
