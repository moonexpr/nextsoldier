-- The CLuaNextBotPlayer: a bot player run by a brain. GMod's NextBotPlayer<CGMOD_Player> is to it
-- what NextBotPlayer<CTFPlayer> is to TF2's CTFBot: the player with an INextBot in it, which this
-- gives a brain, an instance of a BOT class. The brain coordinates the bot: base_nextbot2's
-- interface for it (its profile, its root in the engine's Behavior, its life and hooks) and what a
-- player has besides: the console commands it runs (its parts commands) and the user command it
-- is given each tick (usercmd). The player is handed to it as me, as the engine's stack hands an
-- action its bot: every method of a brain is (brain, me, ...), and nothing of the brain is put in
-- the player, whose own methods (GMod's Player and Entity) stay its own. Its components
-- (ILocomotion, IBody, IVision) answer the engine from Lua actors (actors, nextbot2.engine.Actor),
-- each its brain's, so what the engine asks of them (a path follower's Approach, an action's
-- AimHeadTowards) becomes the keys it presses.
--
-- A class is a table registered by name (Register), its Base another's name; the root of them all
-- is base_nextbot_player. Its file is in a nextbots/ folder (LoadFolders): an addon's
-- lua/nextbots/, a gamemode's <folder>/entities/nextbots/, beside its entities/ and weapons/ but
-- not an entity's: a class to a file (<class>.lua) or to a folder (<class>/: init.lua, shared.lua,
-- cl_init.lua), run with the global BOT its table and registered under its name. A bot is made of one
-- (Create), or an existing bot player made one (Attach), on a server where the binary has
-- given bot players an intention (player.CreateNextBot2), else a plain bot player run from Lua
-- alone. Either is a regular player in the game: its team, spawns, health, loadout and death are
-- the gamemode's, as any player's, and its class hears of them. The mode hosting them installs
-- the services they reach the game through (Install, SERVICES) before it makes any.
local Port = core.port
local G = _G
local error, ipairs, pairs, rawget, setmetatable, tostring, type = error, ipairs, pairs, rawget, setmetatable, tostring, type
local string_sub, table_insert, table_sort = string.sub, table.insert, table.sort
module ("nextbot2.player")

-- What a CLuaNextBotPlayer reaches the game through, each a function, and Engine, the binary's
-- nextbot2.engine (a table, which says why it is not bound in its `refused`):
--   CreateBot(name) -> a bot player, or nil (no slot): one whose intention runs the engine's
--     Behavior where the binary is bound (player.CreateNextBot2), else a plain one
--     (player.CreateNextBot)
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
-- A folder class's files, by realm, laid out as GMod lays out a folder of Lua it loads: what the
-- server runs, what both do, what a client runs.
FILES = { server = "init.lua", shared = "shared.lua", client = "cl_init.lua" }
-- The global a class's files fill while they run: the brain's class.
GLOBAL = "BOT"

-- What the folders are read through, GMod's own on the server and a client:
--   Find(dir) -> the files, then the folders, in dir (a LUA path ending in /: file.Find(dir .. "*",
--     "LUA"))
--   Include(path) runs a file (include); Send(path) sends it to clients (AddCSLuaFile)
LOADER = Port.New ("NextBotPlayer folders", { "Find", "Include", "Send" })

-- The installed services are read as nextbot2.player.current.

local classes = {}
-- The live bots, by player: each one's brain.
local brains = setmetatable ({}, { __mode = "k" })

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

-- The file that runs a class in realm ("server" or "client"), and whether the server sends it
-- first; nil when the class has none for the realm. A folder's init.lua sends its client files
-- itself; a file of its own, or a folder's shared.lua alone, is sent here.
local function Entry (loader, root, name, realm)
	local files, folders = loader.Find (root)
	local file, folder = Contains (files, name .. ".lua"), Contains (folders, name)
	if file and folder then
		error ("NextBotPlayer class " .. name .. " is both " .. root .. name .. ".lua and " .. root .. name .. "/", 3)
	end
	if file then return root .. name .. ".lua", true end
	if not folder then error ("no NextBotPlayer class " .. name .. " in " .. root, 3) end
	local dir = root .. name .. "/"
	local own = loader.Find (dir)
	local first = realm == "server" and FILES.server or FILES.client
	if Contains (own, first) then return dir .. first, false end
	if Contains (own, FILES.shared) then return dir .. FILES.shared, true end
	return nil
end

-- Loads the class name in root for realm ("server" or "client") through loader (LOADER): its file
-- run with BOT a fresh table (its Folder the class's path from the LUA root), then registered under
-- name and refreshed in its live bots' brains (Refresh), BOT given back as it was. The class, or nil
-- when it has no file for the realm.
function LoadClass (loader, root, name, realm)
	local path, send = Entry (loader, root, name, realm)
	if not path then return nil end
	if send and realm == "server" then loader.Send (path) end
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

-- Loads every class in the folders (Roots) for realm ("server" or "client") through loader
-- (LOADER), in order and each folder's in name order; a class's base is read when the class is
-- used (Get), so a class may come before it. The names loaded, in order.
function LoadFolders (loader, gamemode, realm)
	LOADER:Check (loader)
	local loaded = {}
	for _, root in ipairs (Roots (gamemode)) do
		for _, name in ipairs (Names (loader, root)) do
			if LoadClass (loader, root, name, realm) then loaded [#loaded + 1] = name end
		end
	end
	return loaded
end

-------------------------------------------------------------------------------
-- Bots

-- The class a player is a bot of, or nil.
function Of (ply)
	local brain = brains [ply]
	return brain and brain.ClassName
end

-- A bot's brain, or nil for a player that is none: what an action handed the player (me) reaches
-- its brain by.
function Brain (ply) return brains [ply] end

-- The live bots, a list.
function All ()
	local list = {}
	for ply in pairs (brains) do list [#list + 1] = ply end
	return list
end

-- A brain's class is what it reads through to, its profile's copies each to its class's table.
local function Adopt (brain, class)
	setmetatable (brain, { __index = class })
	for _, key in ipairs (class.ProfileTables or {}) do
		local own = rawget (brain, key)
		if own then setmetatable (own, { __index = class [key] }) end
	end
end

-- Makes an existing bot player (one made by services.CreateBot) a bot of the class named: a brain
-- of its own, an instance of the class (its ClassName the name), handed the player in its
-- Initialize.
function Attach (ply, name)
	local brain = { ClassName = name }
	Adopt (brain, Get (name))
	brains [ply] = brain
	brain:Initialize (ply)
	return ply
end

-- A class registered again (its file reloaded) reaches the live bots of it: each one's brain reads
-- through to the new class, its profile's copies to the new class's tables; what is the brain's
-- own (its profile's values, its state) is kept, and Initialize does not run again. How many.
function Refresh (name)
	local class
	local count = 0
	for _, brain in pairs (brains) do
		if brain.ClassName == name then
			class = class or Get (name)
			Adopt (brain, class)
			count = count + 1
		end
	end
	return count
end

-- A bot of the class named, called botName, a regular player in the game: nil when the game made
-- no player (no slot). Without the binary it is a plain bot player its class runs from Lua alone
-- (state.unbound says why).
function Create (name, botName)
	Get (name)
	local services = current or error ("no NextBotPlayer services installed (nextbot2.player.Install)", 2)
	local ply = services.CreateBot (botName)
	if not ply then return nil end
	return Attach (ply, name)
end

-------------------------------------------------------------------------------
-- The game's hooks, which reach only its bots

-- Each reaches a bot's brain, handing it the player.
local HOOKS =
{
	-- each tick's command, the bot's own
	StartCommand = function (ply, cmd)
		local brain = brains [ply]
		if brain then brain:StartCommand (ply, cmd) end
	end,
	-- each life
	PlayerSpawn = function (ply)
		local brain = brains [ply]
		if brain then brain:OnSpawn (ply) end
	end,
	-- hurt, before the damage is taken, as a NextBot's OnInjured
	EntityTakeDamage = function (target, dmg)
		local brain = brains [target]
		if brain then brain:OnInjured (target, dmg) end
	end,
	DoPlayerDeath = function (ply, _, dmg)
		local brain = brains [ply]
		if brain then brain:OnKilled (ply, dmg) end
	end,
	-- after the game has done it: damage it let through, and the death among the death hooks
	PlayerHurt = function (ply, attacker, healthLeft, damage)
		local brain = brains [ply]
		if brain then brain:OnHurt (ply, attacker, healthLeft, damage) end
	end,
	PlayerDeath = function (ply, inflictor, attacker)
		local brain = brains [ply]
		if brain then brain:OnDied (ply, inflictor, attacker) end
	end,
	Think = function ()
		local now = current.Now ()
		for ply, brain in pairs (brains) do
			brain:UpdateUnbound (ply, now)
			brain:Think (ply)
			brain:BodyUpdate (ply)
		end
	end,
	EntityRemoved = function (ent)
		local brain = brains [ent]
		if not brain then return end
		brains [ent] = nil
		brain:OnRemove (ent)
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
