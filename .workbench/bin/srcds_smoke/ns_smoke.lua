-- A live smoke run of gmsv_nextbot2_win64.dll's and gmsv_nextsoldier_win64.dll's native acts on a bare
-- server: installed by run_srcds_smoke.sh as an addon's lua/autorun/server file. Every line it prints starts
-- "[smoke]"; the script reads them. Bot A runs EventProbe (the `probe` build), which notes every
-- hook it hears; B runs TacticalMonitor over ScenarioMonitor; C runs NextLegs beside its tree.

-- Printed, and kept in data/ns_smoke.txt: under Wine the console stops reaching the terminal
-- once the server has started.
local function say (...)
	local line = table.concat ({ "[smoke]", ... }, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

local function try (what, f, ...)
	local ok, err = pcall (f, ...)
	if not ok then say ("FAIL", what, err) end
	return ok, err
end

local function json (t)
	return util.TableToJSON (t or {}) or tostring (t)
end

-- A NextBot that stands where it is put and runs whatever the engine holds.
local ENT = {}
ENT.Base = "base_nextbot"
function ENT:Initialize ()
	self:SetModel ("models/player/kleiner.mdl")
	self:SetHealth (1000)
end
function ENT:RunBehaviour ()
	while true do coroutine.yield () end
end
scripted_ents.Register (ENT, "ns_smoke_bot")

local function spawn (at)
	local bot = ents.Create ("ns_smoke_bot")
	bot:SetPos (at)
	bot:Spawn ()
	return bot
end

local function lua_action (name)
	return { name = name }
end

-- The engine's own trace and PVS (engine.TraceLine, engine.InPVS) held to GMod's Lua: on random
-- lines about `origin`, with and without a bot to pass, the fraction and the entity hit are
-- util.TraceLine's (MASK_SHOT, the bot as its filter); and a clear line is a point in the PVS.
local function sight_check (engine, origin, passing)
	if not (engine.TraceLine and engine.InPVS) then
		say ("FAIL", "no engine.TraceLine or InPVS", tostring (engine.SetupVision))
		return
	end
	local function point ()
		return origin + Vector (math.random (-1500, 1500), math.random (-1500, 1500), math.random (0, 300))
	end
	say ("stage",               "InPVS alone")
	say ("InPVS origin origin", tostring (engine.InPVS (origin, origin)))
	say ("stage",               "TraceLine alone")
	local f, e, ss = engine.TraceLine (origin, origin + Vector (0, 0, 100))
	say ("TraceLine up", tostring (f), tostring (e), tostring (ss))
	say ("stage", "points")
	do
		local n, native_solid, lua_solid, content_solid, native_agrees, lua_agrees, in_world = 400, 0, 0, 0, 0, 0, 0
		for _ = 1, n do
			local p = point ()
			local _, fraction, _, nsolid = pcall (engine.TraceLine, p, p + Vector (0, 0, 1), nil, 1)
			local lsolid = util.TraceLine ({ start = p, endpos = p + Vector (0, 0, 1), mask = 1 }).StartSolid
			local truth = bit.band (util.PointContents (p), 1) ~= 0
			if nsolid then native_solid = native_solid + 1 end
			if lsolid then lua_solid = lua_solid + 1 end
			if truth then content_solid = content_solid + 1 end
			if nsolid == truth then native_agrees = native_agrees + 1 end
			if lsolid == truth then lua_agrees = lua_agrees + 1 end
			if util.IsInWorld (p) then in_world = in_world + 1 end
		end
		say ("points", "n", tostring (n), "native_solid", tostring (native_solid), "lua_solid", tostring (lua_solid),
			"pointcontents_solid", tostring (content_solid), "native_agrees", tostring (native_agrees),
			"lua_agrees", tostring (lua_agrees), "in_world", tostring (in_world))
	end
	-- a vertical line down through the map at a few places: where each says it ends
	for i = 1, 6 do
		local top = origin + Vector (math.random (-800, 800), math.random (-800, 800), 600)
		local bottom = top - Vector (0, 0, 1400)
		local _, fraction, hit, solid, endpos = pcall (engine.TraceLine, top, bottom)
		local lua = util.TraceLine ({ start = top, endpos = bottom, mask = MASK_SHOT })
		say ("down", tostring (top), "native", string.format ("%.4f", fraction), tostring (endpos),
			"lua", string.format ("%.4f", lua.Fraction), tostring (lua.HitPos))
	end
	say ("stage", "masks")
	for _, mask in ipairs ({ 0x1, 0x200400B, MASK_SHOT, 0xFFFFFFFF, 0x4003 }) do
		local off, solid_off_m, n = 0, 0, 200
		for _ = 1, n do
			local from, to = point (), point ()
			local _, fraction, _, solid = pcall (engine.TraceLine, from, to, nil, mask)
			local lua = util.TraceLine ({ start = from, endpos = to, mask = mask })
			if math.abs (fraction - lua.Fraction) > 0.001 then off = off + 1 end
			if lua.StartSolid ~= solid then solid_off_m = solid_off_m + 1 end
		end
		say ("mask", string.format ("%#x", mask), "fraction_off", tostring (off),
			"startsolid_off", tostring (solid_off_m), "of", tostring (n))
	end
	say ("stage", "lines")
	local lines, fraction_off, entity_off, clear, clear_not_in_pvs, in_pvs, solid_off = 0, 0, 0, 0, 0, 0, 0
	local worst = 0
	local kinds, shown = {}, 0
	for i = 1, 500 do
		local from, to = point (), point ()
		local ignore = (i % 2 == 0) and passing or nil
		local ok, fraction, hit, solid, endpos, contents = pcall (engine.TraceLine, from, to, ignore)
		if not ok then
			say ("FAIL", "engine.TraceLine", tostring (fraction))
			return
		end
		local lua = util.TraceLine ({ start = from, endpos = to, mask = MASK_SHOT, filter = ignore })
		lines = lines + 1
		local off = math.abs (fraction - lua.Fraction)
		worst = math.max (worst, off)
		if off > 0.001 then
			fraction_off = fraction_off + 1
			local kind = (fraction >= 1 and "native_clear_lua_hit") or (lua.Fraction >= 1 and "native_hit_lua_clear")
				or "both_hit_differ"
			kinds [kind] = (kinds [kind] or 0) + 1
			local filtered = ignore and "with_ignore" or "no_ignore"
			kinds [filtered] = (kinds [filtered] or 0) + 1
			if shown < 10 then
				shown = shown + 1
				say ("mismatch", ignore and "ignore" or "none",
					string.format ("native %.3f lua %.3f", fraction, lua.Fraction),
					tostring (hit), tostring (lua.Entity), "solid", tostring (solid), tostring (lua.StartSolid),
					"len", string.format ("%.0f", (to - from):Length ()),
					"from", tostring (from), "to", tostring (to), "native_end", tostring (endpos),
					"lua_hit", tostring (lua.HitPos),
					"contents", tostring (contents))
			end
		end
		if lua.StartSolid ~= solid then solid_off = solid_off + 1 end
		-- the entity it stopped at, where it stopped short
		if lua.Fraction < 1 and fraction < 1 then
			local want = lua.Entity
			local world = game.GetWorld ()
			local neither = not IsValid (want) and not IsValid (hit)
			if want ~= hit and not neither and not (want == world and hit == world) then
				entity_off = entity_off + 1
			end
		end
		-- a clear line between two points in the world is within one's PVS (a point outside the map
		-- is in no cluster)
		if fraction >= 1 and util.IsInWorld (from) and util.IsInWorld (to) then
			clear = clear + 1
			if not engine.InPVS (from, to) then clear_not_in_pvs = clear_not_in_pvs + 1 end
		end
		if engine.InPVS (from, to) then in_pvs = in_pvs + 1 end
	end
	say ("sight lines", tostring (lines), "fraction_off", tostring (fraction_off),
		"worst", string.format ("%.4f", worst),
		"entity_off", tostring (entity_off), "startsolid_off", tostring (solid_off))
	say ("sight kinds", json (kinds))
	say ("sight pvs", "clear", tostring (clear), "clear_not_in_pvs", tostring (clear_not_in_pvs),
		"in_pvs", tostring (in_pvs))
	-- speed: the engine's own against Lua's, the same lines
	local from, to = point (), point ()
	local n = 20000
	local t = SysTime ()
	for _ = 1, n do engine.TraceLine (from, to, passing) end
	local native = (SysTime () - t) * 1e6 / n
	t = SysTime ()
	for _ = 1, n do util.TraceLine ({ start = from, endpos = to, mask = MASK_SHOT, filter = passing }) end
	local lua = (SysTime () - t) * 1e6 / n
	say ("sight cost us per trace", "native", string.format ("%.2f", native), "lua", string.format ("%.2f", lua))
end

-- A CLuaNextBot's vision and body, both ways. First the engine's own, through engine.Components
-- (actor.vision, actor.body), held to what GMod's own NextBot methods say of the same bot; then
-- ours in their place (engine.SetupVision, engine.SetupBody), which GMod's methods and the
-- engine's handles must now answer from, through the slots our hooks took. (GMod's GetSolidMask
-- is the entity's, not its body's, and GetHullMaxs returns a reference no hook of ours answers.)
local function components_check (engine, bot, other)
	local checks, failed = 0, 0
	local function hold (what, got, want)
		checks = checks + 1
		local same = got == want
		if isnumber (got) and isnumber (want) then same = math.abs (got - want) < 0.01 end
		if not same then
			failed = failed + 1
			say ("FAIL", "components", what, tostring (got), "not", tostring (want))
		end
	end
	if not engine.Components then
		say ("FAIL", "components refused", tostring (engine.ComponentsRefused))
		return
	end
	engine.Components (bot)
	local vision, body = bot.vision, bot.body

	-- the engine's own vision
	hold ("own range", vision:GetMaxVisionRange (), bot:GetMaxVisionRange ())
	vision:SetMaxVisionRange (1234)
	hold ("own range set", bot:GetMaxVisionRange (), 1234)
	vision:SetFieldOfView (77)
	hold ("own fov set", bot:GetFOV (),            77)
	hold ("own fov",     vision:GetFieldOfView (), 77)
	bot:SetFOV (120)
	hold ("own fov from gmod",        vision:GetFieldOfView (),          120)
	hold ("own able to see",          vision:IsAbleToSee (other),        bot:IsAbleToSee (other))
	hold ("own able to see, any way", vision:IsAbleToSee (other, false), bot:IsAbleToSee (other, false))
	local at = other:WorldSpaceCenter ()
	hold ("own able to see a point",        vision:IsAbleToSee (at, false), bot:IsAbleToSee (other, false))
	hold ("own sight line",                 vision:IsLineOfSightClearToEntity (other), true)
	hold ("own sight line to a point",      vision:IsLineOfSightClear (at), true)
	hold ("own sight line into the ground", vision:IsLineOfSightClear (at - Vector (0, 0, 4000)), false)
	vision:ForgetAllKnownEntities ()
	hold ("own known none", vision:GetKnownCount (), 0)
	vision:AddKnownEntity (other)
	local known = vision:GetKnown (other)
	hold ("own known entity", known and known.entity, other)
	say ("components", "min recognize time", tostring (vision:GetMinRecognizeTime ()))

	-- the engine's own body
	hold ("own solid mask",      body:GetSolidMask (),                                  bot:GetSolidMask ())
	hold ("own activity",        body:GetActivity (),                                   bot:GetActivity ())
	hold ("own hull width",      body:GetHullWidth () > 0,                              true)
	hold ("own hull height",     body:GetHullHeight () > body:GetCrouchHullHeight (),   true)
	hold ("own hull maxs",       body:GetHullMaxs ().x * 2,                             body:GetHullWidth ())
	hold ("own eyes above feet", body:GetEyePosition ().z > bot:GetPos ().z,            true)
	hold ("own view vector",     math.abs (body:GetViewVector ():Length () - 1) < 0.01, true)
	hold ("own head steady",     isbool (body:IsHeadSteady ()),                         true)
	say ("components", "own", tostring (checks), "checks", tostring (failed), "failed")

	-- a second later (the engine's ForEachKnownEntity passes over what it has known for less
	-- than GetMinRecognizeTime), what it knows, and then ours in the engine's place
	timer.Simple (1, function () try ("components check, ours", function ()
		hold ("own known among those it knows", table.HasValue (vision:GetKnownEntities (), other), true)
		vision:ForgetEntity (other)
		hold ("own known forgotten", table.HasValue (vision:GetKnownEntities (), other), false)

		local ok, sight = try ("SetupVision", engine.SetupVision, bot,
			{
				range = 777, fieldOfView = 66, track = { alpha = 0.5, beta = 0.1, gamma = 0.01 }
			}
		)
		if ok then
			hold ("our range, asked by gmod",       bot:GetMaxVisionRange (),                             777)
			hold ("our range, asked by the handle", vision:GetMaxVisionRange (),                          777)
			hold ("our fov, asked by gmod",         bot:GetFOV (),                                        66)
			hold ("our fov, asked by the handle",   vision:GetFieldOfView (),                             66)
			hold ("our sight line",                 vision:IsLineOfSightClearToEntity (other),            true)
			hold ("our sight line into the ground", vision:IsLineOfSightClear (at - Vector (0, 0, 4000)), false)
			try ("sight Look", sight.Look, sight)
			say ("components", "sight", tostring (sight))
		end
		local mask = MASK_SHOT_HULL
		local made, ours = try ("SetupBody", engine.SetupBody, bot,
			{
				body = setmetatable ({}, { __index = function () return function () end end }),
				mins = Vector (-13, -13, 0),
				maxs = Vector (13, 13, 70),
				solidMask = mask
			}
		)
		if made then
			hold ("our solid mask, asked by the handle", body:GetSolidMask (),  mask)
			hold ("our hull width",                      body:GetHullWidth (),  26)
			hold ("our hull height",                     body:GetHullHeight (), 70)
			say ("components", "body", tostring (ours))
		end
		say ("components", "ours", tostring (checks), "checks", tostring (failed), "failed")
	end) end)
end

-- A bot player's components answered from Lua (engine.OverrideComponent): a plain bot player's locomotion,
-- body and vision each take a table whose Update the engine must then call every tick, at the
-- slot our hook took; RestoreComponent gives the component back, and the player leaving destroys the
-- rest through the destructors we took.
-- A bot player's keys: its own INextBotPlayerInput pressed through the binding. Each press
-- answers the word of buttons it holds; what its commands then carry is read where GMod hands
-- them on (StartCommand and SetupMove), and Forward with a scale must move it.
local function player_keys (engine)
	say ("stage", "player keys")
	local ply = player.CreateNextBot ("ns_smoke_keys")
	if not IsValid (ply) then
		say ("FAIL", "player keys", "no bot player (maxplayers?)")
		return
	end
	-- clear of the spawn point, which the other stage's bot player stands on
	ply:SetPos (ply:GetPos () + Vector (-200, -200, 8))
	local seen = { start = 0, move = 0, forward = 0, speed = 0 }
	hook.Add ("StartCommand", "ns_smoke_keys", function (who, cmd)
		if who ~= ply then return end
		seen.start = bit.bor (seen.start, cmd:GetButtons ())
		seen.forward = math.max (seen.forward, cmd:GetForwardMove ())
	end)
	hook.Add ("SetupMove", "ns_smoke_keys", function (who, mv)
		if who ~= ply then return end
		seen.move = bit.bor (seen.move, mv:GetButtons ())
		seen.speed = math.max (seen.speed, mv:GetVelocity ():Length2D ())
	end)
	local function held (word, key) return bit.band (word, key) ~= 0 end
	local ok, word = try ("PressFireButton", engine.PressFireButton, ply, 5)
	say ("player keys", "fire pressed", tostring (ok), tostring (word), tostring (ok and held (word, IN_ATTACK)))
	ok, word = try ("PressCrouchButton", engine.PressCrouchButton, ply, 5)
	say ("player keys", "crouch pressed", tostring (ok), tostring (word), tostring (ok and held (word, IN_DUCK)))
	ok, word = try ("ReleaseFireButton", engine.ReleaseFireButton, ply)
	say ("player keys", "fire released", tostring (ok), tostring (word),
		tostring (ok and not held (word, IN_ATTACK) and held (word, IN_DUCK)))
	ok, word = try ("PressAltFireButton", engine.PressAltFireButton, ply, 5)
	say ("player keys", "alt fire pressed", tostring (ok), tostring (word), tostring (ok and held (word, IN_ATTACK2)))
	ok, word = try ("ReleaseAltFireButton", engine.ReleaseAltFireButton, ply)
	say ("player keys", "alt fire released", tostring (ok), tostring (word),
		tostring (ok and not held (word, IN_ATTACK2)))
	local refused, why = pcall (engine.PressFireButton, Entity (0), 1)
	say ("player keys", "the world for a player", tostring (refused), tostring (why))
	-- its move is its locomotion's run speed by the scale, and a plain bot player's locomotion
	-- (the base ILocomotion) answers none: one of ours does
	try ("OverrideComponent locomotion", engine.OverrideComponent, ply, "locomotion",
		{ GetRunSpeed = function () return 200 end })
	local from = ply:GetPos ()
	hook.Add ("Think", "ns_smoke_keys", function ()
		if not IsValid (ply) then return end
		engine.SetButtonScale (ply, 1, 0)
		engine.PressForwardButton (ply)
	end)
	timer.Simple (0.2, function () try ("jump", engine.PressJumpButton, ply, 0.3) end)
	timer.Simple (2,   function () try ("player keys moved", function ()
		hook.Remove ("Think",        "ns_smoke_keys")
		hook.Remove ("StartCommand", "ns_smoke_keys")
		hook.Remove ("SetupMove",    "ns_smoke_keys")
		local names = {}
		for _, key in ipairs ({ "IN_ATTACK", "IN_JUMP", "IN_DUCK", "IN_FORWARD", "IN_ATTACK2", "IN_BACK" }) do
			local started, moved = held (seen.start, _G [key]), held (seen.move, _G [key])
			names [#names + 1] = key .. "=" .. tostring (started) .. "/" .. tostring (moved)
		end
		say ("player keys", "commands carried (StartCommand/SetupMove)", table.concat (names, " "))
		say ("player keys", "walked", string.format ("%.1f", ply:GetPos ():Distance2D (from)),
			"alive", tostring (ply:Alive ()), "forwardmove", tostring (seen.forward),
			"top speed", string.format ("%.1f", seen.speed), "movetype", tostring (ply:GetMoveType ()))
		ply:Kick ("smoke")
		local panics, dropped = engine.DrainPanicPool ()
		say ("player keys", "panics", json (panics), tostring (dropped))
	end) end)
end

local function playerComponents (engine)
	say ("stage", "player components")
	local ply = player.CreateNextBot ("ns_smoke_player")
	if not IsValid (ply) then
		say ("FAIL", "player components", "no bot player (maxplayers?)")
		return
	end
	local updates, intervals = {}, {}
	for _, kind in ipairs ({ "locomotion", "body", "vision" }) do
		updates [kind] = 0
		local ok, names = try ("OverrideComponent " .. kind, engine.OverrideComponent, ply, kind,
			{
				Update = function (_, who, interval)
					updates [kind] = updates [kind] + 1
					intervals [kind] = (who == ply) and interval or "not the player"
				end,
				GetRunSpeed = function () return 321 end,
				GetHullWidth = function () return 33 end,
				GetMaxVisionRange = function () return 555 end
			}
		)
		say ("player components", kind, tostring (ok), json (names))
	end
	timer.Simple (2, function ()
		for kind, count in pairs (updates) do
			say ("player components", "updates", kind, tostring (count), tostring (intervals [kind]))
			if count == 0 then say ("FAIL", "player components", kind, "its Update was never called") end
		end
		say ("player components", "held", json (engine.OverriddenComponents (ply)))
		try ("RestoreComponent locomotion", engine.RestoreComponent, ply, "locomotion")
		local before = updates.locomotion
		timer.Simple (1, function ()
			if updates.locomotion ~= before then
				say ("FAIL", "player components", "locomotion still answers after RestoreComponent")
			end
			say ("player components", "held after RestoreComponent", json (engine.OverriddenComponents (ply)))
			ply:Kick ("smoke")
			timer.Simple (1, function ()
				local panics, dropped = engine.DrainPanicPool ()
				say ("player components", "left", tostring (IsValid (ply)), "panics", json (panics),
					tostring (dropped))
			end)
		end)
	end)
end

-- A physics flyer: a bot's locomotion adopted (engine.SetupFlight), its box made a physics
-- object, then the binary's reads of that object held to GMod's own PhysObj methods (the largest
-- difference of position, angles, velocity and angular velocity, while it moves and spins), and
-- an order flown for three seconds: how far it was from the point and how far it is.
local function flight_check (engine, at)
	local bot = spawn (at)
	local mins, maxs = Vector (-16, -16, -16), Vector (16, 16, 16)
	local flight = engine.SetupFlight (bot,
		{
			speed = 200, hover = 72, mins = mins, maxs = maxs, draws = { 0.1, 0.4, 0.6, 0.9 },
			at = bot:GetPos (), yaw = bot:GetAngles ().y, now = CurTime (),
			gravity = -physenv.GetGravity ().z
		}
	)
	bot:PhysicsInitBox (mins, maxs)
	bot:SetMoveType (MOVETYPE_VPHYSICS)
	bot:SetSolid (SOLID_BBOX)
	local phys = bot:GetPhysicsObject ()
	if not IsValid (phys) then error ("no physics object for its box") end
	phys:Wake ()
	phys:SetVelocity (Vector (30, -20, 10))
	phys:AddAngleVelocity (Vector (5, 15, -25))
	local function off (a, b) return math.max (math.abs (a.x - b.x), math.abs (a.y - b.y), math.abs (a.z - b.z)) end
	local function reads ()
		local pos, angles, velocity, spin = flight:Read (phys)
		local ours = phys:GetAngles ()
		return string.format ("%.3f %.3f %.3f %.3f", off (pos, phys:GetPos ()),
			off (angles, Vector (ours.p, ours.y, ours.r)), off (velocity, phys:GetVelocity ()),
			off (spin, phys:GetAngleVelocity ()))
	end
	say ("flight", "read at rest", reads (), "velocity", tostring (phys:GetVelocity ()))
	local ok, why = pcall (flight.Read, flight, bot)
	say ("flight", "an entity for a PhysObj", tostring (ok), tostring (why))
	local goal = at + Vector (0, 300, 0)
	local updates = 0
	timer.Simple (0.5, function () try ("flight order", function ()
		say ("flight", "read moving", reads (), "velocity", tostring (phys:GetVelocity ()))
		flight:FlyTo (goal)
		local order, point = flight:Order ()
		say ("flight", "order", tostring (order), tostring (point))
		local from = phys:GetPos ():Distance (goal)
		hook.Add ("Think", "ns_smoke_flight", function ()
			if not (IsValid (bot) and IsValid (phys)) then return end
			local flown, err = pcall (flight.Update, flight, phys, CurTime (), FrameTime ())
			if not flown then
				say ("FAIL", "flight update", tostring (err))
				hook.Remove ("Think", "ns_smoke_flight")
				return
			end
			updates = updates + 1
		end)
		timer.Simple (3, function () try ("flight flown", function ()
			hook.Remove ("Think", "ns_smoke_flight")
			say ("flight", "flown", string.format ("from %.1f to %.1f in %d updates", from,
				phys:GetPos ():Distance (goal), updates), "read", reads (),
				"velocity", tostring (phys:GetVelocity ()), "want", tostring ((flight:Desired ())),
				"asleep", tostring (phys:IsAsleep ()))
			bot:Remove ()
		end) end)
	end) end)
end

-- The native path cost reading the engine's areas directly (area_layout): each link GMod's
-- Path:Compute asks it is priced too by the base rule written here over the areas' own Lua
-- methods, and the two held together.
local function path_cost_check (origin)
	local native = nextbot2.locomotion and nextbot2.locomotion.path_cost
	if not native then
		say ("FAIL", "path cost", "no nextbot2.locomotion.path_cost")
		return
	end
	say ("path cost", "direct", tostring (native.Direct), "refused", tostring (native.DirectRefused),
		"areas", tostring (navmesh.GetNavAreaCount ()))
	say ("path cost", "ComputePath", tostring (nextbot2.engine.ComputePath),
		"refused", tostring (nextbot2.engine.ComputePathRefused))
	local jump, drop = 58, 200
	local cost = native.New ({ jumpHeight = jump, deathDropHeight = drop })
	local function oracle (area, from, ladder, elevator, length)
		if not IsValid (from) then return 0 end
		local rise = from:ComputeAdjacentConnectionHeightChange (area)
		if not (rise < jump and rise >= -drop) then return -1 end
		local step
		if IsValid (ladder) then
			step = ladder:GetLength ()
		elseif length > 0 then
			step = length
		else
			step = area:GetCenter ():Distance (from:GetCenter ())
		end
		return from:GetCostSoFar () + step
	end
	local links, off, refused, centred, shown = 0, 0, 0, 0, 0
	local function both (area, from, ladder, elevator, length)
		local ours, theirs = cost (area, from, ladder, elevator, length), oracle (area, from, ladder, elevator, length)
		links = links + 1
		if theirs < 0 then refused = refused + 1 end
		if IsValid (from) and not IsValid (ladder) and length <= 0 then centred = centred + 1 end
		if math.abs (ours - theirs) > 0.01 then
			off = off + 1
			if shown < 5 then
				shown = shown + 1
				say ("path cost", "off", tostring (ours), tostring (theirs), tostring (area:GetID ()),
					tostring (IsValid (from) and from:GetID ()), tostring (length))
			end
		end
		return ours
	end
	local bot = spawn (origin + Vector (-300, 300, 10))
	local areas = navmesh.GetAllNavAreas ()
	local far, farthest = nil, 0
	for _, area in ipairs (areas) do
		local d = area:GetCenter ():DistToSqr (bot:GetPos ())
		if d > farthest then far, farthest = area, d end
	end
	-- a bot knows the area it stands on only once it has landed and thought
	timer.Simple (1.5, function () try ("path cost search", function ()
		local path = Path ("Follow")
		local found = path:Compute (bot, far:GetCenter (), both)
		say ("path cost", "found", tostring (found), "links", tostring (links), "off", tostring (off),
			"refused by rise", tostring (refused), "priced by centres", tostring (centred),
			"length", string.format ("%.0f", path:GetLength ()))
		-- a second search priced by the native cost alone ends where the checked one did
		local alone = Path ("Follow")
		local again = alone:Compute (bot, far:GetCenter (), cost)
		say ("path cost", "alone", tostring (again), "length", string.format ("%.0f", alone:GetLength ()))
		-- engine.ComputePath: the engine's search priced in Rust, ending where those did
		local compute = nextbot2.engine.ComputePath
		if not compute then
			say ("FAIL", "path compute", tostring (nextbot2.engine.ComputePathRefused))
			bot:Remove ()
			return
		end
		local spec = { jumpHeight = jump, deathDropHeight = drop }
		local computed = Path ("Follow")
		local got = compute (computed, bot, far:GetCenter (), spec)
		say ("path compute", "found", tostring (got), "length", string.format ("%.0f", computed:GetLength ()),
			"segments", tostring (#computed:GetAllSegments ()), "of", tostring (#alone:GetAllSegments ()),
			"same", tostring (got == again and math.abs (computed:GetLength () - alone:GetLength ()) < 0.01))
		-- GMod's own Path:Compute after it: a Lua generator is still asked, and none still searches
		links, off = 0, 0
		local lua = Path ("Follow")
		local lua_found = lua:Compute (bot, far:GetCenter (), both)
		local plain = Path ("Follow")
		local plain_found = plain:Compute (bot, far:GetCenter ())
		say ("path compute", "generator after", tostring (lua_found), "links", tostring (links), "off", tostring (off),
			"length", string.format ("%.0f", lua:GetLength ()),
			"default", tostring (plain_found), string.format ("%.0f", plain:GetLength ()))
		-- a search begun by Lua the cost called (a clearance asked of an area) is GMod's to price
		local inner_links, inner_found, inner_length = 0, nil, 0
		local clearance = { areas = {}, links = {} }
		function clearance:Area (area)
			if inner_found == nil then
				local inner = Path ("Follow")
				inner_found = inner:Compute (bot, far:GetCenter (), function (...)
					inner_links = inner_links + 1
					return cost (...)
				end)
				inner_length = inner:GetLength ()
			end
			return true
		end
		function clearance:Link () return true end
		local outer = Path ("Follow")
		local outer_found = compute (outer, bot, far:GetCenter (),
			{ jumpHeight = jump, deathDropHeight = drop, clearance = clearance })
		say ("path compute", "nested", tostring (inner_found), "links", tostring (inner_links),
			"length", string.format ("%.0f", inner_length),
			"outer", tostring (outer_found), string.format ("%.0f", outer:GetLength ()))
		-- the control: the same clearance with no search inside (the engine's search keeps its
		-- state on the areas, so one begun inside another spoils the outer, whoever prices it)
		local asked = 0
		local open = { areas = {}, links = {} }
		function open:Area () asked = asked + 1 return true end
		function open:Link () return true end
		local control = Path ("Follow")
		local control_found = compute (control, bot, far:GetCenter (),
			{ jumpHeight = jump, deathDropHeight = drop, clearance = open })
		say ("path compute", "clearance alone", tostring (control_found), "asked", tostring (asked),
			"length", string.format ("%.0f", control:GetLength ()))
		local spoiled = Path ("Follow")
		local nested_lua = 0
		local spoiled_found = spoiled:Compute (bot, far:GetCenter (), function (...)
			if nested_lua == 0 then
				nested_lua = 1
				Path ("Follow"):Compute (bot, far:GetCenter (), cost)
			end
			return cost (...)
		end)
		say ("path compute", "GMod's own nested", tostring (spoiled_found),
			string.format ("%.0f", spoiled:GetLength ()))
		-- what it refuses: no NextBot, a path already computing, an error in Lua it called
		local ok, why = pcall (compute, Path ("Follow"), game.GetWorld (), far:GetCenter (), spec)
		say ("path compute", "world", tostring (ok), tostring (why))
		local broken = { areas = {}, links = {} }
		function broken:Area () error ("no clearance today") end
		function broken:Link () return true end
		ok, why = pcall (compute, Path ("Follow"), bot, far:GetCenter (),
			{ jumpHeight = jump, deathDropHeight = drop, clearance = broken })
		say ("path compute", "lua error", tostring (ok), tostring (why))
		local last = Path ("Follow")
		say ("path compute", "after errors", tostring (compute (last, bot, far:GetCenter (), spec)),
			string.format ("%.0f", last:GetLength ()))
		bot:Remove ()
	end) end)
end

local function run ()
	-- NextBot2's engine first, then the soldier's kinds added to it through its interface
	local ok = try ("require nextbot2", require, "nextbot2")
	local engine = nextbot2 and nextbot2.engine
	if not ok or not engine then
		say ("FAIL", "no nextbot2.engine")
		return
	end
	if engine.refused then
		say ("FAIL", "refused", engine.refused)
		return
	end
	local soldier = try ("require nextsoldier", require, "nextsoldier")
	local kinds = nextsoldier and nextsoldier.engine
	if not soldier or not kinds then
		say ("FAIL", "no nextsoldier.engine")
		return
	end
	if kinds.refused then
		say ("FAIL", "nextsoldier refused", kinds.refused)
		return
	end
	say ("bound", "OverrideComponentRefused", json (engine.OverrideComponentRefused))
	say ("kinds", tostring (kinds.TacticalMonitor), tostring (kinds.ScenarioMonitor),
		tostring (kinds.NextLegs), tostring (engine.EventProbe))

	local origin = Vector (0, 0, 0)
	local spawns = ents.FindByClass ("info_player_start")
	if spawns [1] then origin = spawns [1]:GetPos () end

	say ("stage", "spawn A")
	-- A: the probe
	local a = spawn (origin + Vector (0, 0, 10))
	say ("stage", "sight check")
	try ("sight check", sight_check, engine, origin + Vector (0, 0, 40), a)
	say ("stage", "sight checked")
	-- D and E: a bot whose vision and body are read and then taken, and the one it looks at
	say ("stage", "components check")
	local d, e = spawn (origin + Vector (0, 120, 10)), spawn (origin + Vector (0, 240, 10))
	try ("components check", components_check, engine, d, e)
	say ("stage", "components checked")
	-- its components die with it, through the destructors we took
	timer.Simple (5, function ()
		d:Remove ()
		timer.Simple (1, function () say ("components", "removed", tostring (IsValid (d))) end)
	end)
	say ("stage", "path cost")
	try ("path cost", path_cost_check, origin)
	-- F: a physics flyer
	say ("stage", "flight check")
	try ("flight check", flight_check, engine, origin + Vector (300, 300, 150))
	local probe = engine.EventProbe and engine.EventProbe ({ heard = {} })
	if not probe then say ("FAIL", "no EventProbe: not the probe build") end

	-- B: the tactical monitor over the scenario monitor
	local b = spawn (origin + Vector (120, 0, 10))
	local tactical = kinds.TacticalMonitor (
		{
			scenario = kinds.ScenarioMonitor (
				{
					choose = function (me) return 1 end,
					monitors = { "idle" },
					behaviors = { idle = function (me) return lua_action ("Idle") end },
					sides = function (me) return lua_action ("Sides") end,
					interrupts =
					{
						{ when = function (me) return me.ns_flag == true end,
							action = function (me) return lua_action ("Flag") end, reason = "flag" }
					},
					rechoose = 0.5
				}
			),
			retreat = function (me) return lua_action ("Retreat") end,
			commands = { hold = function (me) return lua_action ("Hold") end }
		}
	)

	-- C: NextLegs as the tree beside its main one
	local c = spawn (origin + Vector (-120, 0, 10))
	try ("InsertGroup legs", engine.InsertGroup, c, kinds.NextLegs ({ initial = lua_action ("LegsIdle") }))

	-- a bot takes an action once it has started (its BehaveStart): a tick after its spawn
	timer.Simple (1, function ()
		if probe then try ("Insert probe", engine.Insert, a, probe) end
		try ("Insert tactical", engine.Insert, b, tactical)
	end)

	timer.Simple (3, function ()
		say ("stack A", json (engine.Stack (a)))
		say ("stack B", json (engine.Stack (b)))
		say ("legs C",  json (engine.GroupStack and engine.GroupStack (c)))
		b.ns_flag = true
		-- what A is told
		try ("Command A", engine.Command, a, "probe-command")
		try ("Event A", engine.Event, a, "SmokeEvent", 1)
		try ("ShouldHurry A", engine.ShouldHurry, a)
		try ("Query A", engine.Query, a, "ShouldRetreat")
		try ("damage A",     function () a:TakeDamage (1, game.GetWorld (), game.GetWorld ()) end)
		try ("ignite A",     function () a:Ignite (1) end)
		try ("jump A",       function () a.loco:Jump () end)
		try ("sound A",      function () a:EmitSound ("ambient/explosions/explode_4.wav") end)
		try ("sound hint A", function ()
			sound.EmitHint (SOUND_COMBAT, a:GetPos () + Vector (50, 0, 0), 2000, 1, game.GetWorld ())
		end)
		-- GMod never calls NextBotManager's OnSound or OnWeaponFired; the probe build sends them
		-- through the bot's own responder slots, as the manager would
		if engine.ProbeResponder then
			try ("ProbeResponder OnSound",       engine.ProbeResponder, a, "OnSound")
			try ("ProbeResponder OnWeaponFired", engine.ProbeResponder, a, "OnWeaponFired")
		end
		local victim = ents.Create ("npc_citizen")
		if IsValid (victim) then
			victim:SetPos (origin + Vector (0, 120, 10))
			victim:Spawn ()
			timer.Simple (0.5, function ()
				if IsValid (victim) then victim:TakeDamage (1000, game.GetWorld (), game.GetWorld ()) end
			end)
		end
	end)

	timer.Simple (5, function ()
		say ("stack B after flag", json (engine.Stack (b)))
		try ("Command B hold", engine.Command, b, "hold")
	end)

	timer.Simple (7, function ()
		say ("stack B after hold", json (engine.Stack (b)))
		try ("End A", engine.End, a)
		try ("End B", engine.End, b)
		try ("End C", engine.End, c)
		if probe then
			-- how often each hook was heard, and in what order each was first heard
			local count, order = {}, {}
			for _, hook in ipairs (probe.heard) do
				if not count [hook] then order [#order + 1] = hook end
				count [hook] = (count [hook] or 0) + 1
			end
			for _, hook in ipairs (order) do say ("heard A", hook, tostring (count [hook])) end
		end
		local panics, dropped = engine.DrainPanicPool ()
		say ("panics", json (panics), tostring (dropped))
		say ("live", tostring (engine.GetActionCount ()))
		say ("done")
		-- last, since nothing has run a bot player on this engine before
		try ("player components", playerComponents, engine)
		try ("player keys",       player_keys,      engine)
	end)
end

file.Write ("ns_smoke.txt", "")
say ("autorun")
hook.Add ("InitPostEntity", "ns_smoke", function ()
	timer.Simple (1, function () try ("run", run) end)
end)
