-- The NextBot debug layer's wire (nextsoldier.debug.wire), both realms: what
-- the controller (sv.lua) sends an admin's view (cl.lua), as one net message
-- carrying an event's name and its fields (vectors stay vectors). Sandcastle's
-- wetsands defines each event's fields bit by bit; here they go as tables, so
-- the controller keeps what it sends small (sv.lua's COST_AREAS).
--
--   Wire.Send(name, fields, recipients)   server: to a player or a list
--   Wire.Listen(name, fn)                 client: fn(fields) on each one
--   Wire.Allowed(ply)                     who may run the nextsoldier_nb_* commands
--
-- Events: state, path, cost, behavior, nav, npc_removed, mark.

local MESSAGE = "nextsoldier.debug"

nextsoldier.debug = nextsoldier.debug or {}
local NbDebug = nextsoldier.debug.wire or {}
nextsoldier.debug.wire = NbDebug

-- Superadmins (the commands change what the server records of its bots).
function NbDebug.Allowed(ply)
	return IsValid(ply) and ply:IsSuperAdmin()
end

if SERVER then
	util.AddNetworkString(MESSAGE)

	function NbDebug.Send(name, fields, recipients)
		net.Start(MESSAGE)
		net.WriteString(name)
		net.WriteTable(fields)
		net.Send(recipients)
	end
else
	local listeners = {}

	function NbDebug.Listen(name, fn)
		listeners[name] = fn
	end

	net.Receive(MESSAGE, function()
		local name, fields = net.ReadString(), net.ReadTable()
		local fn = listeners[name]
		if fn then fn(fields) end
	end)
end
