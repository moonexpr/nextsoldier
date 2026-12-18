-- What the engine's PathFollower does with a bot player (nextbot_walker, made by the binary's
-- CreateBotPlayer) on a path segment that climbs a ladder, hops up a ledge, vaults an obstacle or
-- crosses a laid sprint jump: experiments/bot-player-scripted-moves. Installed by that
-- experiment's run.sh through run_srcds_smoke_linux.sh, NextBot2, foundation and NavGen+ linked
-- beside it. For each case the walker is put at its start, its VInputs dispatched with audit (so
-- engine.VInputsReport counts every slot of its locomotion), sent to its goal by WalkTo, and
-- recorded: the path's segments as the engine laid them, its position over time, the tick
-- engine.PathOutcome first answers, how its walk ends and the VInputs' report. The obstacles are
-- props put on a level leg the mesh knows nothing of; one too tall to climb is the state broken on
-- purpose. Each case is a new life of the bot, put at its start, but for one that walks on from
-- where the case before left it (keep). The sprint jumps are NavGen+'s, laid on the mesh in memory
-- (navgenplus.mesh.links' Bridge), and the ladders listed by the areas at their ends as NavGen+'s
-- repair lists them (navgenplus.mesh.ladders' Reconnect); nothing is saved. A start in the pool
-- asks where the search starts from (the path's first point, from the bot). Every line starts
-- "[smoke]", kept in data/ns_smoke.txt.

local function Say (...)
	local parts = { "[smoke]" }
	for _, part in ipairs ({ ... }) do parts [#parts + 1] = tostring (part) end
	local line = table.concat (parts, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

-- The SDK's Path::SegmentType and NavTraverseType (NextBotPath.h, nav.h), as GetAllSegments
-- gives them: numbers, which GMod names nowhere.
local SEGMENT_TYPES = { [0] = "ON_GROUND", "DROP_DOWN", "CLIMB_UP", "JUMP_OVER_GAP", "LADDER_UP", "LADDER_DOWN" }
local TRAVERSE_TYPES =
{
	[0] = "GO_NORTH", "GO_EAST", "GO_SOUTH", "GO_WEST", "GO_LADDER_UP", "GO_LADDER_DOWN", "GO_JUMP",
	"GO_ELEVATOR_UP", "GO_ELEVATOR_DOWN"
}

-- How long a case may walk, how long a bot stands where it was put before it is sent, how often
-- its position is kept, how long between cases; how many ledges and sprint jumps are tried; the
-- seed they are drawn by; how far either side of an obstacle a walk starts and ends; the least
-- side of the area an obstacle stands in the middle of.
local WALK_LIMIT, SETTLE, SAMPLE, GAP = 15, 1, 0.1, 0.3
local LEDGES, SPRINTS, SEED = 3, 3, 20261217
local OBSTACLE_RUN, OBSTACLE_AREA = 220, 480
-- The cases walked, by label, read from data/ns_smoke_cases.txt (labels apart by spaces); all of
-- them where it is missing or empty.
local ONLY = {}
for label in string.gmatch (file.Read ("ns_smoke_cases.txt", "DATA") or "", "%S+") do ONLY [label] = true end
-- The obstacles, smallest first; the last too tall for any jump: the state broken on purpose.
local OBSTACLES =
{
	{ label = "vault_crate", model = "models/props_junk/wood_crate001a.mdl" },
	{ label = "vault_barrier", model = "models/props_c17/concrete_barrier001a.mdl" },
	{ label = "broken_container", model = "models/props_wasteland/cargo_container01.mdl" }
}

local Player = nextbot2.player
local Engine = nextbot2.engine

local ply, inputController, measures
local cases, current, swept = {}, 0, false
-- what appends the ladder cases, after every other; what lists the ladders by their ends' areas
local AddLadderCasesLast, ReconnectLadders, Keys

local function FormatVector (v) return string.format ("%.0f %.0f %.0f", v.x, v.y, v.z) end
local function MeasureAcross (a, b) return math.sqrt ((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2) end

local function SortByIds (list)
	table.sort (list, function (p, q) return p.a < q.a or p.a == q.a and p.b < q.b end)
	return list
end

local function DrawSome (list, count)
	math.randomseed (SEED)
	return math.choice.Draw (list, count, math.random)
end

-------------------------------------------------------------------------------
-- The cases

-- Every ladder on the mesh, once, by id.
local function FindLadders ()
	local seen, ladders = {}, {}
	for _, area in ipairs (navmesh.GetAllNavAreas ()) do
		for _, ladder in ipairs (area:GetLadders ()) do
			if not seen [ladder:GetID ()] then
				seen [ladder:GetID ()] = true
				ladders [#ladders + 1] = ladder
			end
		end
	end
	table.sort (ladders, function (p, q) return p:GetID () < q:GetID () end)
	return ladders
end

local function FindLadderTop (ladder)
	return ladder:GetTopForwardArea () or ladder:GetTopBehindArea () or ladder:GetTopLeftArea ()
		or ladder:GetTopRightArea ()
end

-- Links rising more than a step and no more than the bot's jump, from a to b, both areas flat and
-- dry (a start in the water stands off the mesh, and its search starts from where it last stood on
-- it).
local function FindLedges ()
	local ledges = {}
	for _, a in ipairs (navmesh.GetAllNavAreas ()) do
		for _, b in ipairs (a:GetAdjacentAreas ()) do
			local rise = a:ComputeAdjacentConnectionHeightChange (b)
			if rise > measures.stepHeight and rise <= measures.maxJumpHeight and a:IsFlat () and b:IsFlat ()
				and not a:IsUnderwater () and not b:IsUnderwater () then
				ledges [#ledges + 1] = { a = a:GetID (), b = b:GetID (), rise = rise }
			end
		end
	end
	return SortByIds (ledges)
end

-- The level area most room either way, and the axis it is longest along.
local function FindOpenGround ()
	local best, room
	for _, area in ipairs (navmesh.GetAllNavAreas ()) do
		local sizeX, sizeY = area:GetSizeX (), area:GetSizeY ()
		local long, short = math.max (sizeX, sizeY), math.min (sizeX, sizeY)
		if long >= OBSTACLE_AREA and area:IsFlat () and (not room or short > room) then best, room = area, short end
	end
	if not best then return nil end
	local axis = best:GetSizeX () >= best:GetSizeY () and Vector (1, 0, 0) or Vector (0, 1, 0)
	return best, axis
end

-- An obstacle across the walk at centre, its long side across axis, standing on the floor: the
-- function that spawns it, which returns what removes it.
local function PlaceObstacle (obstacle, centre, axis)
	return function ()
		local prop = ents.Create ("prop_physics")
		prop:SetModel (obstacle.model)
		prop:SetPos (centre)
		prop:Spawn ()
		local mins, maxs = prop:OBBMins (), prop:OBBMaxs ()
		local alongX = maxs.x - mins.x >= maxs.y - mins.y
		local acrossAxis = (alongX and axis.y ~= 0) or (not alongX and axis.x ~= 0)
		prop:SetAngles (acrossAxis and Angle (0, 0, 0) or Angle (0, 90, 0))
		prop:SetPos (centre - Vector (0, 0, mins.z))
		local physics = prop:GetPhysicsObject ()
		if IsValid (physics) then physics:EnableMotion (false) end
		Say ("obstacle", obstacle.label, obstacle.model, "size", FormatVector (maxs - mins),
			"at", FormatVector (prop:GetPos ()))
		return function () if IsValid (prop) then prop:Remove () end end
	end
end

local function AddCase (case)
	if next (ONLY) and not ONLY [case.label] then return end
	cases [#cases + 1] = case
end

local function AddLadderCases ()
	local ladders = FindLadders ()
	Say ("survey", "ladders", #ladders)
	for _, ladder in ipairs (ladders) do
		local bottom, top = ladder:GetBottomArea (), FindLadderTop (ladder)
		Say ("ladder", ladder:GetID (), "bottom", FormatVector (ladder:GetBottom ()), "top",
			FormatVector (ladder:GetTop ()),
			"length", string.format ("%.0f", ladder:GetLength ()), "normal", FormatVector (ladder:GetNormal () * 100),
			"bottomArea", bottom and bottom:GetID () or "-", "topArea", top and top:GetID () or "-",
			"nb_ladder_align_range", GetConVar ("nb_ladder_align_range"):GetFloat ())
	end
	local ladder = ladders [1]
	if not ladder then return function () end end
	local bottom, top = ladder:GetBottomArea (), FindLadderTop (ladder)
	if not (bottom and top) then return function () end end
	local beyond = bottom:GetAdjacentAreas () [1] or bottom
	-- walked last: a bot let go of on a ladder stayed on it (MOVETYPE_LADDER) through a new life
	return function ()
		ReconnectLadders (bottom, top)
		AddCase ({ label = "ladder_up", start = bottom:GetCenter (), goal = top:GetCenter () })
		-- down from the top, with no new life: its top is a vent, which a body put there standing sticks in,
		-- so the one the climb left crouched there is put at its centre
		AddCase ({ label = "ladder_down", keep = true, start = top:GetCenter (), goal = bottom:GetCenter () })
		-- let go of once the ladder holds it, then walked on from there with no new life
		AddCase ({ label = "ladder_let_go", start = bottom:GetCenter (), goal = top:GetCenter (), cutOnLadder = true })
		AddCase ({ label = "walk_after_ladder", keep = true, goal = beyond:GetCenter () })
	end
end

-- The first pool area (under water) by id with a dry area beside it: a walk from in the water to
-- the side.
local function AddPoolCase ()
	local areas = navmesh.GetAllNavAreas ()
	table.sort (areas, function (p, q) return p:GetID () < q:GetID () end)
	for _, area in ipairs (areas) do
		if area:IsUnderwater () then
			for _, side in ipairs (area:GetAdjacentAreas ()) do
				if not side:IsUnderwater () then
					Say ("survey", "pool", area:GetID (), "side", side:GetID ())
					AddCase ({ label = "pool_start", start = area:GetCenter (), goal = side:GetCenter () })
					return
				end
			end
		end
	end
	Say ("survey", "pool", "none")
end

local function AddLedgeCases ()
	local ledges = FindLedges ()
	Say ("survey", "ledges", #ledges, "rise above", measures.stepHeight, "up to", measures.maxJumpHeight)
	for i, ledge in ipairs (DrawSome (ledges, LEDGES)) do
		local a, b = navmesh.GetNavAreaByID (ledge.a), navmesh.GetNavAreaByID (ledge.b)
		Say ("ledge", i, "from", ledge.a, "to", ledge.b, "rise", string.format ("%.1f", ledge.rise))
		AddCase ({ label = "ledge" .. i, start = a:GetCenter (), goal = b:GetCenter (), link = ledge })
	end
end

local function AddObstacleCases ()
	local area, axis = FindOpenGround ()
	if not area then
		Say ("survey", "open ground", "none")
		return
	end
	local centre = area:GetCenter ()
	centre.z = area:GetZ (centre)
	Say ("survey", "open ground", area:GetID (), "size", area:GetSizeX (), area:GetSizeY (), "axis",
		FormatVector (axis))
	for _, obstacle in ipairs (OBSTACLES) do
		if util.IsValidModel (obstacle.model) then
			AddCase (
				{
					label = obstacle.label,
					start = centre - axis * OBSTACLE_RUN,
					goal = centre + axis * OBSTACLE_RUN,
					setup = PlaceObstacle (obstacle, centre, axis)
				}
			)
		else
			Say ("obstacle", obstacle.label, "no model", obstacle.model)
		end
	end
	AddCase ({ label = "vault_none", start = centre - axis * OBSTACLE_RUN, goal = centre + axis * OBSTACLE_RUN })
end

local function AddSprintCases ()
	local jumps = SortByIds (navmesh.GetSprintJumps ())
	Say ("survey", "sprint jumps", #jumps, "mp_nav_sprint_run", GetConVar ("mp_nav_sprint_run"):GetFloat ())
	for i, jump in ipairs (DrawSome (jumps, SPRINTS)) do
		local a, b = navmesh.GetNavAreaByID (jump.a), navmesh.GetNavAreaByID (jump.b)
		Say ("sprint", i, "from", jump.a, "to", jump.b, "takeoff", FormatVector (jump.from),
			"landing", FormatVector (jump.to),
			"flight", string.format ("%.2fs", jump.flight.duration))
		AddCase ({ label = "sprint" .. i, start = a:GetCenter (), goal = b:GetCenter (), link = jump })
	end
end

-------------------------------------------------------------------------------
-- NavGen+'s sprint jumps, laid in memory

-- What NavGen+ asks of a host, for the sweeps alone: the masks a player moves under and the
-- walker's body; it runs nothing else.
local function InstallNavHost ()
	navgenplus.host.Install (
		{
			Allowed = function () return false end,
			Begin = function () return false, "a probe" end,
			Finish = function () end,
			Progress = function () end,
			MapFile = function () return nil end,
			Masks = function () return { solid = MASK_PLAYERSOLID, brushes = MASK_PLAYERSOLID_BRUSHONLY } end,
			Body = function ()
				local half = measures.hullWidth / 2
				return
				{
					hullMin = { x = -half, y = -half, z = 0 },
					hullMax = { x = half, y = half, z = measures.standHeight },
					jump = measures.maxJumpHeight
				}
			end,
			IsFloor = function () return false end
		}
	)
end

local function LoadNavGenPlus ()
	navgenplus = navgenplus or {}
	for _, path in ipairs ({ "host", "convars", "gaps", "clearance", "mesh/walker", "mesh/links", "mesh/ladders" }) do
		include ("navgenplus/" .. path .. ".lua")
	end
	InstallNavHost ()
end

-- How many ladders each end's area lists on its side (its foot's up, its top's down).
local function LaddersListed (bottom, top)
	return #bottom:GetLaddersAtSide (0), #top:GetLaddersAtSide (1)
end

-- The ladders listed by the areas at their ends, as NavGen+'s repair lists them as a mesh loads;
-- nothing saved.
function ReconnectLadders (bottom, top)
	local up, down = LaddersListed (bottom, top)
	local save = navmesh.Save
	navmesh.Save = function () end
	local ok, listed = pcall (navgenplus.mesh.ladders.Reconnect)
	navmesh.Save = save
	local upAfter, downAfter = LaddersListed (bottom, top)
	Say ("ladders", "reconnect", tostring (ok), tostring (listed), "bottom up", up, "->", upAfter,
		"top down", down, "->", downAfter)
end

-------------------------------------------------------------------------------
-- A case's walk

-- The path the walker's follower walks it along: its locomotion's, as GetPaths lists it.
local function FollowedPath ()
	for _, held in ipairs (inputController:GetPaths (ply)) do
		if held.owner == "locomotion" then return held.path end
	end
end

local function ReportSegments (case, path)
	local segments = path:GetAllSegments () or {}
	local first = segments [1] and segments [1].pos
	Say ("case", case.label, "segments", #segments, "length", string.format ("%.0f", path:GetLength ()),
		"firstPointFrom", first and string.format ("%.0f", first:Distance (ply:GetPos ())) or "-")
	for i, segment in ipairs (segments) do
		Say ("segment", case.label, i, SEGMENT_TYPES [segment.type] or segment.type,
			TRAVERSE_TYPES [segment.how] or segment.how,
			FormatVector (segment.pos), "area", segment.area and segment.area:GetID () or "-",
			"ladder", segment.ladder and segment.ladder:GetID () or "-")
	end
end

local function StartWalk (case, now)
	if case.setup then case.teardown = case.setup () end
	Engine.SetBodyMeasures (ply, measures)
	-- the dispatch set up first, audited, so WalkTo's own DispatchVInputs only gives it its path
	Engine.DispatchVInputs (
		ply,
		{
			now = now,
			interval = engine.TickInterval (),
			speed = inputController.LocomotionDefaults.RunSpeed,
			pan = inputController.VInputsPan,
			audit = true
		}
	)
	local points = inputController:WalkTo (ply, case.goal)
	case.began, case.samples, case.lastSample = now, {}, -math.huge
	Say ("case", case.label, "from", FormatVector (ply:GetPos ()), "movetypeLeft", case.movetypeLeft,
		"to", FormatVector (case.goal))
	if not points then
		case.ended = now
		local area = navmesh.GetNavArea (ply:GetPos (), 40)
		local nearest = navmesh.GetNearestNavArea (ply:GetPos (), false, 500, false, true)
		Say ("case", case.label, "unreachable", "status", tostring (inputController:WalkStatus (ply)), "area",
			area and area:GetID () or "-", "nearest", nearest and nearest:GetID () or "-", "ground",
			tostring (ply:IsOnGround ()),
			"crouching", tostring (ply:Crouching ()), "velocity", FormatVector (ply:GetVelocity ()))
		return
	end
	local path = FollowedPath ()
	if not path then
		Say ("FAIL", case.label, "the walker's path is not among its paths")
		return
	end
	ReportSegments (case, path)
end

-- The segment the engine's follower is heading for, as "TYPE x y z", or "-" with none.
local function FollowedGoal ()
	local path = FollowedPath ()
	local goal = path and path:GetCurrentGoal ()
	if not goal then return "-" end
	return (SEGMENT_TYPES [goal.type] or tostring (goal.type)) .. " " .. FormatVector (goal.pos)
end

-- The keys its last command held that a climb asks (forward, back, duck, jump), and whether it
-- crouches: "FD c", "-" for none.
local KEYS = { { IN_FORWARD, "F" }, { IN_BACK, "B" }, { IN_DUCK, "D" }, { IN_JUMP, "J" } }

function Keys ()
	local held = {}
	for _, key in ipairs (KEYS) do
		if ply:KeyDown (key [1]) then held [#held + 1] = key [2] end
	end
	return (#held > 0 and table.concat (held) or "-") .. (ply:Crouching () and " c" or "")
end

-- The speed the game's movement last held the bot to, MaxSpeed's min of its max and client max
-- speeds: what HL2's ladders move a player onto a ladder and off it at (StartForcedMove).
local moveSpeed = {}
hook.Add ("SetupMove", "nextsoldier/smoke/scripted-moves", function (who, mv)
	if who ~= ply then return end
	moveSpeed.max, moveSpeed.client = mv:GetMaxSpeed (), mv:GetMaxClientSpeed ()
end)

local function MoveSpeed ()
	if not moveSpeed.max then return "-" end
	local client = moveSpeed.client
	return string.format ("%.0f", client > 0 and math.min (client, moveSpeed.max) or moveSpeed.max)
end

local function KeepSample (case, now)
	if now - case.lastSample < SAMPLE then return end
	case.lastSample = now
	local pos = ply:GetPos ()
	case.samples [#case.samples + 1] =
	{
		t = now - case.began,
		pos = pos,
		ground = ply:IsOnGround (),
		movetype = ply:GetMoveType (),
		speed = ply:GetVelocity ():Length2D (),
		goal = FollowedGoal (),
		keys = Keys (),
		pitch = ply:EyeAngles ().p,
		maxSpeed = MoveSpeed ()
	}
end

local function ReportWalk (case, now, why)
	local samples, pos = case.samples, ply:GetPos ()
	local low, high, travelled, last = math.huge, -math.huge, 0, nil
	local ladderTime, airTime = 0, 0
	for _, s in ipairs (samples) do
		low, high = math.min (low, s.pos.z), math.max (high, s.pos.z)
		if last then travelled = travelled + s.pos:Distance (last) end
		if s.movetype == MOVETYPE_LADDER then ladderTime = ladderTime + SAMPLE end
		if not s.ground then airTime = airTime + SAMPLE end
		last = s.pos
	end
	local report = Engine.VInputsReport (ply) or {}
	local counts = {}
	for name, count in SortedPairs (report.counts or {}) do counts [#counts + 1] = name .. "=" .. count end
	Say ("result", case.label, "ended", why, "status", tostring (inputController:WalkStatus (ply)),
		"outcome", tostring (case.outcome),
		"outcomeAt", case.outcomeAt and string.format ("%.2fs", case.outcomeAt) or "-",
		"walked", string.format ("%.2fs", now - case.began),
		"across", string.format ("%.1f", MeasureAcross (pos, case.goal)),
		"dz", string.format ("%.1f", pos.z - case.goal.z), "zRange", string.format ("%.0f..%.0f", low, high),
		"travelled", string.format ("%.0f", travelled), "onLadder", string.format ("%.1fs", ladderTime),
		"inAir", string.format ("%.1fs", airTime), "updates", tostring (report.updates),
		"following", tostring (report.following))
	Say ("counts", case.label, table.concat (counts, " "))
	local changes = case.changes or {}
	Say ("movetypes", case.label, #changes, table.concat (changes, " ", 1, math.min (#changes, 60)))
	for i, s in ipairs (samples) do
		-- every sample of a forced move onto a ladder or off it (MOVETYPE_NONE), to see it move
		if i % 2 == 1 or i == #samples or s.movetype == MOVETYPE_NONE then
			Say ("track", case.label, string.format ("%.1f", s.t), FormatVector (s.pos),
				s.ground and "ground" or "air",
				"movetype", s.movetype, "speed", string.format ("%.0f", s.speed), "goal", s.goal, "keys", s.keys,
				"pitch", string.format ("%.0f", s.pitch), "maxSpeed", s.maxSpeed)
		end
	end
end

-- Each change of its move type, every tick, as "time:movetype": the ladder's forced moves
-- (MOVETYPE_NONE) last a tick or two, between the samples.
local function KeepMoveType (case, now)
	local movetype = ply:GetMoveType ()
	if movetype == case.movetype then return end
	case.movetype = movetype
	case.changes = case.changes or {}
	case.changes [#case.changes + 1] = string.format ("%.2f:%d", now - case.began, movetype)
end

local function StepWalk (case, now)
	KeepSample (case, now)
	KeepMoveType (case, now)
	local outcome = Engine.PathOutcome (ply)
	if outcome and not case.outcome then case.outcome, case.outcomeAt = outcome, now - case.began end
	local status = inputController:WalkStatus (ply)
	local why = status ~= inputController.MOVING and "status" or now - case.began > WALK_LIMIT and "timeout"
		or case.cutOnLadder and ply:GetMoveType () == MOVETYPE_LADDER and "cut" or nil
	if not why then return end
	case.ended = now
	ReportWalk (case, now, why)
end

local function EndCase (case)
	if case.teardown then case.teardown () end
	local before = ply:GetMoveType ()
	inputController:StopFollowing (ply)
	Say ("let go", case.label, "movetype", before, "->", ply:GetMoveType ())
end

-------------------------------------------------------------------------------
-- The run

local StartCases, StartSprintSweep

local function StepCases ()
	local now = CurTime ()
	local case = cases [current]
	if not case then return end
	if not case.placed then
		if case.from and now < case.from then return end
		if case.keep then
			-- on from where the case before left it, no new life: put at its start, if it has one, as it
			-- stands (crouched, if it was)
			case.movetypeLeft = ply:GetMoveType ()
			if case.start then
				ply:SetPos (case.start)
				ply:SetVelocity (-ply:GetVelocity ())
				case.placed = now
			else
				case.start = ply:GetPos ()
				case.placed = now - SETTLE
			end
			return
		end
		-- a new life for each case: a case's end (stuck on a ladder) is no later case's start
		ply:Spawn ()
		-- a new life keeps a ladder's move type: put back to a walk, and said so
		case.movetypeLeft = ply:GetMoveType ()
		ply:SetMoveType (MOVETYPE_WALK)
		ply:SetPos (case.start + Vector (0, 0, 8))
		ply:SetVelocity (-ply:GetVelocity ())
		case.placed = now
		return
	end
	if not case.began then
		if now - case.placed >= SETTLE then StartWalk (case, now) end
		return
	end
	if not case.ended then
		StepWalk (case, now)
		return
	end
	EndCase (case)
	current = current + 1
	if cases [current] then
		cases [current].from = now + GAP
		return
	end
	hook.Remove ("Think", "nextsoldier/smoke/scripted-moves")
	if swept then
		Say ("done")
		return
	end
	-- the mesh as the map has it for every case before; NavGen+'s links only for the sprint jumps
	swept = true
	StartSprintSweep ()
end

function StartCases ()
	hook.Add ("Think", "nextsoldier/smoke/scripted-moves", function ()
		local ok, err = pcall (StepCases)
		if not ok then
			Say ("FAIL", "step", tostring (err))
			hook.Remove ("Think", "nextsoldier/smoke/scripted-moves")
		end
	end)
end

-- The sprint jumps laid, then their cases appended and walked: NavGen+ sweeps a batch a tick,
-- seams first.
function StartSprintSweep ()
	LoadNavGenPlus ()
	local Links = navgenplus.mesh.links
	Links.Bridge ()
	local began = CurTime ()
	timer.Create ("ns_scripted_moves_sweep", 0.5, 0, function ()
		if timer.Exists (Links.GAP_TIMER) or timer.Exists (Links.SPRINT_TIMER) then return end
		timer.Remove ("ns_scripted_moves_sweep")
		Say ("sweep", "took", string.format ("%.1fs", CurTime () - began))
		local ok, err = pcall (AddSprintCases)
		if not ok then Say ("FAIL", "sprints", tostring (err)) end
		AddLadderCasesLast ()
		if not cases [current] then
			Say ("done")
			return
		end
		cases [current].from = CurTime () + GAP
		StartCases ()
	end)
end

local function StartRun ()
	Say ("refused", tostring (Player.Refused ()), "map", game.GetMap (), "areas", navmesh.GetNavAreaCount ())
	local why
	ply, why = player.CreateNextBot2 ("ns_moves")
	if not IsValid (ply) then
		Say ("FAIL", "no bot player", tostring (why))
		return
	end
	inputController = Player.InputController (ply)
	timer.Simple (1, function ()
		measures = inputController:GetBodyMeasures (ply)
		Say ("measures", "step", measures.stepHeight, "jump", measures.maxJumpHeight, "drop", measures.deathDropHeight,
			"hull", measures.hullWidth, measures.standHeight, "run", inputController.LocomotionDefaults.RunSpeed)
		AddLadderCasesLast = AddLadderCases ()
		AddLedgeCases ()
		AddObstacleCases ()
		AddPoolCase ()
		current = 1
		if cases [current] then
			StartCases ()
			return
		end
		-- none of these asked for: on to the sprint jumps and the ladders
		swept = true
		StartSprintSweep ()
	end)
end

hook.Add ("InitPostEntity", "nextsoldier/smoke/scripted-moves", function () timer.Simple (3, function ()
	local ok, err = pcall (StartRun)
	if not ok then Say ("FAIL", "run", tostring (err)) end
end) end)
