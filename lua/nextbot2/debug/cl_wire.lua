-- The debug layer's wire on a client (sh_wire.lua says what it carries): the
-- events heard from the server.

local NbDebug = nextbot2.debug.wire

local listeners = {}

function NbDebug.Listen (name, fn)
	listeners [name] = fn
end

net.Receive (NbDebug.MESSAGE, function ()
	local name, fields = net.ReadString (), net.ReadTable ()
	local fn = listeners [name]
	if fn then fn (fields) end
end)
