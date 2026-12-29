-- The debug layer's wire on the server (sh_wire.lua says what it carries):
-- the events sent to an admin's view, and the nb2_* commands, run from the
-- server's console and from a client's, which forwards each (cl_wire.lua).

local NbDebug = nextbot2.debug.wire

util.AddNetworkString (NbDebug.MESSAGE)
util.AddNetworkString (NbDebug.FORWARD)

local BY_NAME = {}
for _, command in ipairs (NbDebug.COMMANDS) do BY_NAME [command.name] = command end

-- Each command's run(ply, args), by name.
local RUN = {}

function NbDebug.Send (name, fields, recipients)
	net.Start (NbDebug.MESSAGE)
	net.WriteString (name)
	net.WriteTable (fields)
	net.Send (recipients)
end

--- Registers a command of COMMANDS: run(ply, args) from the server's console,
--- and from a client's, which forwards it.
function NbDebug.Command (name, run)
	local command = BY_NAME [name]
	if not command then error ("nextbot2.debug.wire: " .. tostring (name) .. " is no command of COMMANDS", 2) end
	RUN [name] = run
	concommand.Add (name, function (ply, _, args) run (ply, args) end, nil, command.help)
end

-- A client's command: refused before its arguments are read unless the player may run them.
net.Receive (NbDebug.FORWARD, function (_, ply)
	if not NbDebug.Allowed (ply) then return end
	local run = RUN [net.ReadString ()]
	local count = net.ReadUInt (8)
	if not run or count > NbDebug.MAX_ARGS then return end
	local args = {}
	for i = 1, count do args [i] = net.ReadString () end
	run (ply, args)
end)
