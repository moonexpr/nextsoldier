-- The CLuaNextBotPlayer: a bot player run by an input controller. GMod's
-- NextBotPlayer<CGMOD_Player> is to it what NextBotPlayer<CTFPlayer> is to TF2's CTFBot: the
-- player with an INextBot in it, which this gives an input controller, an instance of a BOT class.
-- The input controller coordinates the bot player: base_nextbot2's interface for it (its profile, its
-- root in the engine's Behavior, its life and hooks) and what a player has besides: the console
-- commands it runs (its parts commands) and the user command it is given each tick (vinputcmd). The
-- player is handed to it as me, as the engine's stack hands an action its actor: every method of an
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
-- controller is the server's alone: clients simulate no bot player's input controller, so this module,
-- its parts and its classes run on the server and nothing of them is sent; a class that draws
-- something on clients sends its own files from its init.lua, as any addon does. A bot player is made of
-- one (Create), or an existing bot player made one (Attach), only on a server where the binary has
-- given bot players an intention (nextbot2.engine.CreateBotPlayer) and walks them along their paths: with no
-- binary, or one that follows no path, none is made, and Refused says why (nothing of a bot player
-- player runs from Lua alone). It is a regular player in the game: its team, spawns, health,
-- loadout and death are the gamemode's, as any player's, and its class hears of them. The mode
-- hosting them installs the services they reach the game through (Install, SERVICES) before it
-- makes any.
local Port = core.port
local G = _G
local error, ipairs, pairs, rawget, setmetatable, tostring, type = error, ipairs, pairs, rawget, setmetatable, tostring, type
local string_sub, table_insert, table_sort = string.sub, table.insert, table.sort
module ("nextbot2.player")

--- The port `Install` holds the services to: what a bot player reaches the game through, each a
--- plain function, called with no receiver. Beside them, the services carry `Engine`, the binary's
--- `nextbot2.engine`, or a table whose `refused` says why it is not bound.
---@class nextbot2.player.SERVICES
---@type nextbot2.player.SERVICES
---@field CreateBot fun(name: string): bot: Player|nil Makes a bot player called `name` whose intention
--- runs the engine's Behavior, or nil where the game made no player. NextBot2's is
--- `nextbot2.engine.CreateBotPlayer`, called only where `Refused` gives no reason.
---@field Now fun(): now: number The game's time, in seconds: GMod's `CurTime`.
---@field Angle fun(pitch: number, yaw: number, roll: number): angle: Angle Makes the engine's Angle:
--- GMod's `Angle`.
---@field RunConCommand fun(ply: Player, name: string, args: table, argStr: string): ran: boolean Runs a
--- console command of Lua's as the player, and answers whether one ran: GMod's `concommand.Run`.
---@field AddHook fun(name: string, id: string, fn: function): nil Adds a game hook: GMod's `hook.Add`.
SERVICES = Port.New ("NextBotPlayer services", { "CreateBot", "Now", "Angle", "RunConCommand", "AddHook" })

--- The identifier the module's game hooks are added under.
HOOK_ID = "nextbot2.player"

--- The class every class derives from in the end.
ROOT_CLASS = "base_nextbot_player"

--- Where an addon's classes are, from the Lua root.
FOLDER = "nextbots/"
--- Where a gamemode's classes are, under its own folder, beside its `entities/` and `weapons/`.
GAMEMODE_FOLDER = "/entities/nextbots/"
--- The file a folder class runs, as a folder entity's server runs its `init.lua`.
INIT = "init.lua"
--- The global a class's files fill while they run: the input controller's class.
GLOBAL = "BOT"

--- The port class files are read through, each a plain function. NextBot2 hands `LoadFolders`
--- GMod's own on the server.
---@class nextbot2.player.LOADER
---@type nextbot2.player.LOADER
---@field Find fun(dir: string): files: table, folders: table What is in `dir`, a path from the Lua root
--- ending in `/`: its files, then its folders. GMod's is `file.Find (dir .. "*", "LUA")`.
---@field Include fun(path: string): nil Runs a file: GMod's `include`.
LOADER = Port.New ("NextBotPlayer folders", { "Find", "Include" })

local classes = {}
-- The live bot players, by player: each one's input controller.
local inputControllers = setmetatable ({}, { __mode = "k" })

-------------------------------------------------------------------------------
-- Classes

--- Registers a class under a name. Its `Base` field names the class it derives from; a class with
--- none derives from nothing, since `Get` links a class only to the base it names. A name
--- registered again is replaced: bot players made afterwards use the new class, and live bot players do once
--- `Refresh` is called. A class file in a `nextbots/` folder is registered as it loads.
---@param name string The class's name.
---@param class table Its fields and methods.
---@return table class The class.
function Register (name, class)
	if type (name) ~= "string" then error ("a class is registered by a name, not " .. tostring (name), 2) end
	if type (class) ~= "table" then error ("class " .. name .. " is not a table", 2) end
	classes [name] = class
	return class
end

--- Whether a class is registered under a name. `Get` raises an error for an unknown name, so a
--- class file that reads what its last load left on the class asks this first.
---@param name string The class's name.
---@return boolean registered True where a class is registered under it.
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

--- The class named, wired to read through to its base: its fields and methods, and each of its
--- profile tables (those its `ProfileTables` lists) through to the base's table of the same name. A
--- class may be loaded before its base, since the chain is resolved here, when the class is used.
--- Refused with an error where the class or any base in its chain is not registered, or where a
--- class is its own base.
---@param name string The class's name.
---@return table class The class.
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

--- The folders classes are read from, in order: `nextbots/` (every addon's `lua/nextbots/`), then
--- `<FolderName>/entities/nextbots/` for the gamemode's chain of bases, from its outermost base down
--- to the gamemode itself. A class read later replaces one of the same name, so a derived
--- gamemode's class replaces its base's, and both replace an addon's.
---@param gamemode? table The gamemode's table (`FolderName`, `BaseClass`), as `gmod.GetGamemode ()`
--- returns it; with none, only the addons' folder is read.
---@return table roots The folders, a list of paths from the Lua root, each ending in `/`.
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

--- Loads one class: runs its file with the global `BOT` set to a fresh table, whose `Folder` is the
--- class's path from the Lua root, registers the table under the class's name, refreshes the live
--- bot players of it (`Refresh`) and puts `BOT` back as it was. A name that is both a file and a folder, is
--- neither, or is a folder without `init.lua` is refused with an error.
---@param loader nextbot2.player.LOADER What the files are read through.
---@param root string A folder from the Lua root, ending in `/`, such as `"nextbots/"`.
---@param name string The class: `<root><name>.lua`, or the folder `<root><name>/` with an `init.lua`.
---@return table class The class.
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

--- Loads every class in the `nextbots/` folders, in the order `Roots` gives them and each folder's
--- classes in name order. A later class of a name replaces an earlier one. NextBot2 calls this once,
--- from the `Initialize` hook on the server, with GMod's `file.Find` and `include`; calling it again
--- reloads every class.
---@param loader nextbot2.player.LOADER What the files are read through.
---@param gamemode? table The gamemode's table (`FolderName`, `BaseClass`), as `gmod.GetGamemode ()`
--- returns it; with none, only the addons' folder is read.
---@return table names The names of the classes loaded, a list in the order they loaded.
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
-- Bot players

--- The name of the class a player is a bot player of.
---@param ply Player The player.
---@return string|nil class The class's name, or nil for a player that is no bot player of this module.
function Of (ply)
	local inputController = inputControllers [ply]
	return inputController and inputController.ClassName
end

--- A bot player's input controller: how an action, handed the player as `me`, reaches the bot player's methods
--- and state.
---@param ply Player The player.
---@return table|nil inputController Its input controller, or nil for a player that is no bot player of
--- this module.
function InputController (ply) return inputControllers [ply] end

-- The live bot players as a list, kept until one starts or stops being driven (Driven); nil while stale.
local driven = nil

--- The bot players NextBot2 drives, as one array kept until a bot player starts or stops being driven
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
--- which only the binary tells from an engine bot player (`nextbot2.engine.IsNextBotPlayer`); where the
--- binary is missing, unbound or has no such reader, `includeRegular` is refused naming why.
---@param bots table A list of players.
---@param includeRegular? boolean Whether GMod's own NextBot players are listed too.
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

--- Makes an existing bot player one of a class: it gets an input controller of its own, whose
--- `ClassName` is the class's name, and the controller's `Initialize (ply)` runs. `Create` calls
--- this, and a mode calls it to take over a bot player something else made. Refused with an error
--- where `Refused` gives a reason (with that reason), and where the class or a base of it is not
--- registered. A player made any other way, such as by GMod's `player.CreateNextBot`, is one the
--- engine runs no actions on.
---@param ply Player A bot player made by `nextbot2.engine.CreateBotPlayer`.
---@param name string A registered class.
---@return Player ply The player.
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

--- Points every live bot player of a class at the class as it is registered now: each input controller
--- reads through to the new class, and its profile's copies to the new class's tables. What is the
--- controller's own (its profile's values, its `state`) is kept, and `Initialize` does not run
--- again. `LoadClass` calls this, so a class file reloaded reaches its live bot players.
---@param name string The class's name.
---@return number count How many bot players were refreshed.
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

--- What `Create` gives as its reason where the game made no player.
NO_SLOT = "the game made no player (no slot free)"

--- Why no bot player can be made on this server. A bot player's tree, keys and walks are the
--- engine's, so none can be made where the binary is not installed or did not bind (the reason is
--- `nextbot2.engine`'s `refused`), where the engine lacks `Insert` or `DispatchVInputs`, searches
--- for no path (its `ComputePathRefused`), follows none (its `DispatchVInputsPathRefused`) or
--- measures no hull against the mesh (its `HullClearanceRefused`). A full server is not among them:
--- only `Create` finds that out.
--- Refused with an error where no services are installed.
---@return string|nil why The reason, or nil where a bot player can be made.
function Refused ()
	local services = current or error ("no NextBotPlayer services installed (nextbot2.player.Install)", 2)
	local engine = services.Engine
	if engine.refused then return "nextbot2.engine is not bound: " .. tostring (engine.refused) end
	if not (engine.Insert and engine.DispatchVInputs) then
		return "nextbot2.engine dispatches no bot player's VInputs"
	end
	if not engine.ComputePath then
		return "nextbot2.engine searches for no path: " .. tostring (engine.ComputePathRefused)
	end
	if engine.DispatchVInputsPathRefused then
		return "nextbot2.engine follows no path: " .. tostring (engine.DispatchVInputsPathRefused)
	end
	if engine.HullClearanceRefused then
		return "nextbot2.engine measures no hull's clearance: " .. tostring (engine.HullClearanceRefused)
	end
	return nil
end

--- Makes a bot player of a class through the services' `CreateBot`, which NextBot2 sets to
--- `nextbot2.engine.CreateBotPlayer`. It is a regular player: its team, spawn, health and loadout are
--- the gamemode's. Refused with an error where the class or a base of it is not registered, or where
--- no services are installed.
---@param name string A registered class.
---@param botName string The player's name in the game.
---@return Player|nil bot The player, or nil where none was made.
---@return string|nil why Why none was made: what `Refused` answers, or `NO_SLOT` where the game made no
--- player.
function Create (name, botName)
	Get (name)
	local refused = Refused ()
	if refused then return nil, refused end
	local ply = current.CreateBot (botName)
	if not ply then return nil, NO_SLOT end
	return Attach (ply, name)
end

-------------------------------------------------------------------------------
-- The game's hooks, which reach only its bot players

-- Each reaches a bot player's input controller, handing it the player.
local HOOKS =
{
	-- each tick's command, the bot player's own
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
		-- told first, so whoever its OnRemove tells can still reach it
		inputController:OnRemove (ent)
		inputControllers [ent] = nil
		driven = nil
	end
}

--- Installs what bot players reach the game through, and adds the game hooks that reach the bot players,
--- each under `HOOK_ID`: `StartCommand`, `PlayerSpawn`, `EntityTakeDamage`, `DoPlayerDeath`,
--- `PlayerHurt`, `PlayerDeath`, `Think` and `EntityRemoved`. Each does nothing for a player that is no
--- bot player of this module. NextBot2 installs GMod's own on the server as it loads, so a mode calls this
--- only to put something else in their place (a test's fakes, another way to make bot players).
--- Refused with an error where a service is missing or `Engine` is no table.
---@param services table The services, answering `SERVICES`, with an `Engine` table.
---@return table services The services, as installed.
function Install (services)
	SERVICES:Check (services)
	if type (services.Engine) ~= "table" then error ("NextBotPlayer services have no Engine", 2) end
	--- The installed services, nil until `Install` is called.
	---@type table|nil
	current = services
	for name, run in pairs (HOOKS) do services.AddHook (name, HOOK_ID, run) end
	return services
end
