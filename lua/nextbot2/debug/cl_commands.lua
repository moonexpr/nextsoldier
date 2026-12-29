-- The debug layer's commands on a client (sh_commands.lua lists them): every
-- one registered here too, with its completions and help, so the console
-- completes it; what is typed goes to the server (sv_commands.lua), which runs
-- it as this player.

local Commands = nextbot2.debug.commands

local function Forward (_, name, args)
	if #args > Commands.MAX_ARGS then
		MsgN (name .. ": at most " .. Commands.MAX_ARGS .. " arguments")
		return
	end
	net.Start (Commands.FORWARD)
	net.WriteString (name)
	net.WriteUInt (#args, 8)
	for _, arg in ipairs (args) do net.WriteString (arg) end
	net.SendToServer ()
end

-- The bot players this client knows, by name in order.
function Commands.BotNames ()
	local names = {}
	for _, bot in ipairs (player.GetBots ()) do names [#names + 1] = bot:Nick () end
	table.sort (names)
	return names
end

for _, command in ipairs (Commands.COMMANDS) do
	concommand.Add (command.name, Forward, Commands.Complete, command.help)
end
