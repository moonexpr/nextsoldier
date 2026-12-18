-- linux64-compute-live: engine.ComputePath on a live linux64 server. Installed by run.sh as an
-- addon's lua/autorun/server file; every line it keeps (data/ns_compute.txt) starts "[compute]".
-- Load 1 checks the specs and times the searches, then changes the level; load 2 says whether
-- ComputePath bound again, which it does only if the first load's close put GMod's slot back.

local STAGE = "ns_compute_stage.txt"

local function say(...)
	local parts = { "[compute]" }
	for _, part in ipairs({ ... }) do parts[#parts + 1] = tostring(part) end
	local line = table.concat(parts, "\t")
	print(line)
	file.Append("ns_compute.txt", line .. "\n")
end

local ENT = {}
ENT.Base = "base_nextbot"
function ENT:Initialize()
	self:SetModel("models/player/kleiner.mdl")
	self:SetHealth(1000)
end
function ENT:RunBehaviour()
	while true do coroutine.yield() end
end
scripted_ents.Register(ENT, "ns_compute_bot")

local JUMP, DROP = 58, 200

local function base(more)
	local spec = { jumpHeight = JUMP, deathDropHeight = DROP }
	for key, value in pairs(more or {}) do spec[key] = value end
	return spec
end

local function fmt(n) return string.format("%.1f", n) end

-- One spec both ways: the engine's search priced in Rust, and GMod's Path:Compute asking the
-- native cost built from the same spec through Lua. `make` builds the spec afresh for each, so
-- neither reads the other's memos.
local function both(name, bot, goal, make, plain)
	local compute, native = nextbot2.engine.ComputePath, nextbot2.locomotion.path_cost
	local a, b = Path("Follow"), Path("Follow")
	local ok_a, found_a = pcall(compute, a, bot, goal, make())
	local ok_b, found_b = pcall(function() return b:Compute(bot, goal, native.New(make())) end)
	if not (ok_a and ok_b) then
		say("FAIL", name, tostring(found_a), tostring(found_b))
		return
	end
	local same = found_a == found_b and math.abs(a:GetLength() - b:GetLength()) < 0.01
		and #a:GetAllSegments() == #b:GetAllSegments()
	say(same and "ok" or "FAIL", name, "ComputePath", found_a, fmt(a:GetLength()), #a:GetAllSegments(),
		"Path:Compute", found_b, fmt(b:GetLength()), #b:GetAllSegments(),
		"plain", plain and fmt(plain) or "-")
	return a
end

local function ms(count, f)
	local start = SysTime()
	for _ = 1, count do f() end
	return string.format("%.3f", (SysTime() - start) * 1000 / count)
end

local function oracle(area, from, ladder, elevator, length)
	if not IsValid(from) then return 0 end
	local rise = from:ComputeAdjacentConnectionHeightChange(area)
	if not (rise < JUMP and rise >= -DROP) then return -1 end
	local step
	if IsValid(ladder) then
		step = ladder:GetLength()
	elseif length > 0 then
		step = length
	else
		step = area:GetCenter():Distance(from:GetCenter())
	end
	return from:GetCostSoFar() + step
end

local function speed(name, bot, goal, count)
	local compute, native = nextbot2.engine.ComputePath, nextbot2.locomotion.path_cost
	local spec, cost = base(), native.New(base())
	local path = Path("Follow")
	say("speed", name, "ms a search over", count,
		"ComputePath", ms(count, function() compute(path, bot, goal, spec) end),
		"Path:Compute native cost", ms(count, function() path:Compute(bot, goal, cost) end),
		"Path:Compute Lua cost", ms(count, function() path:Compute(bot, goal, oracle) end),
		"Path:Compute no generator", ms(count, function() path:Compute(bot, goal) end))
end

local function specs(bot, goal, plain, far)
	local segments = plain:GetAllSegments()
	local length = plain:GetLength()
	local mid = segments[math.floor(#segments / 2)].area:GetID()
	local before = segments[math.floor(#segments / 2) - 1].area:GetID()
	both("base", bot, goal, function() return base() end, length)
	both("links bound 200", bot, goal, function() return base({ links = 200 }) end, length)
	both("annotations closed " .. mid, bot, goal, function()
		return base({ annotations = { closed = { [mid] = true }, factors = {} } })
	end, length)
	both("annotations factor 10 on " .. mid, bot, goal, function()
		return base({ annotations = { closed = {}, factors = { [mid] = 10 } } })
	end, length)
	local every = {}
	for _, area in ipairs(navmesh.GetAllNavAreas()) do every[area:GetID()] = 40 end
	both("passBeside 40 every area", bot, goal, function() return base({ passBeside = every }) end, length)
	-- a way round prices only a rise past the jump: toward the area out of reach, where rises
	-- refuse links, with and without
	both("out of reach", bot, far, function() return base() end)
	both("out of reach, passBeside 40 every area", bot, far, function()
		return base({ passBeside = every })
	end)
	for _, takes in ipairs({ false, true }) do
		local asked = 0
		both("sprint link " .. before .. ">" .. mid .. " bot takes it " .. tostring(takes), bot, goal, function()
			return base({
				sprints = { [before] = { [mid] = true } },
				sprintJump = function() asked = asked + 1 return takes end,
			})
		end, length)
		say("sprintJump asked", asked)
	end
	both("clearance refusing " .. mid, bot, goal, function()
		local clearance = { areas = {}, links = {} }
		function clearance:Area(area) return area:GetID() ~= mid end
		function clearance:Link() return true end
		return base({ clearance = clearance })
	end, length)
	say("panics", util.TableToJSON(nextbot2.engine.DrainPanicPool and nextbot2.engine.DrainPanicPool() or {}))
end

-- A ladder link: the bot stood at each ladder's foot in turn, a search to each area at its top.
local function ladders(bot, done)
	local climbs = {}
	for _, area in ipairs(navmesh.GetAllNavAreas()) do
		for _, ladder in ipairs(area:GetLaddersAtSide(0)) do
			local foot = ladder:GetBottomArea()
			for _, top in ipairs({ ladder:GetTopForwardArea(), ladder:GetTopLeftArea(),
				ladder:GetTopRightArea(), ladder:GetTopBehindArea() }) do
				if IsValid(foot) and IsValid(top) then climbs[#climbs + 1] = { foot = foot, top = top } end
			end
		end
	end
	say("ladder climbs on the mesh", #climbs)
	local climb = climbs[1]
	if not climb then return done() end
	bot:SetPos(climb.foot:GetCenter() + Vector(0, 0, 10))
	timer.Simple(1.5, function()
		local ran, err = pcall(function()
			local goal = climb.top:GetCenter()
			local a = both("ladder " .. climb.foot:GetID() .. ">" .. climb.top:GetID(), bot, goal,
				function() return base() end)
			local rungs = 0
			for _, segment in ipairs(a and a:GetAllSegments() or {}) do
				if IsValid(segment.ladder) then rungs = rungs + 1 end
			end
			say(rungs > 0 and "ok" or "FAIL", "ladder segments on ComputePath's path", rungs)
		end)
		if not ran then say("FAIL", "ladders", tostring(err)) end
		done()
	end)
end

local function run()
	local ok, why = pcall(require, "nextbot2")
	local engine = nextbot2 and nextbot2.engine
	if not ok or not engine or engine.refused then
		say("FAIL", "no engine", tostring(why), tostring(engine and engine.refused))
		return
	end
	local stage = file.Read(STAGE) or "1"
	say("load", stage, "map", game.GetMap(), "ComputePath", engine.ComputePath ~= nil,
		"refused", tostring(engine.ComputePathRefused), "areas", navmesh.GetNavAreaCount())
	if not engine.ComputePath then return end
	local origin = ents.FindByClass("info_player_start")[1]:GetPos()
	local bot = ents.Create("ns_compute_bot")
	bot:SetPos(origin + Vector(-300, 300, 10))
	bot:Spawn()
	timer.Simple(1.5, function()
		local ran, err = pcall(function()
			local far, farthest = nil, 0
			for _, area in ipairs(navmesh.GetAllNavAreas()) do
				local d = area:GetCenter():DistToSqr(bot:GetPos())
				if d > farthest then far, farthest = area, d end
			end
			-- the farthest area is out of reach: where the search toward it ends is in reach
			local partial = Path("Follow")
			partial:Compute(bot, far:GetCenter(), nextbot2.locomotion.path_cost.New(base()))
			local segments = partial:GetAllSegments()
			local goal = segments[#segments].area:GetCenter()
			local plain = Path("Follow")
			local found = engine.ComputePath(plain, bot, goal, base())
			say("reachable goal", "found", found, "length", fmt(plain:GetLength()), "segments",
				#plain:GetAllSegments())
			local own = Path("Follow")
			say("GMod's own", "generator", own:Compute(bot, goal, oracle), fmt(own:GetLength()),
				"none", own:Compute(bot, goal), fmt(own:GetLength()))
			if stage == "1" then
				specs(bot, goal, plain, far:GetCenter())
				speed("in reach", bot, goal, 200)
				speed("out of reach (the whole mesh)", bot, far:GetCenter(), 50)
				ladders(bot, function()
					say("panics", util.TableToJSON(engine.DrainPanicPool and engine.DrainPanicPool() or {}))
					file.Write(STAGE, "2")
					say("changing level")
					timer.Simple(1, function() RunConsoleCommand("changelevel", game.GetMap()) end)
				end)
			else
				say("panics", util.TableToJSON(engine.DrainPanicPool and engine.DrainPanicPool() or {}))
				say("done")
			end
		end)
		if not ran then say("FAIL", "run", tostring(err)) end
	end)
end

hook.Add("InitPostEntity", "ns_compute", function() timer.Simple(3, run) end)
