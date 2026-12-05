-- A live smoke run of nextbot_cscanner on a bare server (no Wetsands): installed as an addon's
-- lua/autorun/server file beside the foundation and nextsoldier addons and
-- gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll (run_cscanner_smoke.sh). The addons'
-- autoruns have loaded foundation, NextBot2 and NextSoldier before it; it loads them again, as a
-- live reload does (each must survive it), installs a NextBot's host of its own, spawns the
-- scanner over the map's first player start, and keeps, every half second for WATCHED seconds, whether its
-- physics object flies it: its height over the floor (HL2's hover is 72), its physics velocity
-- against the velocity its locomotion wants, its goal and the action it runs. Every line it keeps starts
-- "[smoke]", in data/cscanner_smoke.txt (under Wine the console stops reaching the terminal once
-- the server has started).
--
-- data/cscanner_smoke_variant.txt, if any, names one variant: "plain" spawns a bare
-- base_nextbot2; "noloco" leaves the scanner's ground locomotion its own; "nophys" makes it no
-- physics object; "noaction" gives it no behaviour; "readonly" flies nothing, so the binary only
-- reads its physics object (each watch's "read" line holds the binary's reads of it to GMod's own
-- PhysObj methods, before any push is trusted); "trace" logs the first calls into and out of
-- its methods, its base's, its root's, its vision's world and GMod's body functions, so a call
-- that never returns is the last one entered; "enemy" puts a citizen (CLASS_PLAYER_ALLY, whom
-- HL2's scanner hates) on the floor 200 units off, so each watch's "enemy" says whether its
-- vision took HL2's relationships up; "enemyfree" the same with its motor's push left at the
-- base flyer's limit in place of HL2's scanner's (the force in its locomotion's config dropped).
--
-- Three scenes take the place of the run's own spawn:
--   "takeoff" puts it, with no behaviour, and HL2's own npc_cscanner side by side 24 over the
--     floor and keeps both heights every half second, each one's peak over TAKEOFF seconds and the
--     room above it, to say whether HL2's overshoots its 72 as ours does;
--   "hostile" puts a passive citizen (citizens_passive) near it, alone until it inspects and
--     photographs them (CALM seconds at most), then a bot player facing it farther off, its enemy, whom it
--     pre-flashes, flashes and blinds; every inspection, photograph, flash and fade is kept as an
--     "event" line;
--   "routes" gives it no behaviour, puts it on one of the map graph's air nodes and orders it to
--     another, the straight way between them blocked to its hull, keeping how near it comes to
--     each point of the route the graph gives, and to the straight line's middle.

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

-- An error and where it was raised: its stack's frames, innermost first.
local function Where (stack)
	local frames = {}
	for i, frame in ipairs (stack or {}) do
		if i > 4 then break end
		frames [#frames + 1] = tostring (frame.File) .. ":" .. tostring (frame.Line)
	end
	return table.concat (frames, " < ")
end

hook.Add ("OnLuaError", "cscanner_smoke", function (err, realm, stack) Say ("LUAERROR", tostring (err), Where (stack)) end)

-------------------------------------------------------------------------------
-- The loader: foundation's require for its module(...) files, as WS.require is, and its indexes
-- in core.namespace's environment, in shared_loader.lua's order; then NextBot2 and NextSoldier,
-- each a second time.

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
	TraceAll (class,                                       "")
	TraceAll (scripted_ents.GetStored ("base_nextbot2").t, "base.")
	TraceAll (nextbot2.senses.sight.World,                 "World.")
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

-- A flight that answers every method and does nothing.
local function Inert () return function () end end

function VARIANTS.noloco ()
	nextbot2.engine.AdoptFlight = function () return setmetatable ({}, { __index = Inert }) end
end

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

-- The innermost action it runs, as the engine holds its stack: the deepest frame not suspended
-- (engine.Stack lists each action, its child, then those buried under it).
local function Doing (bot)
	local frames = nextbot2.engine.Stack and nextbot2.engine.Stack (bot) or {}
	local doing, deepest = "?", 0
	for _, frame in ipairs (frames) do
		if not frame.suspended and frame.depth > deepest then doing, deepest = frame.name, frame.depth end
	end
	return doing
end

-- Its locomotion, the flight locomotor (nextbot_cscanner's ENT.Components.locomotion), or nil.
local function Locomotor (bot) return bot.state and bot.state.loco end

-- The binary's reads of its physics object against GMod's own PhysObj methods: the largest
-- difference of each, position, angles, velocity and angular velocity.
local function Reads (flight, phys)
	if not (flight and flight.Read and IsValid (phys)) then return "-" end
	local pos, angles, velocity, spin = flight:Read (phys)
	local ours = phys:GetAngles ()
	local function Off (a, b) return math.max (math.abs (a.x - b.x), math.abs (a.y - b.y), math.abs (a.z - b.z)) end
	return string.format ("%.3f %.3f %.3f %.3f", Off (pos, phys:GetPos ()), Off (angles, Vector (ours.p, ours.y, ours.r)),
		Off (velocity, phys:GetVelocity ()), Off (spin, phys:GetAngleVelocity ()))
end

-- The citizen the "enemy" variant put down, whom each watch asks its vision about.
local Watched

local function Watch (bot, label)
	if not IsValid (bot) then return Say ("gone", label) end
	local pos, phys, flyer = bot:GetPos (), bot:GetPhysicsObject (), Locomotor (bot)
	local flight = flyer and flyer.engine_flight
	local order, point = "-", nil
	if flight and flight.Order then order, point = flight:Order () end
	Say ("watch", label,
		"height", string.format ("%.1f", pos.z - Floor (pos)),
		"pos", Format (pos),
		"phys", tostring (IsValid (phys)),
		"physvel", Format (IsValid (phys) and phys:GetVelocity () or nil),
		"want", Format (flight and flight.Desired and flight:Desired () or nil),
		"read", Reads (flight, phys),
		"movetype", tostring (bot:GetMoveType ()),
		"onground", tostring (bot.loco and bot.loco:IsOnGround ()),
		"order", order, Format (point),
		"steer", Format (flight and flight.Steering and flight:Steering () or nil),
		"enemy", tostring (bot.Enemy and bot:Enemy () or nil),
		"target", tostring (bot.Target and bot:Target () or nil),
		"regard", Watched and IsValid (Watched) and tostring (bot.vision:Disposition (Watched)) or "-",
		"sees", Watched and IsValid (Watched) and tostring (bot:Visible (Watched)) or "-",
		"vsees", Watched and IsValid (Watched) and tostring (bot.vision:Visible (Watched)) or "-",
		"recog", Watched and IsValid (Watched) and tostring (bot.vision:Recognized (Watched, CurTime ())) or "-",
		"venemy", tostring (bot.vision:Enemy ()),
		"doing", Doing (bot))
end

-- Scenes

local SCENES = {}

-- How long the takeoff is watched, the longest the hostile scene's player waits for the citizen's
-- photograph, how long it comes after it, and how long a scene is watched in all.
local TAKEOFF, CALM, AFTER_PHOTO, WATCHED = 10, 40, 2, 40

local function Spawn (class, at)
	local ent = ents.Create (class)
	ent:SetPos (at)
	ent:Spawn ()
	return ent
end

-- A point on the floor beneath p, raised by height.
local function Ground (p, height) return Vector (p.x, p.y, Floor (p + Vector (0, 0, 64)) + (height or 8)) end

local function Every (seconds, count, fn)
	for i = 1, count do timer.Simple (i * seconds, function () fn (i * seconds) end) end
end

function SCENES.takeoff (class, at)
	-- ours with nothing to do but its locomotion's own hold, as HL2's has no target
	class.InitialAction = function () end
	local bodies = { ours = Spawn ("nextbot_cscanner", at), hl2 = Spawn ("npc_cscanner", at + Vector (0, 160, 0)) }
	local peak, peakAt = {}, {}
	Every (0.1, TAKEOFF * 10, function (t)
		for name, bot in pairs (bodies) do
			if IsValid (bot) then
				local pos = bot:GetPos ()
				local height = pos.z - Floor (pos)
				if height > (peak [name] or -math.huge) then peak [name], peakAt [name] = height, t end
				if math.Round (t * 10) % 5 == 0 then
					Say ("height", name, string.format ("%.1f", t), string.format ("%.1f", height))
				end
			end
		end
	end)
	timer.Simple (TAKEOFF + 0.5, function ()
		for name, bot in pairs (bodies) do
			local pos = IsValid (bot) and bot:GetPos () or at
			local up = util.TraceLine ({ start = pos, endpos = pos + Vector (0, 0, 4096), mask = MASK_SOLID_BRUSHONLY })
			Say ("peak", name, string.format ("%.1f", peak [name] or -1), "at", string.format ("%.1f", peakAt [name] or -1),
				"room above", string.format ("%.0f", up.HitPos.z - pos.z), "sky", tostring (up.HitSky))
		end
	end)
	return bodies.ours
end

-- What its port's calls say: whom, how far across the ground, how fast it flies, how far it
-- turns from them.
local function Describe (bot, who)
	if not IsValid (who) then return "-" end
	local a, b = bot:GetPos (), who:GetPos ()
	return string.format ("%s d2 %.0f speed %.0f yaw %.1f", tostring (who), Vector (a.x - b.x, a.y - b.y, 0):Length (),
		bot:Speed (), bot:YawTo (b))
end

-- owner [name] in place, keeping an "event" line of each call describe says something of.
local function Logged (owner, name, describe)
	local method = owner [name]
	owner [name] = function (self, ...)
		local results = { method (self, ...) }
		local said = describe (self, results, ...)
		if said then Say ("event", name, string.format ("%.2f", CurTime ()), said) end
		return unpack (results)
	end
end

function SCENES.hostile (class, at)
	game.SetGlobalState ("citizens_passive", GLOBAL_ON)
	for _, name in ipairs ({ "Photograph", "PreFlash", "Flash" }) do
		Logged (class, name, function (bot, _, who) return Describe (bot, who) end)
	end
	Logged (class, "Inspect", function (bot, results) return results [1] and Describe (bot, results [1]) end)
	Logged (class, "Release", function () return "" end)
	Logged (FindMetaTable ("Player"), "ScreenFade", function (ply, _, _, color)
		return tostring (ply) .. " alpha " .. tostring (color.a)
	end)
	-- wrapped before it is made: an entity takes its class's methods as it is made
	local Comes
	local photograph = class.Photograph
	class.Photograph = function (self, ...)
		timer.Simple (AFTER_PHOTO, function () Comes () end)
		return photograph (self, ...)
	end
	local bot = Spawn ("nextbot_cscanner", at)
	local citizen = Spawn ("npc_citizen", Ground (at + Vector (160, 0, 0)))
	Watched = citizen
	Say ("citizen", tostring (citizen), "class", tostring (citizen:Classify ()),
		"passive", tostring (CLASS_CITIZEN_PASSIVE))
	-- the player only once the citizen is photographed (its INSPECT_DELAY and the way back from
	-- where it patrolled to can take longer than either alone), or at CALM at the latest:
	-- ai_ignoreplayers, a cheat, is not set without sv_cheats
	local hostile
	function Comes ()
		if hostile ~= nil then return end
		hostile = player.CreateNextBot ("hostile")
		Say ("phase", "a player comes", "ai_ignoreplayers", GetConVar ("ai_ignoreplayers"):GetString ())
		timer.Simple (0.5, function ()
			if not IsValid (hostile) then return Say ("FAIL", "no bot player") end
			hostile:SetPos (Ground (at + Vector (-400, 0, 0), 0))
			Say ("player", tostring (hostile), "suit", tostring (hostile:IsSuitEquipped ()))
		end)
	end
	timer.Simple (CALM, function ()
		if hostile == nil then Say ("FAIL", "no photograph in", tostring (CALM), "seconds") end
		Comes ()
	end)
	hook.Add ("StartCommand", "cscanner_smoke", function (ply, cmd)
		if ply ~= hostile or not IsValid (bot) then return end
		local angles = (bot:GetPos () - ply:EyePos ()):Angle ()
		cmd:SetViewAngles (angles)
		ply:SetEyeAngles (angles)
	end)
	return bot
end

function SCENES.routes (class)
	class.InitialAction = function () end
	local graph = nodegraph.Decode (file.Read ("maps/graphs/" .. game.GetMap () .. ".ain", "GAME"))
	local air = {}
	for _, node in ipairs (graph.nodes) do
		if node.type == nodegraph.NODE_AIR then air [#air + 1] = Vector (node.pos.x, node.pos.y, node.pos.z) end
	end
	local routes = nextbot2.locomotion.flight.Routes (HULL_TINY_CENTERED)
	local mins, maxs = class.HULL_MINS, class.HULL_MAXS
	-- the pair whose straight way its hull cannot fly and whose route has the most points, within
	-- what it flies in the time watched
	local from, to, route
	for i = 1, #air do
		for j = 1, #air do
			local length = air [i]:Distance (air [j])
			if i ~= j and length > 600 and length < 2500 then
				local tr = util.TraceHull ({ start = air [i], endpos = air [j], mins = mins, maxs = maxs, mask = MASK_NPCSOLID })
				local points = tr.Hit and routes:Route (air [i], air [j], mins, maxs)
				if points and (route == nil or #points > #route) then from, to, route = air [i], air [j], points end
			end
		end
	end
	if not route then return Say ("FAIL", "no blocked pair of air nodes with a route") end
	local shown = {}
	for _, p in ipairs (route) do shown [#shown + 1] = Format (p) end
	Say ("route", "from", Format (from), "to", Format (to), "points", tostring (#route), table.concat (shown, " | "))
	local bot = Spawn ("nextbot_cscanner", from)
	-- how near it came to each of the route's points, and to the straight line's middle, which its
	-- hull cannot reach
	local nearest, middle = {}, (from + to) / 2
	local nearestMiddle = math.huge
	timer.Simple (1, function () if IsValid (bot) then bot.state.loco:Cmd_FlyTo (to) end end)
	hook.Add ("Think", "cscanner_smoke", function ()
		if not IsValid (bot) then return end
		local pos = bot:GetPos ()
		for i, p in ipairs (route) do nearest [i] = math.min (nearest [i] or math.huge, pos:Distance (p)) end
		nearestMiddle = math.min (nearestMiddle, pos:Distance (middle))
	end)
	timer.Simple (WATCHED - 1, function ()
		local came = {}
		for i, p in ipairs (route) do came [#came + 1] = Format (p) .. " " .. string.format ("%.0f", nearest [i] or -1) end
		Say ("came within", table.concat (came, " | "))
		Say ("straight line's middle", Format (middle), "came within", string.format ("%.0f", nearestMiddle))
		if IsValid (bot) then Say ("left", string.format ("%.0f", bot:GetPos ():Distance (to)), "from its goal") end
	end)
	return bot
end

local function Run ()
	local variant = string.Trim (file.Read ("cscanner_smoke_variant.txt", "DATA") or "")
	Say ("variant", variant)
	local class = scripted_ents.GetStored ("nextbot_cscanner").t
	if variant == "enemyfree" then
		local adopt = nextbot2.engine.AdoptFlight
		nextbot2.engine.AdoptFlight = function (bot, config) config.force = nil return adopt (bot, config) end
	end
	if VARIANTS [variant] then VARIANTS [variant] (class) end
	local start = ents.FindByClass ("info_player_start") [1]
	local at = start and start:GetPos () or Vector (0, 0, 0)
	at = Ground (at, 24)
	Say ("spawn at", Format (at), "floor", string.format ("%.1f", Floor (at)))
	local bot
	if SCENES [variant] then
		bot = SCENES [variant] (class, at)
	else
		bot = Spawn (variant == "plain" and "base_nextbot2" or "nextbot_cscanner", at)
	end
	if not IsValid (bot) then return Say ("FAIL", "not created, or removed as it spawned") end
	local flyer = Locomotor (bot)
	if variant == "readonly" and flyer then flyer.Update = function () end end
	if variant == "enemy" or variant == "enemyfree" then
		local spot = Ground (at + Vector (200, 0, 0))
		local citizen = Spawn ("npc_citizen", spot)
		Watched = citizen
		Say ("citizen", tostring (citizen), "at", Format (spot), "class", tostring (citizen:Classify ()))
	end
	local routes = nextbot2.locomotion.flight.Routes (HULL_TINY_CENTERED)
	Say ("spawned", tostring (bot), "flight", tostring (flyer and flyer.engine_flight ~= nil),
		"routes", routes and tostring (routes:Count ()) or "none",
		"doing", Doing (bot))
	Every (0.5, WATCHED * 2, function (t) Watch (bot, tostring (t)) end)
end

hook.Add ("InitPostEntity", "cscanner_smoke", function ()
	file.Delete ("cscanner_smoke.txt")
	Say ("map", game.GetMap ())
	timer.Simple (2, function () Try ("run", Run) end)
end)
