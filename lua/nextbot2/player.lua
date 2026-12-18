-- The CLuaNextBotPlayer: a bot player run by an input controller. GMod's
-- NextBotPlayer<CGMOD_Player> is to it what NextBotPlayer<CTFPlayer> is to TF2's CTFBot: the
-- player with an INextBot in it, which this gives an input controller, an instance of a BOT class.
-- The input controller coordinates the bot: base_nextbot2's interface for it (its profile, its
-- root in the engine's Behavior, its life and hooks) and what a player has besides: the console
-- commands it runs (its parts commands) and the user command it is given each tick (usercmd). The
-- player is handed to it as me, as the engine's stack hands an action its bot: every method of an
-- input controller is (inputController, me, ...), and nothing of the input controller is put in
-- the player, whose own methods (GMod's Player and Entity) stay its own. Its components
-- (ILocomotion, IBody, IVision) answer the engine from the Lua tables nextbot2.player.Locomotion,
-- Body and Vision, through nextbot2.engine.OverrideComponent, each its input controller's, so what
-- the engine asks of them (a path follower's Approach, an action's AimHeadTowards) becomes the keys
-- it presses.
--
-- A class is a table registered by name (Register), its Base another's name; the root of them all
-- is base_nextbot_player. Its file is in a nextbots/ folder (LoadFolders): an addon's
-- lua/nextbots/, a gamemode's <folder>/entities/nextbots/, beside its entities/ and weapons/ but
-- not an entity's: a class to a file (<class>.lua) or to a folder (<class>/init.lua and what it
-- includes), run with the global BOT its table and registered under its name. An input
-- controller is the server's alone: clients simulate no bot's input controller, so this module,
-- its parts and its classes run on the server and nothing of them is sent; a class that draws
-- something on clients sends its own files from its init.lua, as any addon does. A bot is made of
-- one (Create), or an existing bot player made one (Attach), only on a server where the binary has
-- given bot players an intention (nextbot2.engine.CreateBotPlayer) and walks them along their paths: with no
-- binary, or one that follows no path, none is made, and Refused says why (nothing of a bot
-- player runs from Lua alone). It is a regular player in the game: its team, spawns, health,
-- loadout and death are the gamemode's, as any player's, and its class hears of them. The mode
-- hosting them installs the services they reach the game through (Install, SERVICES) before it
-- makes any.
local Port = core.port
local G = _G
local error, ipairs, pairs, rawget, setmetatable, tostring, type = error, ipairs, pairs, rawget, setmetatable, tostring, type
local string_sub, table_insert, table_sort = string.sub, table.insert, table.sort
module ("nextbot2.player")

-- What a CLuaNextBotPlayer reaches the game through, each a function, and Engine, the binary's
-- nextbot2.engine (a table, which says why it is not bound in its `refused`):
--   CreateBot(name) -> a bot player whose intention runs the engine's Behavior
--     (nextbot2.engine.CreateBotPlayer), or nil (no slot)
--   Now() -> the game's time (CurTime)
--   Angle(pitch, yaw, roll) -> the engine's Angle
--   RunConCommand(ply, name, args, argStr) -> whether a console command of Lua's ran
--     (concommand.Run)
--   AddHook(name, id, fn) (hook.Add)
SERVICES = Port.New ("NextBotPlayer services", { "CreateBot", "Now", "Angle", "RunConCommand", "AddHook" })

-- What the hooks call themselves.
HOOK_ID = "nextbot2.player"

-- The base every class comes to.
ROOT_CLASS = "base_nextbot_player"

-- Where the classes' files are, from the LUA root: an addon's folder, and a gamemode's under its
-- own folder, beside its entities/ and weapons/.
FOLDER = "nextbots/"
GAMEMODE_FOLDER = "/entities/nextbots/"
-- The file a folder class runs, as a folder entity's server runs its init.lua.
INIT = "init.lua"
-- The global a class's files fill while they run: the input controller's class.
GLOBAL = "BOT"

-- What the folders are read through, GMod's own on the server:
--   Find(dir) -> the files, then the folders, in dir (a LUA path ending in /: file.Find(dir .. "*",
--     "LUA"))
--   Include(path) runs a file (include)
LOADER = Port.New ("NextBotPlayer folders", { "Find", "Include" })

-- The installed services are read as nextbot2.player.current.

local classes = {}
-- The live bots, by player: each one's input controller.
local inputControllers = setmetatable ({}, { __mode = "k" })

-------------------------------------------------------------------------------
-- Classes

-- Registers class under name; Base names its base (none: the root's own). A name registered
-- again is replaced, so a reloaded class takes effect for bots made after, and for those already
-- made once it is refreshed (Refresh).
function Register (name, class)
	if type (name) ~= "string" then error ("a class is registered by a name, not " .. tostring (name), 2) end
	if type (class) ~= "table" then error ("class " .. name .. " is not a table", 2) end
	classes [name] = class
	return class
end

-- Whether a class is registered under name: what a class's file asks as it loads, before it reads
-- what its last load left on the class (Get refuses a name not registered).
function IsRegistered (name) return classes [name] ~= nil end

-- The chain of classes from name to the root, nearest first; an unknown one refused.
local function Chain (name)
	local chain = {}
	local seen = {}
	while name do
		local class = classes [name]
		if not class then error ("no NextBotPlayer class " .. tostring (name), 3) end
		if seen [name] then error ("NextBotPlayer class " .. name .. " is its own base", 3) end
		seen [name] = true
		chain [#chain + 1] = class
		name = rawget (class, "Base")
	end
	return chain
end

-- The class named, reading through to its base: its fields and methods, and each of its profile
-- tables (ProfileTables) through to its base's of the same name. Refused when it, or a base of
-- it, is not registered.
function Get (name)
	local chain = Chain (name)
	for i = #chain - 1, 1, -1 do
		local class, base = chain [i], chain [i + 1]
		setmetatable (class, { __index = base })
		for _, key in ipairs (class.ProfileTables or {}) do
			local own = rawget (class, key)
			if own and own ~= base [key] then setmetatable (own, { __index = base [key] }) end
		end
	end
	return chain [1]
end

-------------------------------------------------------------------------------
-- The folders

-- The folders the classes are read from, in order, each class again replacing the one before: the
-- addons', then the gamemode's (gamemode: its table, FolderName and BaseClass), from its base down,
-- so a derived gamemode's class replaces its base's, and both an addon's.
function Roots (gamemode)
	local chain, seen = {}, {}
	while gamemode and not seen [gamemode] do
		seen [gamemode] = true
		table_insert (chain, 1, gamemode.FolderName .. GAMEMODE_FOLDER)
		gamemode = gamemode.BaseClass
	end
	table_insert (chain, 1, FOLDER)
	return chain
end

local function Contains (list, wanted)
	for _, value in ipairs (list) do
		if value == wanted then return true end
	end
	return false
end

-- The file that runs a class: its own file, or its folder's init.lua. A name both a file and a
-- folder, or a folder without init.lua, is refused.
local function Entry (loader, root, name)
	local files, folders = loader.Find (root)
	local file, folder = Contains (files, name .. ".lua"), Contains (folders, name)
	if file and folder then
		error ("NextBotPlayer class " .. name .. " is both " .. root .. name .. ".lua and " .. root .. name .. "/", 3)
	end
	if file then return root .. name .. ".lua" end
	if not folder then error ("no NextBotPlayer class " .. name .. " in " .. root, 3) end
	local dir = root .. name .. "/"
	if not Contains (loader.Find (dir), INIT) then
		error ("NextBotPlayer class " .. name .. " has no " .. dir .. INIT .. " to run", 3)
	end
	return dir .. INIT
end

-- Loads the class name in root through loader (LOADER): its file run with BOT a fresh table (its
-- Folder the class's path from the LUA root), then registered under name and refreshed in its live
-- bots' input controllers (Refresh), BOT given back as it was. The class.
function LoadClass (loader, root, name)
	local path = Entry (loader, root, name)
	local previous = G [GLOBAL]
	local class = { Folder = root .. name }
	G [GLOBAL] = class
	loader.Include (path)
	G [GLOBAL] = previous
	Register (name, class)
	Refresh (name)
	return class
end

-- The class names in root, in name order: its .lua files and its folders.
local function Names (loader, root)
	local files, folders = loader.Find (root)
	local names = {}
	for _, file in ipairs (files) do
		if string_sub (file, -4) == ".lua" then names [#names + 1] = string_sub (file, 1, -5) end
	end
	for _, folder in ipairs (folders) do
		if not Contains (names, folder) then names [#names + 1] = folder end
	end
	table_sort (names)
	return names
end

-- Loads every class in the folders (Roots) through loader (LOADER), in order and each folder's in
-- name order; a class's base is read when the class is used (Get), so a class may come before it.
-- The names loaded, in order.
function LoadFolders (loader, gamemode)
	LOADER:Check (loader)
	local loaded = {}
	for _, root in ipairs (Roots (gamemode)) do
		for _, name in ipairs (Names (loader, root)) do
			LoadClass (loader, root, name)
			loaded [#loaded + 1] = name
		end
	end
	return loaded
end

-------------------------------------------------------------------------------
-- Bots

-- The class a player is a bot of, or nil.
function Of (ply)
	local inputController = inputControllers [ply]
	return inputController and inputController.ClassName
end

-- A bot's input controller, or nil for a player that is none: what an action handed the player (me) reaches
-- its input controller by.
function InputController (ply) return inputControllers [ply] end

-- The live bots as a list, kept until one starts or stops being driven (Driven); nil while stale.
local driven = nil

--- The bot players NextBot2 drives, as one array kept until a bot starts or stops being driven
--- (`Attach`, its removal), so a loop over it builds no table: `nextbot2.player.Iterator` walks it.
--- The array is shared, and a caller must not change it.
---@return table bots The players, a list in no particular order.
function Driven ()
	if driven then return driven end
	driven = {}
	for ply in pairs (inputControllers) do driven [#driven + 1] = ply end
	return driven
end

--- Walks the bot players NextBot2 drives, those `player.GetNextBots ()` lists, as GMod's
--- `player.Iterator` walks the players: `for i, ply in nextbot2.player.Iterator () do`. Its array
--- is `Driven ()`'s, kept until a bot player starts or stops being driven. The server's alone.
---@return function iterator `ipairs`' own.
---@return table bots The bot players, a list in no particular order, which the caller must not change.
---@return number start `0`.
function Iterator () return ipairs (Driven ()) end

-- The binary's reader of a NextBot player, engine.IsNextBotPlayer, or an error saying why there is
-- none: the binary is missing or unbound (its refused), or older than the reader.
local function NextBotPlayerReader ()
	local engine = current and current.Engine
	if not engine then error ("no NextBotPlayer services installed (nextbot2.player.Install)", 3) end
	if engine.refused then
		error ("GMod's own NextBot players are told apart by nextbot2.engine.IsNextBotPlayer, and "
			.. "nextbot2.engine is not bound: " .. tostring (engine.refused), 3)
	end
	if not engine.IsNextBotPlayer then error ("nextbot2.engine has no IsNextBotPlayer", 3) end
	return engine.IsNextBotPlayer
end

--- The bot players among `bots` that NextBot2 drives, in their order, as a new list: what
--- `player.GetNextBots` asks of `player.GetBots ()`. With `includeRegular`, also every other
--- NextBot player among them, those GMod's own `player.CreateNextBot` made and those of no class,
--- which only the binary tells from an engine bot (`nextbot2.engine.IsNextBotPlayer`); where the
--- binary is missing, unbound or has no such reader, `includeRegular` is refused naming why.
---@param bots table A list of players.
---@param includeRegular boolean? Whether GMod's own NextBot players are listed too.
---@return table bots A new list of players.
function NextBots (bots, includeRegular)
	local isNextBotPlayer = includeRegular and NextBotPlayerReader ()
	local list = {}
	for _, ply in ipairs (bots) do
		if inputControllers [ply] or isNextBotPlayer and isNextBotPlayer (ply) then list [#list + 1] = ply end
	end
	return list
end

-- An input controller's class is what it reads through to, its profile's copies each to its class's table.
local function Adopt (inputController, class)
	setmetatable (inputController, { __index = class })
	for _, key in ipairs (class.ProfileTables or {}) do
		local own = rawget (inputController, key)
		if own then setmetatable (own, { __index = class [key] }) end
	end
end

-- Makes an existing bot player (one made by services.CreateBot) a bot of the class named: an input controller
-- of its own, an instance of the class (its ClassName the name), handed the player in its
-- Initialize. Refused, saying why, on a server that makes no bot player (Refused).
function Attach (ply, name)
	local refused = Refused ()
	if refused then error ("no bot player is made here: " .. refused, 2) end
	local inputController = { ClassName = name }
	Adopt (inputController, Get (name))
	inputControllers [ply] = inputController
	driven = nil
	inputController:Initialize (ply)
	return ply
end

-- A class registered again (its file reloaded) reaches the live bots of it: each one's input controller reads
-- through to the new class, its profile's copies to the new class's tables; what is the input controller's
-- own (its profile's values, its state) is kept, and Initialize does not run again. How many.
function Refresh (name)
	local class
	local count = 0
	for _, inputController in pairs (inputControllers) do
		if inputController.ClassName == name then
			class = class or Get (name)
			Adopt (inputController, class)
			count = count + 1
		end
	end
	return count
end

-- Why no bot player can be made on this server, or nil where one can: the binary is not bound
-- (its engine says why in its `refused`), drives no bot player, searches for no path
-- (`ComputePathRefused`), follows none (`DrivePathRefused`), or measures no hull against the mesh
-- (`HullClearanceRefused`). A bot player's tree, keys and walks are the engine's: none runs without.
NO_SLOT = "the game made no player (no slot free)"

function Refused ()
	local services = current or error ("no NextBotPlayer services installed (nextbot2.player.Install)", 2)
	local engine = services.Engine
	if engine.refused then return "nextbot2.engine is not bound: " .. tostring (engine.refused) end
	if not (engine.Insert and engine.Drive) then return "nextbot2.engine drives no bot player" end
	if not engine.ComputePath then
		return "nextbot2.engine searches for no path: " .. tostring (engine.ComputePathRefused)
	end
	if engine.DrivePathRefused then return "nextbot2.engine follows no path: " .. tostring (engine.DrivePathRefused) end
	if engine.HullClearanceRefused then
		return "nextbot2.engine measures no hull's clearance: " .. tostring (engine.HullClearanceRefused)
	end
	return nil
end

-- A bot of the class named, called botName, a regular player in the game; or nil and why: the
-- server makes no bot player (Refused), or the game made no player (NO_SLOT).
function Create (name, botName)
	Get (name)
	local refused = Refused ()
	if refused then return nil, refused end
	local ply = current.CreateBot (botName)
	if not ply then return nil, NO_SLOT end
	return Attach (ply, name)
end

-------------------------------------------------------------------------------
-- The game's hooks, which reach only its bots

-- Each reaches a bot's input controller, handing it the player.
local HOOKS =
{
	-- each tick's command, the bot's own
	StartCommand = function (ply, cmd)
		local inputController = inputControllers [ply]
		if inputController then inputController:StartCommand (ply, cmd) end
	end,
	-- each life
	PlayerSpawn = function (ply)
		local inputController = inputControllers [ply]
		if inputController then inputController:OnSpawn (ply) end
	end,
	-- hurt, before the damage is taken, as a NextBot's OnInjured
	EntityTakeDamage = function (target, dmg)
		local inputController = inputControllers [target]
		if inputController then inputController:OnInjured (target, dmg) end
	end,
	DoPlayerDeath = function (ply, _, dmg)
		local inputController = inputControllers [ply]
		if inputController then inputController:OnKilled (ply, dmg) end
	end,
	-- after the game has done it: damage it let through, and the death among the death hooks
	PlayerHurt = function (ply, attacker, healthLeft, damage)
		local inputController = inputControllers [ply]
		if inputController then inputController:OnHurt (ply, attacker, healthLeft, damage) end
	end,
	PlayerDeath = function (ply, inflictor, attacker)
		local inputController = inputControllers [ply]
		if inputController then inputController:OnDied (ply, inflictor, attacker) end
	end,
	Think = function ()
		for ply, inputController in pairs (inputControllers) do
			inputController:UpdateMove (ply)
			inputController:Think (ply)
			inputController:BodyUpdate (ply)
		end
	end,
	EntityRemoved = function (ent)
		local inputController = inputControllers [ent]
		if not inputController then return end
		inputControllers [ent] = nil
		driven = nil
		inputController:OnRemove (ent)
	end
}

-- Installs the services the bots reach the game through (SERVICES, and Engine), and the game's
-- hooks that reach them.
function Install (services)
	SERVICES:Check (services)
	if type (services.Engine) ~= "table" then error ("NextBotPlayer services have no Engine", 2) end
	current = services
	for name, run in pairs (HOOKS) do services.AddHook (name, HOOK_ID, run) end
	return services
end
