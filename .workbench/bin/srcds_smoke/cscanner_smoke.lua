-- A live smoke run of nextbot_cscanner on a bare server (no Wetsands): installed as an addon's
-- lua/autorun/server file beside the foundation and nextsoldier addons and
-- gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll (run_cscanner_smoke.sh). It loads
-- foundation's indexes, NextBot2 and NextSoldier as Wetsands' shared_loader.lua does, installs a
-- NextBot's host of its own, spawns the scanner
-- over the map's first player start, and keeps, every half second for 16 seconds, whether its
-- physics object flies it: its height over the floor (HL2's hover is 72), its physics velocity
-- against the velocity its locomotion wants, its goal and the action it runs. Every line it keeps starts
-- "[smoke]", in data/cscanner_smoke.txt (under Wine the console stops reaching the terminal once
-- the server has started).
--
-- data/cscanner_smoke_variant.txt, if any, names one variant: "plain" spawns a bare
-- base_nextbot2; "noloco" leaves the scanner's ground locomotion its own; "nophys" makes it no
-- physics object; "noaction" gives it no behaviour; "trace" logs the first calls into and out of
-- its methods, its base's, its root's, its vision's world and GMod's body functions, so a call
-- that never returns is the last one entered.

local function Say (...)
	local line = table.concat ({ "[smoke]", ... }, "\t")
	print (line)
	file.Append ("cscanner_smoke.txt", line .. "\n")
end

local function Try (what, f, ...)
	local ok, err = pcall (f, ...)
	if not ok then Say ("FAIL", what, tostring (err)) end
	return ok, err
end

hook.Add ("OnLuaError", "cscanner_smoke", function (err) Say ("LUAERROR", tostring (err)) end)

-------------------------------------------------------------------------------
-- The loader: foundation's require for its module(...) files, as WS.require is, and its indexes
-- in core.namespace's environment, in shared_loader.lua's order; then NextBot2 and NextSoldier.

local CHUNK_ENV = setmetatable ({}, { __index = _G })
local function Require (name)
	if package.loaded [name] == nil then
		local chunk = CompileFile ((name:gsub ("%.", "/")) .. ".lua")
		setfenv (chunk, CHUNK_ENV) (name)
	end
	return package.loaded [name]
end
CHUNK_ENV.require = Require

local INDEXES =
{
	"foundation/world/sh_index.lua",
	"foundation/tree/sh_index.lua",
	"foundation/list/sh_index.lua",
	"foundation/math/sh_index.lua",
	"foundation/file/sh_index.lua",
	"foundation/core/sh_index.lua",
	"foundation/graph/sh_index.lua",
	"foundation/cache/sh_index.lua",
	"foundation/timer/sh_index.lua",
	"foundation/generator/sh_index.lua",
	"foundation/encoding/sh_index.lua",
	"foundation/analysis/sh_index.lua",
	"foundation/wetsands/sh_index.lua",
	"foundation/sh_index.lua"
}

local loaded = Try ("foundation", function ()
	local Namespaces = Require ("foundation.core.namespace")
	local env = Namespaces.Environment (_G, Require)
	for _, path in ipairs (INDEXES) do setfenv (CompileFile (path), env) () end
end)
Say ("foundation", tostring (loaded))
loaded = Try ("nextbot2", include, "nextbot2/sh_init.lua")
Say ("nextbot2", tostring (loaded), "engine", tostring (nextbot2 and nextbot2.engine ~= nil and nextbot2.engine.Adopt ~= nil))
loaded = Try ("nextsoldier", include, "nextsoldier/sh_init.lua")
Say ("nextsoldier", tostring (loaded), "engine", tostring (nextsoldier and nextsoldier.engine ~= nil))

-- What a NextBot needs of its mode: a player's step and jump, nothing to price paths by (the
-- scanner flies), the AI war's normal difficulty's eyes (features/aiwar/marksmanship.lua), the
-- engine's NPC mask, and no teams.
local Host = {}
function Host:Movement () return 18, 56 end
function Host:PathClearance () return 0 end
function Host:PathDebug () return nil end
function Host:Marksmanship () return { track = { alpha = 0.5, beta = 0.2, gamma = 0.02 } } end
function Host:SolidMask () return MASK_NPCSOLID end
function Host:TeamOf () return 0 end
Try ("host", function () nextbot2.host.Install (Host) end)

-------------------------------------------------------------------------------
-- Variants

-- owner [name] in place, saying its first calls entered and left.
local function Trace (owner, name, label)
	local method, calls = owner [name], 0
	owner [name] = function (...)
		calls = calls + 1
		if calls <= 2 then Say ("enter", label, tostring (calls)) end
		local results = { method (...) }
		if calls <= 2 then Say ("leave", label, tostring (calls)) end
		return unpack (results)
	end
end

local function TraceAll (owner, prefix)
	local names = {}
	for name, value in pairs (owner) do
		if type (value) == "function" then names [#names + 1] = name end
	end
	for _, name in ipairs (names) do Trace (owner, name, prefix .. name) end
end

local BODY_FUNCTIONS =
{
	"StartActivity", "BodyMoveXY", "FrameAdvance", "SetPlaybackRate", "GetActivity", "SetCycle", "ResetSequence",
	"SelectWeightedSequence", "SetPoseParameter", "GetSequence", "SetCollisionBounds", "LookupSequence",
	"SequenceDuration"
}

local VARIANTS = {}

function VARIANTS.trace (class)
	TraceAll (class, "")
	TraceAll (scripted_ents.GetStored ("base_nextbot2").t, "base.")
	TraceAll (nextbot2.senses.sight.World, "World.")
	local root = action_registry.Get ("NextBot2")
	for _, name in ipairs ({ "Update", "OnStart", "InitialContainedAction", "ShouldRetreat" }) do
		if rawget (root, name) then Trace (root, name, "NextBot2." .. name) end
	end
	for _, meta in ipairs ({ "NextBot", "Entity" }) do
		local functions = FindMetaTable (meta)
		for _, name in ipairs (BODY_FUNCTIONS) do
			if rawget (functions, name) then Trace (functions, name, meta .. "." .. name) end
		end
	end
end

function VARIANTS.noloco () nextbot2.engine.AdoptFlight = function () return { Steering = function () end } end end

function VARIANTS.nophys (class)
	class.PhysicsInitBox = function () end
	class.GetPhysicsObject = function () return { IsValid = function () return true end, Wake = function () end } end
end

function VARIANTS.noaction (class) class.InitialAction = function () end end

-------------------------------------------------------------------------------
-- The run

local function Floor (pos)
	return util.TraceLine ({ start = pos, endpos = pos - Vector (0, 0, 4096), mask = MASK_SOLID_BRUSHONLY }).HitPos.z
end

local function Format (v) return v and string.format ("%.0f %.0f %.0f", v.x, v.y, v.z) or "-" end

-- The innermost action it runs, as the engine holds its stack.
local function Doing (bot)
	local frames = nextbot2.engine.Stack and nextbot2.engine.Stack (bot) or {}
	return frames [#frames] and frames [#frames].name or "?"
end

-- Its locomotion, the flight locomotor (nextbot_cscanner's ENT.Components.locomotion), or nil.
local function Locomotor (bot) return bot.state and bot.state.loco end

local function Watch (bot, label)
	if not IsValid (bot) then return Say ("gone", label) end
	local pos, phys, flyer = bot:GetPos (), bot:GetPhysicsObject (), Locomotor (bot)
	Say ("watch", label,
		"height", string.format ("%.1f", pos.z - Floor (pos)),
		"pos", Format (pos),
		"phys", tostring (IsValid (phys)),
		"physvel", Format (IsValid (phys) and phys:GetVelocity () or nil),
		"want", Format (flyer and flyer.motor_desiredVelocity),
		"movetype", tostring (bot:GetMoveType ()),
		"onground", tostring (bot.loco and bot.loco:IsOnGround ()),
		"goal", flyer and flyer.route_goal and Format (flyer.route_goal) or "hold",
		"doing", Doing (bot))
end

local function Run ()
	local variant = string.Trim (file.Read ("cscanner_smoke_variant.txt", "DATA") or "")
	Say ("variant", variant)
	local class = scripted_ents.GetStored ("nextbot_cscanner").t
	if VARIANTS [variant] then VARIANTS [variant] (class) end
	local start = ents.FindByClass ("info_player_start") [1]
	local at = start and start:GetPos () or Vector (0, 0, 0)
	at = Vector (at.x, at.y, Floor (at + Vector (0, 0, 64)) + 24)
	Say ("spawn at", Format (at), "floor", string.format ("%.1f", Floor (at)))
	local bot = ents.Create (variant == "plain" and "base_nextbot2" or "nextbot_cscanner")
	if not IsValid (bot) then return Say ("FAIL", "not created") end
	bot:SetPos (at)
	bot:Spawn ()
	if not IsValid (bot) then return Say ("FAIL", "removed as it spawned") end
	local flyer = Locomotor (bot)
	Say ("spawned", tostring (bot), "flight", tostring (flyer and flyer.motor_desiredVelocity ~= nil),
		"course", tostring (flyer and flyer.course ~= nil),
		"doing", Doing (bot))
	for i = 1, 32 do timer.Simple (i * 0.5, function () Watch (bot, tostring (i * 0.5)) end) end
end

hook.Add ("InitPostEntity", "cscanner_smoke", function ()
	file.Delete ("cscanner_smoke.txt")
	Say ("map", game.GetMap ())
	timer.Simple (2, function () Try ("run", Run) end)
end)
