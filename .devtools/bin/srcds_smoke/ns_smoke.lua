-- A live smoke run of gmsv_nextsoldier_win64.dll's native acts on a bare server: installed by
-- run_srcds_smoke.sh as an addon's lua/autorun/server file. Every line it prints starts
-- "[smoke]"; the script reads them. Bot A runs EventProbe (the `probe` build), which notes every
-- hook it hears; B runs TacticalMonitor over ScenarioMonitor; C runs NextLegs beside its tree.

-- Printed, and kept in data/ns_smoke.txt: under Wine the console stops reaching the terminal
-- once the server has started.
local function say(...)
	local line = table.concat({ "[smoke]", ... }, "\t")
	print(line)
	file.Append("ns_smoke.txt", line .. "\n")
end

local function try(what, f, ...)
	local ok, err = pcall(f, ...)
	if not ok then say("FAIL", what, err) end
	return ok, err
end

local function json(t)
	return util.TableToJSON(t or {}) or tostring(t)
end

-- A NextBot that stands where it is put and runs whatever the engine holds.
local ENT = {}
ENT.Base = "base_nextbot"
function ENT:Initialize()
	self:SetModel("models/player/kleiner.mdl")
	self:SetHealth(1000)
end
function ENT:RunBehaviour()
	while true do coroutine.yield() end
end
scripted_ents.Register(ENT, "ns_smoke_bot")

local function spawn(at)
	local bot = ents.Create("ns_smoke_bot")
	bot:SetPos(at)
	bot:Spawn()
	return bot
end

local function lua_action(name)
	return { name = name }
end

local function run()
	local ok = try("require", require, "nextsoldier")
	local engine = nextsoldier and nextsoldier.engine
	if not ok or not engine then
		say("FAIL", "no nextsoldier.engine")
		return
	end
	if engine.refused then
		say("FAIL", "refused", engine.refused)
		return
	end
	say("bound", "puppet_refused", json(engine.puppet_refused))
	say("kinds", tostring(engine.TacticalMonitor), tostring(engine.ScenarioMonitor),
		tostring(engine.NextLegs), tostring(engine.EventProbe))

	local origin = Vector(0, 0, 0)
	local spawns = ents.FindByClass("info_player_start")
	if spawns[1] then origin = spawns[1]:GetPos() end

	-- A: the probe
	local a = spawn(origin + Vector(0, 0, 10))
	local probe = engine.EventProbe and engine.EventProbe({ heard = {} })
	if not probe then say("FAIL", "no EventProbe: not the probe build") end

	-- B: the tactical monitor over the scenario monitor
	local b = spawn(origin + Vector(120, 0, 10))
	local tactical = engine.TacticalMonitor({
		scenario = engine.ScenarioMonitor({
			choose = function(me) return 1 end,
			monitors = { "idle" },
			behaviors = { idle = function(me) return lua_action("Idle") end },
			sides = function(me) return lua_action("Sides") end,
			interrupts = {
				{ when = function(me) return me.ns_flag == true end,
				  action = function(me) return lua_action("Flag") end, reason = "flag" },
			},
			rechoose = 0.5,
		}),
		retreat = function(me) return lua_action("Retreat") end,
		commands = { hold = function(me) return lua_action("Hold") end },
	})

	-- C: NextLegs as the tree beside its main one
	local c = spawn(origin + Vector(-120, 0, 10))
	try("InsertGroup legs", engine.InsertGroup, c, engine.NextLegs({ initial = lua_action("LegsIdle") }))

	-- a bot takes an action once it has started (its BehaveStart): a tick after its spawn
	timer.Simple(1, function()
		if probe then try("Insert probe", engine.Insert, a, probe) end
		try("Insert tactical", engine.Insert, b, tactical)
	end)

	timer.Simple(3, function()
		say("stack A", json(engine.Stack(a)))
		say("stack B", json(engine.Stack(b)))
		say("legs C", json(engine.GroupStack and engine.GroupStack(c)))
		b.ns_flag = true
		-- what A is told
		try("Command A", engine.Command, a, "probe-command")
		try("Event A", engine.Event, a, "SmokeEvent", 1)
		try("ShouldHurry A", engine.ShouldHurry, a)
		try("Query A", engine.Query, a, "ShouldRetreat")
		try("damage A", function() a:TakeDamage(1, game.GetWorld(), game.GetWorld()) end)
		try("ignite A", function() a:Ignite(1) end)
		try("jump A", function() a.loco:Jump() end)
		try("sound A", function() a:EmitSound("ambient/explosions/explode_4.wav") end)
		try("sound hint A", function() sound.EmitHint(SOUND_COMBAT, a:GetPos() + Vector(50, 0, 0), 2000, 1, game.GetWorld()) end)
		-- GMod never calls NextBotManager's OnSound or OnWeaponFired; the probe build sends them
		-- through the bot's own responder slots, as the manager would
		if engine.ProbeResponder then
			try("ProbeResponder OnSound", engine.ProbeResponder, a, "OnSound")
			try("ProbeResponder OnWeaponFired", engine.ProbeResponder, a, "OnWeaponFired")
		end
		local victim = ents.Create("npc_citizen")
		if IsValid(victim) then
			victim:SetPos(origin + Vector(0, 120, 10))
			victim:Spawn()
			timer.Simple(0.5, function()
				if IsValid(victim) then victim:TakeDamage(1000, game.GetWorld(), game.GetWorld()) end
			end)
		end
	end)

	timer.Simple(5, function()
		say("stack B after flag", json(engine.Stack(b)))
		try("Command B hold", engine.Command, b, "hold")
	end)

	timer.Simple(7, function()
		say("stack B after hold", json(engine.Stack(b)))
		try("End A", engine.End, a)
		try("End B", engine.End, b)
		try("End C", engine.End, c)
		if probe then
			-- how often each hook was heard, and in what order each was first heard
			local count, order = {}, {}
			for _, hook in ipairs(probe.heard) do
				if not count[hook] then order[#order + 1] = hook end
				count[hook] = (count[hook] or 0) + 1
			end
			for _, hook in ipairs(order) do say("heard A", hook, tostring(count[hook])) end
		end
		local panics, dropped = engine.Panics()
		say("panics", json(panics), tostring(dropped))
		say("live", tostring(engine.Live()))
		say("done")
	end)
end

file.Write("ns_smoke.txt", "")
say("autorun")
hook.Add("InitPostEntity", "ns_smoke", function()
	timer.Simple(1, function() try("run", run) end)
end)
