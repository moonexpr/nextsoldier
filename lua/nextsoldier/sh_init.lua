-- NextSoldier: the soldier itself, beside the gamemode on foundation, which
-- runs without the war's tactics engine (addons/wartactics). It loads itself
-- whole, and what it exports is its collections:
--   world       the map as a walker meets it: doors, portals, nav gaps, clips
--   body        gaze, gestures, noise, a player's body, weapons, voice
--   locomotion  routes walked, ladders, leaps, rappels, corners, detours
--   senses      sight and hearing
--   behavior    the contract behaviours keep, relations, intention, monitors
-- The mode hosting it gives what it needs through nextsoldier.host. One line a
-- file, never a loop; a collection comes after the ones its files read.
nextsoldier = nextsoldier or {}

-- The engine's own statechart, where the server has the binary (addons/nextsoldier/native):
-- nextsoldier.engine, and player.CreateNextSoldier.
if SERVER and util.IsBinaryModuleInstalled("nextsoldier") then require("nextsoldier") end

-- The actions a NextBot's engine runs, registered by name as player classes are
-- (base_nextbot2's ENT.Behavior and ENT.Legs): a global, before the action contract
-- registers its root.
if SERVER then AddCSLuaFile("includes/modules/action_registry.lua") end
require("action_registry")

-- The live bots on this base, which others' noises reach; and, read through its metatable so
-- it is no key among them, ACTIVE_TARGET: how many agents active at once NextSoldier is built and
-- measured for, the reference its per-agent budgets are set against (docs/PERFORMANCE.md §3.2).
-- Nothing is refused past it.
nextsoldier.bots = nextsoldier.bots or setmetatable({}, { __mode = "k", __index = { ACTIVE_TARGET = 32 } })

local function Load(path)
	if SERVER then AddCSLuaFile(path) end
	include(path)
end

-- A file only the server runs: not sent to clients, nor run on one (a harness outside GMod,
-- neither realm, runs it as the server does).
local function LoadServer(path)
	if not CLIENT then include(path) end
end

if SERVER then AddCSLuaFile("nextsoldier/sh_init.lua") end

Load("nextsoldier/host.lua")

Load("nextsoldier/world.lua")
Load("nextsoldier/world/doors.lua")
Load("nextsoldier/world/portal.lua")
Load("nextsoldier/world/nav_gaps.lua")
Load("nextsoldier/world/nav_stairs.lua")
Load("nextsoldier/world/teleports.lua")

-- What a head attends to: native where the binary put it at its global (it keeps
-- the twin's contract), else its Lua twin, on the server alone: no client reads it.
if not (nextsoldier.body and nextsoldier.body.attention) then LoadServer("nextsoldier/body/attention.lua") end
Load("nextsoldier/body/gaze.lua")
Load("nextsoldier/body/gestures.lua")
Load("nextsoldier/body/jump.lua")
Load("nextsoldier/body/noise.lua")
Load("nextsoldier/body/player_body.lua")
Load("nextsoldier/body/responserules.lua")
Load("nextsoldier/body/weapons.lua")

Load("nextsoldier/locomotion.lua")
Load("nextsoldier/locomotion/ladder.lua")
Load("nextsoldier/locomotion/leap.lua")
Load("nextsoldier/locomotion/probe.lua")
Load("nextsoldier/locomotion/pursuit.lua")
Load("nextsoldier/locomotion/reach_memo.lua")
Load("nextsoldier/locomotion/route_record.lua")
Load("nextsoldier/locomotion/route_walk.lua")

Load("nextsoldier/senses.lua")
Load("nextsoldier/senses/vision.lua")

Load("nextsoldier/behavior.lua")
Load("nextsoldier/behavior/intention.lua")
Load("nextsoldier/behavior/battery.lua")
Load("nextsoldier/behavior/action.lua")
Load("nextsoldier/behavior/ctfbot.lua")
Load("nextsoldier/behavior/pathfollower.lua")
-- the squad above the leggings: the seam they look up its kinds of order in first, then its radio,
-- interactions and behaviours, each registering what it adds
Load("nextsoldier/squad/orders.lua")
Load("nextsoldier/behavior/group_identity.lua")
Load("nextsoldier/behavior/gib_behaviors.lua")
Load("nextsoldier/squad/comms/radio.lua")
Load("nextsoldier/squad/interactions/director.lua")
Load("nextsoldier/squad/interactions/command.lua")
Load("nextsoldier/squad/behaviors/legs.lua")
Load("nextsoldier/squad/behaviors/assault.lua")
Load("nextsoldier/squad/behaviors/ambush.lua")
Load("nextsoldier/squad/behaviors/occupy.lua")
Load("nextsoldier/squad/behaviors/fortify.lua")
Load("nextsoldier/squad/behaviors/member.lua")

-- The CLuaNextBotPlayer: a bot player run by a Lua class, as a CLuaNextBot is by its ENT; its
-- components answer the engine from Lua (nextsoldier.engine.Puppet)
Load("nextsoldier/player.lua")
Load("nextsoldier/player/usercmd.lua")
Load("nextsoldier/player/commands.lua")
Load("nextsoldier/player/puppets.lua")
Load("nextsoldier/player/base_nextbot_player.lua")
-- the default AI of a sandbox player (sandbox_player), and its missions
Load("nextsoldier/player/sandbox/blockout.lua")
Load("nextsoldier/player/sandbox.lua")
Load("nextsoldier/player/sandbox/navmesh.lua")

-- What its bots reach the game through, on the server: the engine's bot players where the binary
-- is bound, else plain ones run from Lua alone
if SERVER then
	nextsoldier.player.Install({
		CreateBot = function(name) return (player.CreateNextSoldier or player.CreateNextBot)(name) end,
		Engine = nextsoldier.engine or { refused = "gmsv_nextsoldier is not installed" },
		Now = CurTime,
		Angle = Angle,
		RunConCommand = concommand.Run,
		AddHook = hook.Add,
	})
	-- what a sandbox player reads of the map: GMod's nav mesh and traces
	nextsoldier.player.sandbox.Install(nextsoldier.player.sandbox.navmesh.New({
		navmesh = navmesh,
		util = util,
		Vector = Vector,
		random = math.random,
		mask = MASK_PLAYERSOLID,
		maxRise = nextsoldier.player.Get("base_nextbot_player").LocomotionDefaults.MaxJumpHeight,
		-- the map's trigger_teleports, read as they stand when a route is planned
		teleports = function()
			local triggers = {}
			for _, trigger in ipairs(ents.FindByClass("trigger_teleport")) do
				local mins, maxs = trigger:WorldSpaceAABB()
				triggers[#triggers + 1] = {
					mins = mins,
					maxs = maxs,
					target = trigger:GetInternalVariable("target"),
					disabled = trigger:GetInternalVariable("m_bDisabled") == true,
				}
			end
			return nextsoldier.world.teleports.Links(triggers, function(name)
				local destination = name ~= "" and ents.FindByName(name)[1]
				return IsValid(destination) and destination:GetPos() or nil
			end)
		end,
	}))
	-- what a sandbox player builds with: frozen props, its own as a player's are (cleanup)
	nextsoldier.player.sandbox.InstallBuilder({
		Spawn = function(block, owner)
			local prop = ents.Create("prop_physics")
			if not IsValid(prop) then return nil end
			prop:SetModel(block.model)
			prop:SetPos(Vector(block.pos.x, block.pos.y, block.pos.z))
			prop:SetAngles(Angle(block.ang.p, block.ang.y, block.ang.r))
			prop:Spawn()
			local physics = prop:GetPhysicsObject()
			if IsValid(physics) then physics:EnableMotion(false) end
			prop:SetCreator(owner)
			cleanup.Add(owner, "props", prop)
			return prop
		end,
		Standing = function(prop) return IsValid(prop) end,
	})
	-- a bot of a class, for a superadmin or the server's console: nextsoldier_player_add [class] [name]
	concommand.Add("nextsoldier_player_add", function(ply, _, args)
		if IsValid(ply) and not ply:IsSuperAdmin() then return end
		local class = args[1] or nextsoldier.player.sandbox.CLASS_NAME
		local ok, bot = pcall(nextsoldier.player.Create, class, args[2] or class)
		print(not ok and ("refused: " .. tostring(bot)) or bot and ("added " .. bot:Nick()) or "no slot for a bot")
	end, nil, "Adds a bot player of a NextBotPlayer class (sandbox_player by default): nextsoldier_player_add [class] [name]")
end
