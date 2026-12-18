-- The console commands a CLuaNextBotPlayer runs (nextbot2.player's RunCommand): a line split
-- into commands as Source's CCommand splits one, and the +/- commands holding a player's keys.
-- What each command does is the player's (its class's OnCommand, a player's own, Lua's).
local VInputCmd = nextbot2.player.vinputcmd
local concat, insert = table.concat, table.insert
local ipairs, type = ipairs, type
module ("nextbot2.player.commands")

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

--- Splits a line into its commands as the engine's `CCommand` does: at semicolons and line ends
--- outside double quotes, the blank ones left out. Words in double quotes are one word, without
--- the quotes.
---@param text string The line.
---@return table commands A list of `{ name, args, argStr }`: each command's name, the words after
--- it, and the text after it as given.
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

--- Applies a `+` or `-` key command to a mask of held keys: `+name` holds the button named and
--- `-name` lets it go.
---@param held number The mask of keys held now.
---@param name string A command's name, such as `"+attack"` or `"-attack"`, in any case.
---@return number|nil held The new mask, or nil where `name` is no `+` or `-` command of a button in
--- `nextbot2.player.vinputcmd.BUTTONS`.
function Hold (held, name)
	if type (name) ~= "string" then return nil end
	local sign, key = name:sub (1, 1), name:sub (2):lower ()
	if (sign ~= "+" and sign ~= "-") or not VInputCmd.BUTTONS [key] then return nil end
	if sign == "+" then return VInputCmd.Press (held, key) end
	return VInputCmd.Release (held, key)
end
