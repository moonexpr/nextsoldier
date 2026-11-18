-- The console commands a CLuaNextBotPlayer runs (nextsoldier.player's RunCommand): a line split
-- into commands as Source's CCommand splits one, and the +/- commands holding a player's keys.
-- What each command does is the player's (its class's OnCommand, a player's own, Lua's).
local Usercmd = nextsoldier.player.usercmd
local concat, insert = table.concat, table.insert
local ipairs, type = ipairs, type
module ("nextsoldier.player.commands")

-- One command's words: those in double quotes one word, the quotes left off.
local function Words (text)
	local words = {}
	local at = 1
	while true do
		local start = text:find ("%S", at)
		if not start then break end
		if text:sub (start, start) == '"' then
			local close = text:find ('"', start + 1, true) or #text + 1
			insert (words, text:sub (start + 1, close - 1))
			at = close + 1
		else
			local stop = (text:find ("%s", start) or #text + 1) - 1
			insert (words, text:sub (start, stop))
			at = stop + 1
		end
	end
	return words
end

-- One command from its text, or nil for one with no words.
local function Command (text)
	local words = Words (text)
	if #words == 0 then return nil end
	local name = words [1]
	local args = {}
	for i = 2, #words do args [i - 1] = words [i] end
	local argStr = text:match ("^%s*[^%s]+%s*(.-)%s*$") or ""
	return
	{
		name = name,
		args = args,
		argStr = argStr
	}
end

-- The commands of a line: split at semicolons and line ends outside double quotes, the blank
-- ones left out. Each is { name, args (its words after its name), argStr (the text after its
-- name, as given) }.
function Parse (text)
	local commands = {}
	local current = {}
	local quoted = false
	local function Finish ()
		local command = Command (concat (current))
		if command then insert (commands, command) end
		current = {}
	end
	for i = 1, #text do
		local c = text:sub (i, i)
		if c == '"' then quoted = not quoted end
		if not quoted and (c == ";" or c == "\n") then
			Finish ()
		else
			insert (current, c)
		end
	end
	Finish ()
	return commands
end

-- The held keys after a command: +name holds the key named (Usercmd.BUTTONS) and -name lets it
-- go, names free of case; nil for any other command.
function Hold (held, name)
	if type (name) ~= "string" then return nil end
	local sign, key = name:sub (1, 1), name:sub (2):lower ()
	if (sign ~= "+" and sign ~= "-") or not Usercmd.BUTTONS [key] then return nil end
	if sign == "+" then return Usercmd.Press (held, key) end
	return Usercmd.Release (held, key)
end
