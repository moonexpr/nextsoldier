-- The debug layer's console commands (nextbot2.debug.commands), both realms:
-- nb2_debug, nb2_select and the rest, each with its help and the words its
-- arguments complete. The commands run on the server, but a client's console
-- completes only the commands its own realm registered: each client registers
-- every one (cl_commands.lua) and forwards what is typed (FORWARD) to the
-- server (sv_commands.lua), which runs it as that player.
--
--   Commands.COMMANDS                 the commands, { name, help, words, every, after }s
--   Commands.Complete(name, argString) the console's completions of a command line
--   Commands.BotNames()               the bot players' names, as this realm knows them (a client's: cl_commands.lua)
--   Commands.Add(name, run)           server: registers run(ply, args) as a command of COMMANDS

local Debug = nextbot2.debug.model

nextbot2.debug = nextbot2.debug or {}
local Commands = nextbot2.debug.commands or {}
nextbot2.debug.commands = Commands

-- The message forwarding a client's command, and the most arguments it carries.
Commands.FORWARD = "nextbot2.debug.command"
Commands.MAX_ARGS = 64

local LAYER_WORDS = { Debug.ALL_TOKEN, Debug.OFF_TOKEN, Debug.HELP_TOKEN }
for _, layer in ipairs (Debug.LAYERS) do LAYER_WORDS [#LAYER_WORDS + 1] = layer end

--- The bot players' names a command completes, which the realm that completes
--- one answers (cl_commands.lua); none until it does.
function Commands.BotNames () return {} end

-- Each command, its help, and the words its console completes: `words` for its
-- first argument, `every` for each of its arguments, and `after` for each
-- argument after a first argument it names; `names` where the whole of what is
-- typed is the start of a bot player's name.
Commands.COMMANDS =
{
	{ name = "nb2_debug", help = Debug.CommandHelp (), every = LAYER_WORDS },
	{
		name = "nb2_debug_select",
		help = "Selects the bot of that entity index or name for your overlays, else the one under your crosshair; 0 clears",
		names = true
	},
	{
		name = "nb2_debug_filter",
		help = "Limits your overlays to the bots of those entity indexes or classes; none clears the filter"
	},
	{
		name = "nb2_dump",
		help = "Writes the selected bot's last path search as JSON under garrysmod/data/" .. Debug.DUMP_DIR .. "/"
	},
	{
		name = "nb2_behavior_print",
		help = "Prints the behaviour of the bot of that entity index, else of the selected one, to your console"
	},
	{
		name = "nb2_select",
		help = "Selects the bots step tracing records: the one under your crosshair, an entity index, a class, or all",
		words = { "all" }
	},
	{
		name = "nb2_track",
		help = "nb2_track start [behavior vision locomotion body] | stop | clear",
		words = { "start", "stop", "clear" },
		after = { start = { "behavior", "vision", "locomotion", "body" } }
	},
	{
		name = "nb2_watch",
		help = "nb2_watch add COMPONENT KIND [PATTERN] | state PATH | list | clear [ID]",
		words = { "add", "state", "list", "clear" }
	},
	{ name = "nb2_report", help = "nb2_report [print | file] [SECONDS] [json]", every = { "print", "file", "json" } },
	{ name = "nb2_routes", help = "nb2_routes record | stop | dump", words = { "record", "stop", "dump" } },
	{ name = "nb2_probe", help = "nb2_probe X Y Z X Y Z [X Y Z...] | path", words = { "path" } }
}

local BY_NAME = {}
for _, command in ipairs (Commands.COMMANDS) do BY_NAME [command.name] = command end

-- The words a command completes at the last of the arguments typed.
local function WordsAt (command, tokens)
	if command.every then return command.every end
	if #tokens == 1 then return command.words end
	return command.after and command.after [tokens [1]]
end

-- A word begins with the typed token, in any case.
local function Begins (word, token)
	return string.upper (string.sub (word, 1, #token)) == string.upper (token)
end

-- The names beginning with what is typed, taken whole (a name may hold spaces,
-- and the console may have quoted it), each quoted where it holds a space so
-- the command reads it as one argument.
local function CompleteNames (name, argString)
	local typed = string.gsub (string.gsub (argString, "^%s+", ""), "\"", "")
	local lines = {}
	for _, bot in ipairs (Commands.BotNames ()) do
		if Begins (bot, typed) then
			lines [#lines + 1] = name .. " " .. (string.find (bot, "%s") and "\"" .. bot .. "\"" or bot)
		end
	end
	return lines
end

--- The console's completions of a command line: the arguments typed, the last
--- completed by each word of the command's beginning with it, in any case; a
--- command of `names`, by each bot player's name beginning with all that is typed.
function Commands.Complete (name, argString)
	local command = BY_NAME [name]
	if not command then return {} end
	if command.names then return CompleteNames (name, argString) end
	local tokens = {}
	for token in string.gmatch (argString, "%S+") do tokens [#tokens + 1] = token end
	-- a line ending in a space begins a new argument
	if #tokens == 0 or string.find (argString, "%s$") then tokens [#tokens + 1] = "" end
	local words = WordsAt (command, tokens)
	if not words then return {} end
	local typed = table.concat (tokens, " ", 1, #tokens - 1)
	local head = name .. " " .. (typed ~= "" and typed .. " " or "")
	local lines = {}
	for _, word in ipairs (words) do
		if Begins (word, tokens [#tokens]) then lines [#lines + 1] = head .. word end
	end
	return lines
end
