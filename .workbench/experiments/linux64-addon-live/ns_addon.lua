-- linux64-addon-live: the addon itself (foundation's and NextSoldier's Lua on their linux64
-- binaries) on a live linux64 server, in sandbox. Installed by run.sh as an addon's
-- lua/autorun/server file; every line it keeps (data/ns_addon.txt) starts "[addon]".

local function say(...)
	local parts = { "[addon]" }
	for _, part in ipairs({ ... }) do parts[#parts + 1] = tostring(part) end
	local line = table.concat(parts, "\t")
	print(line)
	file.Append("ns_addon.txt", line .. "\n")
end

local errors = 0
hook.Add("OnLuaError", "ns_addon", function(text)
	errors = errors + 1
	if errors <= 8 then say("LUA ERROR", text) end
end)

local function native(f)
	return type(f) == "function" and debug.getinfo(f, "S").what == "C"
end

local function run()
	local engine = nextbot2 and nextbot2.engine
	say("loaded", "foundation native", native(list.queue and list.queue.New),
		"nextbot2.engine", engine ~= nil, "refused", tostring(engine and engine.refused),
		"nextsoldier.engine", nextsoldier ~= nil and nextsoldier.engine ~= nil,
		"refused", tostring(nextsoldier and nextsoldier.engine and nextsoldier.engine.refused))
	if not engine or engine.refused then return say("done") end
	say("parts", "ComputePath", engine.ComputePath ~= nil, tostring(engine.ComputePathRefused),
		"path cost direct", tostring(nextbot2.locomotion.path_cost.Direct),
		"actors refused", util.TableToJSON(engine.actor_refused or {}))
	-- every search the bots' own code hands the engine
	local searches, found = 0, 0
	local compute = engine.ComputePath
	if compute then
		engine.ComputePath = function(...)
			searches = searches + 1
			local got = compute(...)
			if got then found = found + 1 end
			return got
		end
	end
	hook.Add("NSPathFollowerDone", "ns_addon", function(follower, report)
		say("follower done", follower.ns_addon_task or "?", util.TableToJSON(report))
	end)
	local function send(name, from, to, seconds)
		local follower = ents.Create("npc_pathfollower")
		follower:SetPos(from)
		follower:Spawn()
		if not (follower.state and follower.state.follower) then
			say("FAIL", name, "the follower refused to start")
			return
		end
		follower.ns_addon_task = name
		follower:GiveTask(to, seconds)
		say("sent", name, "#" .. follower:EntIndex(), tostring(from), tostring(to),
			"straight", math.Round(from:Distance(to)))
		return follower
	end
	local origin = ents.FindByClass("info_player_start")[1]:GetPos()
	local start = origin + Vector(-300, 300, 10)
	-- across the map: the reachable area farthest from the start, by the mesh's own links
	local from = navmesh.GetNearestNavArea(start)
	local seen, queue, far, farthest = { [from:GetID()] = true }, { from }, from, 0
	while #queue > 0 do
		local area = table.remove(queue, 1)
		local d = area:GetCenter():DistToSqr(start)
		if d > farthest then far, farthest = area, d end
		for _, next in ipairs(area:GetAdjacentAreas()) do
			local rise = area:ComputeAdjacentConnectionHeightChange(next)
			if not seen[next:GetID()] and rise < 18 and rise > -200 then
				seen[next:GetID()] = true
				queue[#queue + 1] = next
			end
		end
	end
	send("across the map", start, far:GetCenter(), 90)
	send("near", origin + Vector(300, -300, 10), origin + Vector(-600, -500, 10), 60)
	-- up the map's ladder
	for _, area in ipairs(navmesh.GetAllNavAreas()) do
		local ladder = area:GetLaddersAtSide(0)[1]
		if ladder and IsValid(ladder:GetBottomArea()) then
			for _, top in ipairs({ ladder:GetTopForwardArea(), ladder:GetTopLeftArea(),
				ladder:GetTopRightArea(), ladder:GetTopBehindArea() }) do
				if IsValid(top) then
					send("up the ladder", ladder:GetBottomArea():GetCenter() + Vector(0, 0, 10), top:GetCenter(), 60)
					break
				end
			end
			break
		end
	end
	-- the city scanner: NextBot2's flyer
	local scanner = ents.Create("nextbot_cscanner")
	local hover = origin + Vector(300, 300, 200)
	scanner:SetPos(hover)
	scanner:Spawn()
	say("scanner", "#" .. scanner:EntIndex(), "valid", IsValid(scanner), "flyer", scanner.state ~= nil and scanner.state.loco ~= nil)
	local travelled, last = 0, hover
	timer.Create("ns_addon_scanner", 0.5, 0, function()
		if not IsValid(scanner) then return end
		travelled = travelled + scanner:GetPos():Distance(last)
		last = scanner:GetPos()
	end)
	timer.Simple(100, function()
		say("scanner after 100 s", "valid", IsValid(scanner), "flew", math.Round(travelled),
			"at", IsValid(scanner) and tostring(scanner:GetPos()) or "-",
			"in the world", IsValid(scanner) and util.IsInWorld(scanner:GetPos()))
		say("searches by the bots' own code", searches, "found", found)
		say("lua errors", errors, "panics", util.TableToJSON(engine.Panics and engine.Panics() or {}))
		say("done")
	end)
end

hook.Add("InitPostEntity", "ns_addon", function() timer.Simple(3, run) end)
