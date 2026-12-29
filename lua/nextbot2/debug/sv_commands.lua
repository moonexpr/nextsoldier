-- The debug layer's commands on the server (sh_commands.lua lists them): each
-- registered with its help, run from the server's console and from a client's,
-- which forwards it (cl_commands.lua).

local Commands = nextbot2.debug.commands
local Wire = nextbot2.debug.wire

util.AddNetworkString (Commands.FORWARD)

local BY_NAME = {}
for _, command in ipairs (Commands.COMMANDS) do BY_NAME [command.name] = command end

-- Each command's run (ply, args), by name.
local RUN = {}

--- Registers a command of COMMANDS: run (ply, args) from the server's console,
--- and from a client's, which forwards it.
function Commands.Add (name, run)
	local command = BY_NAME [name]
	if not command then error ("nextbot2.debug.commands: " .. tostring (name) .. " is no command of COMMANDS", 2) end
	RUN [name] = run
	concommand.Add (name, function (ply, _, args) run (ply, args) end, nil, command.help)
end

-- A client's command: refused before its arguments are read unless the player may run them.
net.Receive (Commands.FORWARD, function (_, ply)
	if not Wire.Allowed (ply) then return end
	local run = RUN [net.ReadString ()]
	local count = net.ReadUInt (8)
	if not run or count > Commands.MAX_ARGS then return end
	local args = {}
	for i = 1, count do args [i] = net.ReadString () end
	run (ply, args)
end)
