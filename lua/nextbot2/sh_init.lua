-- NextBot2: the NextBot base NextSoldier stands on (base_nextbot2 and its library), on
-- foundation and reading nothing of NextSoldier, so a plain NextBot2 runs without it
-- (docs/nextbot2-split-plan.md). It loads itself whole, and what it exports is its collections:
--   world       the map as a walker meets it: doors, portals, clips
--   body        attention, gaze, noise, a player's body, voice, melee pacing, its acts' names
--   locomotion  where a hull fits the mesh, a straight walk, a retreat's search, the native path
--               cost, HL2's physics flyer and its routes over air nodes (base_nextbot2 keeps its
--               own walker's rules, and its jumps' acts, in its components)
--   vision      what an actor perceives: its vision, the bodies it looks at, gunfire heard
--   behavior    what behaviours hear and are asked; actions, battery, intention
--   components  an actor's components and their stand-ins
--   npc         the live NPCs on base_nextbot2
--   player      the CLuaNextBotPlayer, and the bot players it drives
--   debug       the nb2_* debug layer
-- The mode hosting it gives what it needs through nextbot2.host. One line a file, never a
-- loop; a collection comes after the ones its files read.
nextbot2 = nextbot2 or {}

-- The engine's own statechart, where the server has the binary (addons/nextsoldier/native):
-- gmsv_nextbot2 publishes nextbot2.engine, nextbot2.body.attention,
-- nextbot2.locomotion.path_cost and player.CreateNextBot2 itself, and the interface the binaries
-- adding kinds to it read (NextSoldier's, which Lua requires after this).
if SERVER and util.IsBinaryModuleInstalled ("nextbot2") then
	require ("nextbot2")
	local engine = nextbot2.engine
	--- The binary's own maker of a bot player of no class, whose behaviour its maker inserts, kept on
	--- the engine: `player.CreateNextBot2` is taken below for an actor of a class.
	---@type function
	-- Kept once, so this file run again does not take the one below for the binary's.
	if not engine.refused and not engine.CreateBotPlayer then engine.CreateBotPlayer = player.CreateNextBot2 end
end

-- The actions a NextBot's engine runs, registered by name as player classes are
-- (base_nextbot2's ENT.Behavior): a global, before the action contract
-- registers its root. The server's alone: no client runs an actor's actions.
if not CLIENT then require ("action_registry") end

-- The nav annotations a map's info_annotator holds (nav_notes.Annotator ()): a global too, and
-- the server's alone, where paths are priced.
if not CLIENT then require ("nav_notes") end

-- The live NPCs on this base, which others' noises reach; and, read through its metatable so
-- it is no key among them, ACTIVE_TARGET: how many agents active at once NextBot2 is built and
-- measured for, the reference its per-agent budgets are set against (docs/PERFORMANCE.md §3.2).
-- Nothing is refused past it. Its Add, Remove and Iterator are nextbot2/npc.lua's, the server's.
--- The live NPCs on `base_nextbot2`: a set keyed by entity, with weak keys. Its `Add`, `Remove`,
--- `Iterator` and `ACTIVE_TARGET` are read through its metatable, so they are no keys among the NPCs.
---@type table
nextbot2.npc = nextbot2.npc or setmetatable ({}, { __mode = "k", __index = { ACTIVE_TARGET = 32 } })

-- A file clients run too: only what a client's own files read (it draws actors, hears their steps,
-- shows the nb2_* view), since clients simulate no actor's input controller and what is sent them can be read
-- and tampered with there (tests/nextbot2_client_files_test.lua holds the list).
local function Load (path)
	if SERVER then AddCSLuaFile (path) end
	include (path)
end

-- A file only the server runs: not sent to clients, nor run on one (a harness outside GMod,
-- neither realm, runs it as the server does).
local function LoadServer (path)
	if not CLIENT then include (path) end
end

-- A file only clients run: sent to them, run on none but them.
local function LoadClient (path)
	if SERVER then AddCSLuaFile (path) end
	if CLIENT then include (path) end
end

if SERVER then AddCSLuaFile ("nextbot2/sh_init.lua") end

Load ("nextbot2/host.lua")
-- the core contract both bodies answer, the server's alone: no client runs an actor
LoadServer ("nextbot2/contract.lua")

LoadServer ("nextbot2/world.lua")
LoadServer ("nextbot2/world/doors.lua")
LoadServer ("nextbot2/world/portal.lua")
-- GMod's nav mesh as the port of a planner in Lua (retreat_search)
LoadServer ("nextbot2/world/navmesh_port.lua")
LoadServer ("nextbot2/world/travel.lua")

-- What a head attends to: native where the binary put it at its global (it keeps
-- the twin's contract), else its Lua twin, on the server alone: no client reads it.
if not (nextbot2.body and nextbot2.body.attention) then LoadServer ("nextbot2/body/attention.lua") end
Load ("nextbot2/body/gaze.lua")
LoadServer ("nextbot2/body/area_exposure.lua")
Load ("nextbot2/body/noise.lua")
LoadServer ("nextbot2/body/player_body.lua")
LoadServer ("nextbot2/body/sentences.lua")
LoadServer ("nextbot2/body/melee_interval.lua")
LoadServer ("nextbot2/body/watching.lua")
-- The names of the activities a body plays, by its model's scheme (HL2MP's, TF2's): the server's
-- alone while only its bodies ask; a client's file that comes to read it makes this a Load
LoadServer ("nextbot2/body/acts.lua")

-- A straight walk across the mesh: where its floor is looked for, and the path that is only one
LoadServer ("nextbot2/locomotion/straight_walk.lua")
-- Whether a body's hull fits the mesh, measured by the binary
LoadServer ("nextbot2/locomotion/clearance.lua")
-- Where a walker retreats to from a threat over the nav mesh (L4D2's RetreatPathBuilder)
LoadServer ("nextbot2/locomotion/retreat_search.lua")
-- The move a behaviour asks its locomotion for, and the events that settle it
LoadServer ("nextbot2/locomotion/move.lua")
-- Extensions to GMod's libraries: the nav mesh's sprint jumps and ladders, and Path's
-- followers calibrated by pursuit mode (each installs itself on the server).
LoadServer ("nextbot2/extensions/nav_ladder.lua")
LoadServer ("nextbot2/extensions/nav_area.lua")
LoadServer ("nextbot2/extensions/navmesh.lua")
LoadServer ("nextbot2/extensions/pursuit.lua")
LoadServer ("nextbot2/extensions/path.lua")
-- A physics flyer's locomotion, the binary's flight on its physics box, on pursuit's modes
LoadServer ("nextbot2/locomotion/flight.lua")

-- What an actor perceives: its vision, and gunfire heard
LoadServer ("nextbot2/vision.lua")

Load ("nextbot2/behavior.lua")
LoadServer ("nextbot2/behavior/intention.lua")
LoadServer ("nextbot2/behavior/battery.lua")
LoadServer ("nextbot2/behavior/action.lua")

-- The debug layer (nb2_*, and a context menu on every actor): its rules and wire on both realms,
-- its controller on the server, its view and menu on clients
Load ("nextbot2/debug/model.lua")
Load ("nextbot2/debug/sh_wire.lua")
Load ("nextbot2/debug/sh_commands.lua")
LoadServer ("nextbot2/debug/sv_wire.lua")
LoadServer ("nextbot2/debug/sv_commands.lua")
LoadServer ("nextbot2/debug/subjects.lua")
LoadServer ("nextbot2/debug/sv.lua")
-- its operations on steps (nb2_select, nb2_track, nb2_watch, nb2_report, nb2_probe) and searches
-- (nb2_routes): rules, then commands
LoadServer ("nextbot2/debug/trace.lua")
LoadServer ("nextbot2/debug/route_record.lua")
LoadServer ("nextbot2/debug/sv_trace.lua")
LoadClient ("nextbot2/debug/cl_wire.lua")
LoadClient ("nextbot2/debug/cl_commands.lua")
LoadClient ("nextbot2/debug/cl.lua")
LoadClient ("nextbot2/debug/cl_menu.lua")

-- A base_nextbot2 actor's components: their interfaces, which implementation of each a class
-- builds (ENT.NextBotFeatures, ENT.NextBotOverrideComponents), and the stand-ins for those cut; on the server alone: no
-- client builds an actor
LoadServer ("nextbot2/components.lua")
LoadServer ("nextbot2/components/standins.lua")

-- The CLuaNextBotPlayer: a bot player run by a Lua class, as a CLuaNextBot is by its ENT; its
-- components answer the engine from Lua (nextbot2.engine.OverrideComponent)
LoadServer ("nextbot2/player.lua")
LoadServer ("nextbot2/player/vinputcmd.lua")
LoadServer ("nextbot2/player/commands.lua")
LoadServer ("nextbot2/player/components.lua")
-- nextbot2.npc's Add, Remove and Iterator, and nextbot2.Iterator over the NPCs and the bot players,
-- after GMod's player.Iterator; the server's alone, where the actors are
LoadServer ("nextbot2/npc.lua")

-- What its actors reach the game through, on the server: the engine's bot players. Where the binary
-- is not bound none is made (nextbot2.player.Refused says why)
if SERVER then
	nextbot2.player.Install (
		{
			CreateBot = function (name) return nextbot2.engine.CreateBotPlayer (name) end,
			Engine = nextbot2.engine or { refused = "gmsv_nextbot2 is not installed" },
			Now = CurTime,
			Angle = Angle,
			RunConCommand = concommand.Run,
			AddHook = hook.Add
		}
	)

	--- Makes a bot player, as GMod's own `player.CreateNextBot` makes one of GMod's: the short way to
	--- call `nextbot2.player.Create`, the actor's name first and its class optional. It answers as
	--- `Create` does, and is refused with an error where `Create` is.
	---@param botName string The player's name in the game.
	---@param class? string A registered class, `"player_walker"` where none is given.
	---@return Player|nil bot The player, or nil where none was made.
	---@return string|nil why Why none was made, as `nextbot2.player.Create` gives it.
	function player.CreateNextBot2 (botName, class)
		return nextbot2.player.Create (class or "player_walker", botName)
	end

	--- The bot players NextBot2 drives, as a new list, beside GMod's own `player.GetBots`: every entry
	--- a Player, never an NPC. With `bIncludeRegularNextBots`, also the players GMod's own
	--- `player.CreateNextBot` made, which NextBot2 does not drive, as the binary's
	--- `nextbot2.engine.IsNextBotPlayer` tells them (`nextbot2.player.NextBots`); `true` is refused,
	--- naming why, where the binary is missing or unbound. The server's alone, as `nextbot2.player` is.
	---@param bIncludeRegularNextBots? boolean Whether GMod's own NextBot players are listed too.
	---@return table bots A new list of players.
	function player.GetNextBots (bIncludeRegularNextBots)
		return nextbot2.player.NextBots (player.GetBots (), bIncludeRegularNextBots)
	end
end

-- The bot player classes, in the nextbots/ folders as entities are in entities/ (an addon's
-- lua/nextbots/, the gamemode's and its bases' <folder>/entities/nextbots/), loaded once the
-- gamemode is up, which says which folders are its own: base_nextbot_player, the root of them all,
-- and player_walker, the bot player any gamemode can put in the game (nb2_walker_*), among them.
-- A folder scan, as GMod's own of entities/, where NextBot2's own files are each a line above.
-- The server's alone: clients simulate no input controller, so none is read or sent there.
if not CLIENT then
	hook.Add ("Initialize", "nextbot2.player", function ()
		nextbot2.player.LoadFolders (
			{
				Find = function (dir) return file.Find (dir .. "*", "LUA") end,
				Include = include
			}, gmod.GetGamemode ())
		nextbot2.player.Get ("player_walker").InstallCommands (
			concommand.Add,
			function (ply) return not IsValid (ply) or ply:IsSuperAdmin () end,
			function (ply, text)
				if IsValid (ply) then ply:PrintMessage (HUD_PRINTCONSOLE, text) else print (text) end
			end
		)
	end)
end
