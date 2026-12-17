-- How near the engine's follower stands a bot player to its goal (base_nextbot_player's kept move:
-- PrecisePath, FollowPath, how.tolerance), measured on a live server. Installed by
-- run_srcds_smoke_linux.sh SERVER SECONDS precise_stand_smoke.lua as an addon's lua/autorun/server
-- file, NextBot2 and foundation linked beside it. A nextbot_walker is put at a spawn point, sent to
-- each goal from there in turn, and measured across the ground as its move settles and again
-- SETTLE_HOLD later; one precise move runs with the follow mode's calibration put in its place
-- (A3 undone), the state broken on purpose. Every line starts "[smoke]", kept in data/ns_smoke.txt.

local function Say (...)
	local line = table.concat ({ "[smoke]", ... }, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

-- How many goals, how far from the start they lie (across the ground), how level, how big an area
-- they stand in the middle of; how long a move may take; how long after settling it is measured
-- again; the seed goals are drawn by.
local GOALS, NEAREST, FARTHEST, LEVEL, AREA_SIDE = 3, 250, 900, 24, 96
local MOVE_LIMIT, SETTLE_HOLD, SEED = 20, 1, 20261217

local function MeasureAcross (a, b) return math.sqrt ((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2) end

-- The goals: centres of large level areas within reach of start, drawn by math.choice's Draw with
-- a source seeded here.
local function FindGoals (start)
	local candidates = {}
	for _, area in ipairs (navmesh.GetAllNavAreas ()) do
		local centre = area:GetCenter ()
		local across = MeasureAcross (centre, start)
		if across >= NEAREST and across <= FARTHEST and math.abs (centre.z - start.z) <= LEVEL
			and area:GetSizeX () >= AREA_SIDE and area:GetSizeY () >= AREA_SIDE then
			candidates [#candidates + 1] = centre
		end
	end
	table.sort (candidates, function (a, b) return a.x < b.x or a.x == b.x and a.y < b.y end)
	math.randomseed (SEED)
	return math.choice.Draw (candidates, GOALS, math.random), #candidates
end

-- The follow mode's calibration in a precise move's place: the bug A3 fixed, put back for one move.
local function StartFollowCalibration ()
	local calibrate = Path.Calibrate
	Path.Calibrate = function (path, mode, tolerance) return calibrate (path, Path.Mode ("follow"), tolerance) end
	return function () Path.Calibrate = calibrate end
end

local cases, current, ply, inputController, start, StopFollowCalibration = {}, nil, nil, nil, nil, nil

local function ReportCase (case, what)
	local pos = ply:GetPos ()
	local across = MeasureAcross (pos, case.goal)
	Say ("case", case.label, case.kind, "goal", tostring (case.goal), what, string.format ("%.2f", across),
		string.format ("dz %.1f", pos.z - case.goal.z))
end

local function BeginCase (case, now)
	ply:SetPos (start)
	ply:SetVelocity (-ply:GetVelocity ())
	inputController:StopMoving (ply)
	if case.broken then StopFollowCalibration = StartFollowCalibration () end
	case.move = inputController [case.kind] (inputController, ply, case.goal, case.how)
	case.began = now
end

local function StepCase ()
	local now = CurTime ()
	local case = current and cases [current]
	if not case then return end
	if not case.began then
		if not case.from or now >= case.from then BeginCase (case, now) end
		return
	end
	if not case.settled then
		if inputController:GetMove (ply) ~= case.move then
			case.settled = now
			if StopFollowCalibration then StopFollowCalibration () StopFollowCalibration = nil end
			ReportCase (case, "settled_after " .. string.format ("%.2fs", now - case.began) .. " across")
		elseif now - case.began > MOVE_LIMIT then
			case.settled = now
			if StopFollowCalibration then StopFollowCalibration () StopFollowCalibration = nil end
			inputController:StopMoving (ply)
			ReportCase (case, "timeout across")
		end
		return
	end
	if now - case.settled < SETTLE_HOLD then return end
	ReportCase (case, "still across")
	current = current + 1
	if cases [current] then
		cases [current].from = now + 0.2
		return
	end
	hook.Remove ("Think", "ns_precise_stand")
	Say ("done")
end

local function StartRun ()
	Say ("refused", tostring (nextbot2.player.Refused ()))
	local precise, follow = Path.Mode ("precise"), Path.Mode ("follow")
	Say ("modes", "precise tolerance", tostring (precise.tolerance), "lookahead", tostring (precise.lookahead),
		"follow tolerance", tostring (follow.tolerance), "lookahead", tostring (follow.lookahead))
	local why
	ply, why = player.CreateNextBot2 ("ns_precise")
	if not IsValid (ply) then
		Say ("FAIL", "no bot player", tostring (why))
		return
	end
	inputController = nextbot2.player.InputController (ply)
	timer.Simple (1, function ()
		start = ply:GetPos ()
		local goals, count = FindGoals (start)
		Say ("start", tostring (start), "candidates", tostring (count))
		for i, goal in ipairs (goals) do
			cases [#cases + 1] = { label = "precise" .. i, kind = "PrecisePath", goal = goal }
			cases [#cases + 1] = { label = "follow" .. i, kind = "FollowPath", goal = goal }
			cases [#cases + 1] = { label = "tolerance" .. i, kind = "PrecisePath", goal = goal, how = { tolerance = 48 } }
		end
		cases [#cases + 1] = { label = "broken", kind = "PrecisePath", goal = goals [1], broken = true }
		current = 1
		hook.Add ("Think", "ns_precise_stand", function ()
			local ok, err = pcall (StepCase)
			if not ok then
				Say ("FAIL", "step", tostring (err))
				hook.Remove ("Think", "ns_precise_stand")
			end
		end)
	end)
end

hook.Add ("InitPostEntity", "ns_precise_stand", function () timer.Simple (3, function ()
	local ok, err = pcall (StartRun)
	if not ok then Say ("FAIL", "run", tostring (err)) end
end) end)
