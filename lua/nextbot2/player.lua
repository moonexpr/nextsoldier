-- The CLuaNextBotPlayer: a bot player run by a Lua class, as a CLuaNextBot is by its ENT. GMod's
-- NextBotPlayer<CGMOD_Player> is to it what NextBotPlayer<CTFPlayer> is to TF2's CTFBot: the
-- player with an INextBot in it, which this gives a class. The class has base_nextbot2's
-- interface (its profile, its root in the engine's Behavior, its life and hooks) and what a
-- player has besides: the console commands it runs (its parts commands) and the user command
-- it is given each tick (usercmd). Its components (ILocomotion, IBody, IVision) answer the
-- engine from Lua actors (actors, nextbot2.engine.Actor), so what the engine asks of
-- them (a path follower's Approach, an action's AimHeadTowards) becomes the keys it presses.
--
-- A class is a table registered by name (Register), its Base another's name; the root of
-- them all is base_nextbot_player (its part of the same name). A bot is made of one
-- (Create), or an existing bot player made one (Attach), on a server where the binary has
-- given bot players an intention (player.CreateNextBot2), else a plain bot player run from Lua
-- alone. Either is a regular player in the game: its team, spawns, health, loadout and death are
-- the gamemode's, as any player's, and its class hears of them. The mode hosting them installs
-- the services they reach the game through (Install, SERVICES) before it makes any.
local Port = core.port
local error, ipairs, pairs, rawget, setmetatable, tostring, type = error, ipairs, pairs, rawget, setmetatable, tostring, type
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

-- The installed services are read as nextbot2.player.current.

local classes = {}
-- The live bots, by player: the class each is.
local bots = setmetatable ({}, { __mode = "k" })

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
-- Bots

-- The class a player is a bot of, or nil.
function Of (ply) return bots [ply] end

-- The live bots, a list.
function All ()
	local list = {}
	for ply in pairs (bots) do list [#list + 1] = ply end
	return list
end

-- Makes an existing bot player (one made by services.CreateBot) a bot of the class named: the
-- class's fields and methods, base first, go in its entity table, where a player's own reads
-- find them, and then its Initialize runs.
function Attach (ply, name)
	local chain = Chain (name)
	Get (name)
	local own = ply:GetTable ()
	for i = #chain, 1, -1 do
		for key, value in pairs (chain [i]) do own [key] = value end
	end
	own.Base = nil
	own.NextBotPlayerClass = name
	bots [ply] = name
	ply:Initialize ()
	return ply
end

-- A class registered again (its file reloaded) reaches the live bots of it: its methods, base
-- first, go in each one's entity table again, over the ones Attach put there; what is each bot's
-- own (its profile's copies, its state) is kept, and Initialize does not run again. How many.
function Refresh (name)
	local chain = Chain (name)
	Get (name)
	local count = 0
	for ply, class in pairs (bots) do
		if class == name then
			local own = ply:GetTable ()
			for i = #chain, 1, -1 do
				for key, value in pairs (chain [i]) do
					if type (value) == "function" then own [key] = value end
				end
			end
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

local function Bot (ply)
	return ply and bots [ply] and ply or nil
end

local HOOKS =
{
	-- each tick's command, the bot's own
	StartCommand = function (ply, cmd)
		local bot = Bot (ply)
		if bot then bot:StartCommand (cmd) end
	end,
	-- each life
	PlayerSpawn = function (ply)
		local bot = Bot (ply)
		if bot then bot:OnSpawn () end
	end,
	-- hurt, before the damage is taken, as a NextBot's OnInjured
	EntityTakeDamage = function (target, dmg)
		local bot = Bot (target)
		if bot then bot:OnInjured (dmg) end
	end,
	DoPlayerDeath = function (ply, _, dmg)
		local bot = Bot (ply)
		if bot then bot:OnKilled (dmg) end
	end,
	-- after the game has done it: damage it let through, and the death among the death hooks
	PlayerHurt = function (ply, attacker, healthLeft, damage)
		local bot = Bot (ply)
		if bot then bot:OnHurt (attacker, healthLeft, damage) end
	end,
	PlayerDeath = function (ply, inflictor, attacker)
		local bot = Bot (ply)
		if bot then bot:OnDied (inflictor, attacker) end
	end,
	Think = function ()
		local now = current.Now ()
		for ply in pairs (bots) do
			ply:UpdateUnbound (now)
			ply:Think ()
			ply:BodyUpdate ()
		end
	end,
	EntityRemoved = function (ent)
		local bot = Bot (ent)
		if not bot then return end
		bots [bot] = nil
		bot:OnRemove ()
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
