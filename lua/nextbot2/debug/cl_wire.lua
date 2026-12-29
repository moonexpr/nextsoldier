-- The debug layer's wire on a client (sh_wire.lua says what it carries): the
-- events heard from the server, and every nb2_* command registered here too,
-- with its completions and help, so the console completes it; what is typed
-- goes to the server (sv_wire.lua), which runs it as this player.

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

local function Forward (_, name, args)
	if #args > NbDebug.MAX_ARGS then
		MsgN (name .. ": at most " .. NbDebug.MAX_ARGS .. " arguments")
		return
	end
	net.Start (NbDebug.FORWARD)
	net.WriteString (name)
	net.WriteUInt (#args, 8)
	for _, arg in ipairs (args) do net.WriteString (arg) end
	net.SendToServer ()
end

for _, command in ipairs (NbDebug.COMMANDS) do
	concommand.Add (command.name, Forward, NbDebug.Complete, command.help)
end
