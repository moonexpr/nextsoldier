-- The debug layer's wire on the server (sh_wire.lua says what it carries): the
-- events sent to an admin's view.

local NbDebug = nextbot2.debug.wire

util.AddNetworkString (NbDebug.MESSAGE)

function NbDebug.Send (name, fields, recipients)
	net.Start (NbDebug.MESSAGE)
	net.WriteString (name)
	net.WriteTable (fields)
	net.Send (recipients)
end
