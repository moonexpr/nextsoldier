-- The NextBot debug layer's wire (nextbot2.debug.wire), both realms: what
-- the controller (sv.lua) sends an admin's view (cl.lua), as one net message
-- carrying an event's name and its fields (vectors stay vectors). Sandcastle's
-- wetsands defines each event's fields bit by bit; here they go as tables, so
-- the controller keeps what it sends small (sv.lua's COST_AREAS).
--
--   Wire.Allowed(ply)                     who may run the nb2_* commands
--   Wire.COMMANDS                         the nb2_* commands, { name, help, words }s
--   Wire.Complete(name, argString)        the console's completions of a command line
--   Wire.Send(name, fields, recipients)   server (sv_wire.lua): to a player or a list
--   Wire.Command(name, run)               server (sv_wire.lua): registers run(ply, args) as a command
--   Wire.Listen(name, fn)                 client (cl_wire.lua): fn(fields) on each one
--
-- Events: state, path, cost, behavior, nav, notes, npc_removed, mark.
--
-- The commands run on the server, but a client's console completes only the
-- commands its own realm registered: each client registers every one, with its
-- completions and help (cl_wire.lua), and sends what is typed to the server
-- (FORWARD), which runs it as that player.

local Debug = nextbot2.debug.model

nextbot2.debug = nextbot2.debug or {}
local NbDebug = nextbot2.debug.wire or {}
nextbot2.debug.wire = NbDebug

-- The events' message, and the message forwarding a client's command.
NbDebug.MESSAGE = "nextbot2.debug"
NbDebug.FORWARD = "nextbot2.debug.command"
-- The most arguments a forwarded command carries.
NbDebug.MAX_ARGS = 64

-- Superadmins (the commands change what the server records of its actors).
function NbDebug.Allowed (ply)
	return IsValid (ply) and ply:IsSuperAdmin ()
end

local LAYER_WORDS = { Debug.ALL_TOKEN, Debug.OFF_TOKEN, Debug.HELP_TOKEN }
for _, layer in ipairs (Debug.LAYERS) do LAYER_WORDS [#LAYER_WORDS + 1] = layer end

-- Each command, its help, and the words its console completes: `words` for its
-- first argument, `every` for each of its arguments, and `after` for each
-- argument after a first argument it names.
NbDebug.COMMANDS =
{
	{ name = "nb2_debug", help = Debug.CommandHelp (), every = LAYER_WORDS },
	{
		name = "nb2_debug_select",
		help = "Selects the bot of that entity index for your overlays, else the one under your crosshair; 0 clears"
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
for _, command in ipairs (NbDebug.COMMANDS) do BY_NAME [command.name] = command end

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

--- The console's completions of a command line: the arguments typed, the last
--- completed by each word of the command's beginning with it, in any case.
function NbDebug.Complete (name, argString)
	local command = BY_NAME [name]
	if not command then return {} end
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
