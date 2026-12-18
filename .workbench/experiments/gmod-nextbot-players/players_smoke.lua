-- How a player made by GMod's own player.CreateNextBot is told apart, in Lua on the server, from
-- an engine bot (player.CreateBot, or the "bot" console command) and from a bot player NextBot2
-- drives (player.CreateNextBot2): experiments/gmod-nextbot-players. Installed by that
-- experiment's run.sh through run_srcds_smoke_linux.sh, NextBot2 and foundation linked beside it.
-- It makes one player of each kind, then asks each the same candidates: GMod's own (IsBot,
-- IsPlayer, IsNextBot, GetClass, the FL_FAKECLIENT flag, its ids), every Entity or Player method
-- with "Bot" in its name that only reads (Is, Get, Has) called with no argument, a few internal
-- variables, the keys of its save table that the engine bot's lacks or has more, the binary's
-- nextbot2.engine readers (IsNextBotPlayer, IsNextBot2, Stack, GroupStack, VInputsReport,
-- PathOutcome) and nextbot2.player.Of. Then it asks each FindPlayerKind (the method the answers
-- showed) and player.GetNextBots, the flags again, kicks GMod's NextBot player (the state broken
-- on purpose) and asks the kicked handle again. Every call is protected: an error is an answer.
-- Every line starts "[smoke]", kept in data/ns_smoke.txt.

-- foundation's world.sets, read once the map is up (its autorun may run after this file)
local Sets

local function Say (...)
	local parts = { "[smoke]" }
	for _, part in ipairs ({ ... }) do parts [#parts + 1] = tostring (part) end
	local line = table.concat (parts, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

-- How long after the map is up the players are made, and how long after that they are asked (the
-- "bot" command makes its bot a frame later, and a bot's first spawn takes a tick or two).
local START, SETTLE = 3, 2
-- How long after the kick the players are asked again.
local LATER = 3

-- The internal variables asked of each player by name.
local INTERNAL_VARIABLES = { "classname", "m_fFlags", "m_iName", "m_lifeState", "m_iszNetname" }

-- A method name that only reads, which is safe to call with no argument.
local function IsReader (name) return name:find ("^Is") or name:find ("^Get") or name:find ("^Has") end

-- An answer as text: an error as "error: <why>", a table by its size and first keys.
local function FormatAnswer (ok, ...)
	if not ok then return "error: " .. tostring ((...)) end
	local values = { ... }
	local parts = {}
	for i = 1, select ("#", ...) do
		local value = values [i]
		if istable (value) then
			local keys = {}
			for key in pairs (value) do keys [#keys + 1] = tostring (key) end
			table.sort (keys)
			parts [#parts + 1] = string.format ("table #%d {%s}", table.Count (value), table.concat (keys, ","))
		else
			parts [#parts + 1] = tostring (value)
		end
	end
	return #parts == 0 and "(nothing)" or table.concat (parts, " ")
end

local function Ask (fn, ...) return FormatAnswer (pcall (fn, ...)) end

-- The names on the Entity and Player metatables with "Bot" in them, sorted.
local function FindBotMethods ()
	local names = {}
	for _, meta in ipairs ({ FindMetaTable ("Entity"), FindMetaTable ("Player") }) do
		for name, value in pairs (meta) do
			if isstring (name) and isfunction (value) and name:find ("Bot") then names [name] = true end
		end
	end
	return Sets.Sorted (names)
end

local function FindSaveKeys (ply)
	local ok, saved = pcall (ply.GetSaveTable, ply, true)
	if not ok or not istable (saved) then return {} end
	local keys = {}
	for key in pairs (saved) do keys [key] = true end
	return keys
end

local function RecordPlayer (kind, ply, botMethods, engineBotKeys)
	if not IsValid (ply) then Say (kind, "no player made") return end
	local Engine = nextbot2 and nextbot2.engine
	Say (kind, "player", tostring (ply), "entindex", ply:EntIndex ())
	Say (kind, "IsBot",                    Ask (ply.IsBot, ply))
	Say (kind, "IsPlayer",                 Ask (ply.IsPlayer, ply))
	Say (kind, "IsNextBot",                ply.IsNextBot and Ask (ply.IsNextBot, ply) or "no such method")
	Say (kind, "GetClass",                 Ask (ply.GetClass, ply))
	Say (kind, "IsFlagSet(FL_FAKECLIENT)", Ask (ply.IsFlagSet, ply, FL_FAKECLIENT))
	Say (kind, "SteamID",                  Ask (ply.SteamID, ply))
	Say (kind, "SteamID64",                Ask (ply.SteamID64, ply))
	Say (kind, "AccountID",                Ask (ply.AccountID, ply))
	Say (kind, "UniqueID",                 Ask (ply.UniqueID, ply))
	Say (kind, "IPAddress",                Ask (ply.IPAddress, ply))
	Say (kind, "IsListenServerHost",       Ask (ply.IsListenServerHost, ply))
	Say (kind, "IsFullyAuthenticated",     Ask (ply.IsFullyAuthenticated, ply))
	Say (kind, "GetMoveType",              Ask (ply.GetMoveType, ply))
	for _, name in ipairs (botMethods) do
		if IsReader (name) then
			Say (kind, "method " .. name, Ask (ply [name], ply))
		else
			Say (kind, "method " .. name, "not called: not a reader")
		end
	end
	for _, name in ipairs (INTERNAL_VARIABLES) do
		Say (kind, "GetInternalVariable(" .. name .. ")", Ask (ply.GetInternalVariable, ply, name))
	end
	local keys = FindSaveKeys (ply)
	Say (kind, "save table keys",                     Sets.Count (keys))
	Say (kind, "save keys beyond the engine bot's",   table.concat (Sets.Sorted (Sets.Subtract (keys, engineBotKeys)), ","))
	Say (kind, "save keys the engine bot has beyond", table.concat (Sets.Sorted (Sets.Subtract (engineBotKeys, keys)), ","))
	if not Engine or Engine.refused then
		Say (kind, "nextbot2.engine", "absent", tostring (Engine and Engine.refused))
	else
		local asked = { "IsNextBotPlayer", "IsNextBot2", "Stack", "GroupStack", "VInputsReport", "PathOutcome" }
		for _, name in ipairs (asked) do
			Say (kind, "engine." .. name, Engine [name] and Ask (Engine [name], ply) or "no such function")
		end
	end
	Say (kind, "nextbot2.player.Of", nextbot2 and nextbot2.player and Ask (nextbot2.player.Of, ply) or "no nextbot2.player")
end

-- The method found, as a function: which kind of player ply is. The binary's reader
-- engine.IsNextBotPlayer checks the player's C++ class (NextBotPlayer<CGMOD_Player>), which GMod's
-- own NextBot player and NextBot2's share; nextbot2.player.Of knows NextBot2's by its class.
local function FindPlayerKind (ply)
	if not ply:IsBot () then return "human" end
	if nextbot2.player.Of (ply) then return "nextbot2" end
	if nextbot2.engine.IsNextBotPlayer (ply) then return "gmod_nextbot" end
	return "engine_bot"
end

-- What player.GetNextBots lists, without and with GMod's own NextBot players, as the kinds made.
local function ListNextBots (label, made)
	local kinds = {}
	for kind, ply in pairs (made) do kinds [ply] = kind end
	for _, regular in ipairs ({ false, true }) do
		local ok, list = pcall (player.GetNextBots, regular)
		local names = {}
		if ok then
			for _, ply in ipairs (list) do names [#names + 1] = kinds [ply] or tostring (ply) end
			table.sort (names)
		end
		Say ("GetNextBots", label, tostring (regular), ok and table.concat (names, ",") or "error: " .. tostring (list))
	end
end

-- What changes with time and not with kind: the flags and the crouch, asked again.
local function RecordState (label, made)
	for _, kind in ipairs ({ "engine_bot", "bot_command", "gmod_nextbot", "nextbot2" }) do
		local ply = made [kind]
		if IsValid (ply) then
			Say (kind, label, "m_fFlags", Ask (ply.GetInternalVariable, ply, "m_fFlags"), "Crouching", Ask (ply.Crouching, ply))
		end
	end
end

local function ClassifyAll (label, made)
	for _, kind in ipairs ({ "engine_bot", "bot_command", "gmod_nextbot", "nextbot2" }) do
		if made [kind] ~= nil then Say (kind, label, "FindPlayerKind", Ask (FindPlayerKind, made [kind])) end
	end
end

local function RecordAll (made)
	Say ("binary", "nextbot2 installed", tostring (util.IsBinaryModuleInstalled ("nextbot2")))
	Say ("functions", "player.CreateBot", tostring (player.CreateBot), "player.CreateNextBot",
		tostring (player.CreateNextBot), "player.CreateNextBot2", tostring (player.CreateNextBot2))
	local botMethods = FindBotMethods ()
	Say ("meta", "Entity/Player methods with Bot", table.concat (botMethods, ","))
	local engineBot = made.engine_bot or made.bot_command
	local engineBotKeys = IsValid (engineBot) and FindSaveKeys (engineBot) or {}
	for _, kind in ipairs ({ "engine_bot", "bot_command", "gmod_nextbot", "nextbot2" }) do
		if kind ~= "engine_bot" or made.engine_bot then
			local ok, why = pcall (RecordPlayer, kind, made [kind], botMethods, engineBotKeys)
			if not ok then Say (kind, "FAIL record", why) end
		end
	end
	RecordState ("state", made)
	ClassifyAll ("classify", made)
	ListNextBots ("list", made)
	-- the state broken on purpose: GMod's NextBot player kicked, its handle kept
	local kicked = made.gmod_nextbot
	if IsValid (kicked) then kicked:Kick ("smoke") end
	timer.Simple (LATER, function ()
		RecordState ("state later", made)
		ClassifyAll ("classify after the kick", made)
		ListNextBots ("list after the kick", made)
		local Engine = nextbot2 and nextbot2.engine
		if Engine and Engine.DrainPanicPool then Say ("done", "panics", FormatAnswer (pcall (Engine.DrainPanicPool))) end
		Say ("done")
	end)
end

local function MakePlayers ()
	local made = {}
	local before = Sets.Of (player.GetAll ())
	-- GMod may have no player.CreateBot: then the "bot" command is the only engine bot
	if player.CreateBot then
		local ok, bot = pcall (player.CreateBot, "ns_engine_bot")
		if not ok then Say ("engine_bot", "FAIL", bot) else made.engine_bot = bot end
	else
		Say ("engine_bot", "no player.CreateBot")
	end
	local ok2, gmodBot = pcall (player.CreateNextBot, "ns_gmod_nextbot")
	if not ok2 then Say ("gmod_nextbot", "FAIL", gmodBot) else made.gmod_nextbot = gmodBot end
	local ok3, nb2, why = pcall (player.CreateNextBot2, "ns_nextbot2")
	if not ok3 then Say ("nextbot2", "FAIL", nb2) elseif not nb2 then Say ("nextbot2", "refused", why) else made.nextbot2 = nb2 end
	game.ConsoleCommand ("bot\n")
	timer.Simple (SETTLE, function ()
		local known = Sets.Copy (before)
		for _, kind in ipairs ({ "engine_bot", "gmod_nextbot", "nextbot2" }) do
			if made [kind] then known [made [kind]] = true end
		end
		for _, ply in ipairs (player.GetAll ()) do
			if not known [ply] then made.bot_command = ply end
		end
		local recorded, err = pcall (RecordAll, made)
		if not recorded then Say ("FAIL", "record", err) end
	end)
end

file.Write ("ns_smoke.txt", "")
Say ("autorun")
hook.Add ("InitPostEntity", "ns_gmod_nextbot_players", function () timer.Simple (START, function ()
	Sets = world.sets
	local ok, err = pcall (MakePlayers)
	if not ok then Say ("FAIL", "make", err) end
end) end)
