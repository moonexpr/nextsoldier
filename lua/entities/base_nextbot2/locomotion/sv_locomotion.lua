-- Locomotion (ILocomotion): the path followed, priced by the class, and the
-- climbs (moves along a curve carried out over ticks: ledges, gaps, ladders, sv_jumps) that move it
-- while its path waits. Its state is self.state.loco, the native implementation
-- of nextbot2.components' locomotion interface (Loco.NATIVE): the bot asks it
-- through the ENT methods below, and it asks the bot (never its vision or body).
--
-- Three tools move it, each a mode of nextbot2.locomotion.pursuit:
--   ChasePath(target)    a moving target: led, repathed often, approached
--                        straight on once close
--   FollowPath(goal)     a goal that stands, or nearly
--   PrecisePath(goal)    a spot to stand on exactly: through a doorway, a
--                        small gap, a window, over complex geometry

local Ladder = include("sv_ladder.lua")
local Model = include("sv_model.lua")
local Motion = include("sv_motion.lua")
local MotionEngine = include("sv_motion_engine.lua")
local Host = nextbot2.host
local RouteRecord = nextbot2.debug.route_record
local Cooldowns = timer.cooldowns
local Components = nextbot2.components

local CHASE, FOLLOW, PRECISE = Path.Mode("chase"), Path.Mode("follow"), Path.Mode("precise")
-- A path's segment types (Path:GetAllSegments) climbed or jumped (sv_jumps).
local CLIMB_UP, JUMP_OVER_GAP = 2, 3
-- A chased target's lead point is kept only on the nav mesh this near it;
-- else the target itself is chased.
local LEAD_ON_MESH = 64
-- What it waits out, each a cooldown on the server's clock (timer.cooldowns):
--   fail    no path computed again for its goal, the last having found no way
--           to it (Path.FailWait)
--   still   it stands still, its path waiting (HoldStill: a taunt played whole)
--   impact  slowed, recovering from a hard landing (HardLanding)
local FAIL, STILL, IMPACT = "fail", "still", "impact"
local CLOCK = { Now = function() return CurTime() end }
-- A point looked at along a path, at eye height.
local LOOK_HEIGHT = Vector(0, 0, 64)
-- It steps and jumps as its host says: a stair step, and as high as a crouch
-- jump reaches (it does not tuck its legs).
local STEP_HEIGHT, JUMP_HEIGHT = Host.current:Movement()
-- How fast it gets up to speed and stops, and turns (degrees a second).
local ACCELERATION, DECELERATION, MAX_YAW_RATE = 1000, 1000, 250
-- A player's gravity, read as each bot is made.
local SV_GRAVITY = GetConVar("sv_gravity")

local Loco = {}
Loco.__index = Loco

-- Its engine locomotion set from its profile (LocomotionDefaults) and its
-- host, once, whatever implements its locomotion: the engine moves it either way.
function Loco.Configure(bot)
	local profile, loco = bot.LocomotionDefaults, bot.loco
	loco:SetStepHeight(STEP_HEIGHT)
	loco:SetJumpHeight(JUMP_HEIGHT)
	loco:SetDeathDropHeight(profile.DeathDropHeight)
	-- it falls as a player falls (the engine's NextBots fall at 1000)
	loco:SetGravity(SV_GRAVITY:GetFloat())
	loco:SetDesiredSpeed(profile.WalkSpeed)
	loco:SetAcceleration(ACCELERATION)
	loco:SetDeceleration(DECELERATION)
	loco:SetMaxYawRate(MAX_YAW_RATE)
end

-- A life's locomotion state (Reset begins it again).
function Loco.New(bot)
	local loco = setmetatable({
		bot = bot,
		-- the path it follows (a GMod PathFollower), the goal it was made
		-- for, and its pursuit mode
		path = nil,
		goal = nil,
		mode = nil,
		-- its own scale on its paths' age limit, so a wave does not repath together
		ageScale = Path.AgeScale(bot:EntIndex()),
		-- what it does each tick (sv_motion): the climb under way, the target it approaches
		-- straight on (Chase), when its intention last asked it to move and when its path was
		-- last followed
		motion = Motion.New(function(from, to)
			if bot.DebugTraced then bot:DebugStep("locomotion", "state", from .. " -> " .. to) end
		end),
		-- what it waits out (FAIL, STILL, IMPACT)
		cooldowns = Cooldowns.New(CLOCK),
		-- when it last stuck against what its mesh does not know, or nil: it looks ahead for a
		-- way over for a while after (sv_model's LooksAhead)
		stuckAt = nil,
		-- where it stood when its headway along its path was last counted from (sv_model's
		-- Progress): a stall sets stuckAt long before GMod's IsStuck
		progress = nil,
	}, Loco)
	-- the engine its motion moves it through (sv_motion_engine), checked against its port
	loco.engine = Motion.ENGINE:Check(MotionEngine.New(bot, loco))
	return loco
end

-- Each tick (TF2's ILocomotion::Update), as sv_motion decides: a climb under way, else the
-- target it approaches straight on or the path its intention follows; an enemy in sight is
-- faced, the path walked sideways or backing (BodyMoveXY), as a player fights: the path's own
-- turn comes first.
function Loco:Update(now)
	-- a vault's push across, once it has risen past the top (sv_jumps' VaultPush)
	self.bot:VaultPush()
	self.motion.path = self.path
	Motion.Tick(self.motion, self.engine, now)
end

-- The native locomotion, as nextbot2.components.Parts takes it: a life's state for its bot
-- (made again each life), which needs a body, since its paths are priced for a hull that
-- crouches where the mesh says (Host's PathClearance) and a ladder into a crouch area crouches it.
Loco.NATIVE = {
	make = Loco.New,
	needs = { Components.BODY },
}

-- The climb under way (Begin), or nil: what its body plays for it; whether one may begin
-- (always, here); one begun, which nothing else moves until it ends; the climb under way
-- dropped where it is, unfinished (its death).
function Loco:Climb() return self.motion.climb end
function Loco:CanClimb() return true end
function Loco:Begin(climb) self.motion.climb = climb end
function Loco:EndClimb() self.motion.climb = nil end

-- The path it follows, or nil.
function Loco:Path() return self.path end

-- Its intention's three ways to move, and a path planned only (Move and Plan in a pursuit
-- mode, for the interface's verbs).
function Loco:Follow(goal, tolerance, now) return self:Move(FOLLOW, goal, tolerance, now) end
function Loco:Precise(goal, now) return self:Move(PRECISE, goal, nil, now) end
function Loco:PlanFollow(goal, tolerance, now) return self:Plan(FOLLOW, goal, tolerance, now) end

-- Its pace: its engine locomotion's speed, a gait this fast held down while it recovers from
-- a hard landing (Recovering).
function Loco:Pace(gait, now) self.bot.loco:SetDesiredSpeed(self:Recovering(gait, now)) end

-- It hit the ground hard: slowed while it recovers.
function Loco:Land(now) self.cooldowns:Start(IMPACT, Model.IMPACT_RECOVERY) end

-- It stands still for seconds, its path waiting (a taunt played whole).
function Loco:Hold(seconds, now) self.cooldowns:Extend(STILL, seconds) end

-- What a path asks of its walker beyond walking it, found once a path (its segments read once,
-- not each tick): `ladder`, a ladder climbed; `climb`, a ledge climbed or a gap jumped; `sprint`,
-- a sprint jump the mesh lays. A path computed again is a path anew (its age).
function Loco:Traits(path)
	local traits, born = self.traits, CurTime() - path:GetAge()
	if traits and traits.path == path and math.abs(traits.born - born) < 0.001 then return traits end
	traits = { path = path, born = born, ladder = false, climb = false, sprint = false, beside = false }
	local bot = self.bot
	local sprints, prior = navmesh.GetSprintLinks(), nil
	local climbed = false
	for _, segment in ipairs(path:GetAllSegments() or {}) do
		if IsValid(segment.ladder) then traits.ladder = true end
		if segment.type == CLIMB_UP or segment.type == JUMP_OVER_GAP then traits.climb = true end
		-- a climb's segment names the area climbed from; the one after it, the top
		if climbed and bot:GoesRound(segment.area) then traits.beside = true end
		climbed = segment.type == CLIMB_UP
		local area = segment.area
		if IsValid(area) then
			local laid = prior and sprints[prior:GetID()]
			if laid and laid[area:GetID()] then traits.sprint = true end
			prior = area
		end
	end
	self.traits = traits
	return traits
end

-- Its path planned again, from where a climb has set it or it stuck.
function Loco:Repath()
	local path = self.path
	if path and path:IsValid() then path:Invalidate() end
	-- from where it now stands, a goal it failed may be reached
	self.cooldowns:Clear(FAIL)
	self.bot:DebugStep("locomotion", "repath")
end

-- The most links one search prices (Path.SEARCH_LINKS): nextbot2_path_links.
local PATH_LINKS = CreateConVar("nextbot2_path_links", tostring(Path.SEARCH_LINKS), FCVAR_ARCHIVE,
	"The most links one NextBot2 path search prices before it gives up (0: no limit)", 0)

-- How far from its goal the engine looks for the goal's area (Path::Compute's GetNearestNavArea),
-- for a search that did not reach it.
local GOAL_AREA_REACH = 200

-- A search recorded for nb2_routes (bot.RouteRecorder, nextbot2.debug.route_record): each
-- price its generator answers with the areas it read, then the path's areas, handed to the
-- recorder. Wrap(cost) -> the generator recording; Finish(path, found).
local function RouteRecording(bot, goal)
	local search = RouteRecord.NewSearch({
		t = CurTime(),
		bot = { index = bot:EntIndex(), class = bot:GetClass() },
		strategy = bot:GetClass() .. ":GetPathGenerator()",
		start = 0,
		goal = 0,
		goalPos = { x = goal.x, y = goal.y, z = goal.z },
	})
	-- An area as the search read it; priced from, its neighbours in the search's order too.
	local function Describe(area, priced)
		local known = search.areas[area:GetID()]
		if known and (known.neighbors or not priced) then return end
		local ids
		if priced then
			ids = {}
			for i, neighbor in ipairs(area:GetSearchNeighbors()) do
				ids[i] = neighbor:GetID()
				RouteRecord.Area(search, ids[i], neighbor:GetCenter(), neighbor:IsBlocked())
			end
		end
		RouteRecord.Area(search, area:GetID(), area:GetCenter(), area:IsBlocked(), ids)
	end
	local recording = {}
	function recording.Wrap(cost)
		return function(area, fromArea, ladder, elevator, length)
			local answer = cost(area, fromArea, ladder, elevator, length)
			if IsValid(fromArea) then
				Describe(fromArea, true)
				Describe(area, false)
				RouteRecord.Price(search, area:GetID(), fromArea:GetID(), fromArea:GetCostSoFar(), answer)
			end
			return answer
		end
	end
	function recording.Finish(path, found)
		local ids, first = {}, nil
		for _, segment in ipairs(path:GetAllSegments() or {}) do
			if IsValid(segment.area) then
				first = first or segment.area
				ids[#ids + 1] = segment.area:GetID()
			end
		end
		-- no start area: the engine searched nothing
		if not first then return end
		Describe(first, false)
		RouteRecord.Finish(search, found == true, ids)
		local route = search.result.route
		search.start = route[1]
		local goalArea = not found and navmesh.GetNearestNavArea(goal, true, GOAL_AREA_REACH, true)
		search.goal = found and route[#route] or IsValid(goalArea) and goalArea:GetID() or 0
		bot.RouteRecorder(search)
	end
	return recording
end

-- The path computed, and when a debugger watches (DebugPathWatch), its
-- report raised as OnPathComputed: the route, its cost, and how long it took.
-- Under the props' parts (PathParts) the finished route is checked and searched again
-- (Model.Checked), and a route the check still breaks is no path.
local function ComputePath(bot, path, goal)
	-- its cost bounded (Path.SearchBound): a route already dearer than the bound is no
	-- route, so a search for a goal it cannot reach stops there rather than draining the mesh
	local bound = Path.SearchBound(bot:GetPos():Distance(goal))
	-- and its links counted (nextbot2_path_links): past them each is refused, and the path is
	-- made to the area nearest its goal the search reached, as for a goal it cannot reach
	local links = PATH_LINKS:GetInt()
	links = links > 0 and links or nil
	local watch = bot.DebugPathWatch
	local parted = bot:PathParts(goal)
	-- priced by the engine's own search with no Lua a link (engine.ComputePath), where its cost
	-- needs none, no debugger records each link's cost, nor nb2_routes the search, and no parts
	-- are told (their rule reads each area's parent, which the engine's search hands no Lua)
	local engine = nextbot2.engine
	local recorded = bot.RouteRecorder ~= nil
	local spec = engine.ComputePath and not parted and not (watch and watch.costs) and not recorded
		and bot:NativePathSpec(bound, links)
	local recorder = watch and watch.costs and not spec and Host.current:PathDebug().NewCostRecorder() or nil
	-- one search: its generator made afresh (its links counted from the start)
	local function Once()
		if spec then return engine.ComputePath(path, bot, goal, spec) end
		local generator = bot:GetPathGenerator(nil, bound, links, parted)
		local recording = recorded and RouteRecording(bot, goal) or nil
		if recording then generator = recording.Wrap(generator) end
		if recorder then
			local cost = generator
			generator = function(area, fromArea, ...)
				local result = cost(area, fromArea, ...)
				recorder:Record(area:GetID(), IsValid(fromArea) and fromArea:GetID() or nil, result)
				return result
			end
		end
		local found = path:Compute(bot, goal, generator)
		if recording then recording.Finish(path, found) end
		return found
	end
	local function Compute()
		if not parted then return Once() end
		local found, _, broken = Model.Checked(parted, Once, function()
			return Model.PartsRoute(path:GetAllSegments() or {})
		end)
		if broken then path:Invalidate() end
		return found
	end
	if not watch then return Compute() end

	local Debug = Host.current:PathDebug()
	local start = bot:GetPos()
	local began = SysTime()
	local found = Compute()
	local segments, points, areaIds, lastArea = path:GetAllSegments() or {}, {}, {}, nil
	for i, segment in ipairs(segments) do
		points[i] = {
			pos = segment.pos,
			move = Debug.MoveOfSegment(segment.type),
		}
		if IsValid(segment.area) then
			lastArea = segment.area
			areaIds[#areaIds + 1] = lastArea:GetID()
		end
	end
	hook.Run("OnPathComputed", bot, Debug.NewPathReport({
		source = Debug.SOURCE_ENGINE,
		strategy = spec and bot:GetClass() .. ":engine.ComputePath" or bot:GetClass() .. ":GetPathGenerator()",
		start = start,
		goal = goal,
		found = found,
		points = points,
		areaIds = areaIds,
		totalCost = IsValid(lastArea) and lastArea:GetCostSoFar() or nil,
		microseconds = (SysTime() - began) * 1e6,
		nodesExpanded = recorder and recorder:Expanded() or nil,
		explored = recorder and recorder:Explored() or nil,
		computedAt = CurTime(),
	}))
	return found
end

-- The path searches every bot's ticks share (Path's budget): nextbot2_path_budget_ms a tick.
local PATH_BUDGET = CreateConVar("nextbot2_path_budget_ms", tostring(Path.PATH_BUDGET * 1000), FCVAR_ARCHIVE,
	"What NextBot2 bots' path searches may spend together in one tick, in ms; the rest wait a tick (0: no limit)",
	0, 1000)
local budget = Path.NewBudget()
-- What a bot with no path yet is given while its search waits its turn: never computed, so never
-- valid.
local waiting

-- Its path to goal in a pursuit mode, planned again as the mode says
-- (Path.Decide): kept while young or failing, retuned for the same goal
-- by another mode, else computed. Whether it was made afresh (none, another
-- mode's, or for a goal moved away), and whether it was planned now: planned
-- only, not followed. tolerance, when given, overrides the mode's. A path
-- that finds no way holds its goal a while (Path.FailWait): the path
-- given back stays invalid until then. A search the tick's budget refuses waits a tick: the path
-- it has is given back (or one never valid), and the fourth result says it waits.
function Loco:Plan(mode, goal, tolerance, now)
	local path, bot = self.path, self.bot
	local valid = path and path:IsValid() or false
	local distance = bot:GetPos():Distance(goal)
	local moved = self.goal and self.goal:Distance(goal) or math.huge
	local decision = Path.Decide(mode, {
		valid = valid,
		mode = self.mode,
		moved = moved,
		distance = distance,
		age = valid and path:GetAge() or math.huge,
		failing = self.cooldowns:Active(FAIL),
		ageScale = self.ageScale,
	})
	if decision == "keep" then return path, false, false end
	if decision == "retune" then
		Path.Calibrate(path, mode, tolerance)
		self.mode = mode
		return path, false, false
	end
	budget.seconds = PATH_BUDGET:GetFloat() / 1000
	local tick = engine.TickCount()
	if not budget:Allows(tick) then
		if not path then
			waiting = waiting or Path("Follow")
			path = waiting
		end
		return path, false, false, true
	end
	local afresh = not valid or mode ~= self.mode or Path.Away(mode, moved, distance)
	path = Path(mode.name, tolerance)
	-- a goal off the mesh is not searched: it fails at once, and waits as any failure
	local began = SysTime()
	local found = IsValid(navmesh.GetNearestNavArea(goal, false, Path.GOAL_SNAP)) and ComputePath(bot, path, goal)
	local spent = SysTime() - began
	budget:Spend(tick, spent)
	if bot.DebugTraced then
		bot:DebugStep("locomotion", "path", string.format("%s in %s, %d points, %.1f ms", found and "found" or "none",
			mode.name, found and #(path:GetAllSegments() or {}) or 0, spent * 1000))
	end
	bot:SpendBattery("RepathCost")
	self.path, self.goal, self.mode = path, goal, mode
	if found then
		self.cooldowns:Clear(FAIL)
	else
		self.cooldowns:Start(FAIL, Path.FailWait(distance))
	end
	return path, afresh, true
end

-- Moves along a path to goal (a point, or an entity where it stands) in a
-- pursuit mode: "unreachable" (no path), "reached", "obstacle" (stuck
-- against something on its way) or "moving". A path made afresh, in a mode
-- that looks ahead, has it look along its new way a while (its attention's
-- "path" request).
function Loco:Move(mode, goal, tolerance, now)
	local bot = self.bot
	local motion = self.motion
	-- what asks may be the engine's action, updated whatever the body is doing
	if motion.climb then return "moving" end
	motion.approach = nil
	if isentity(goal) then goal = goal:GetPos() end
	-- by way of its must_pass annotations first: their legs reached are no arrival
	local final = goal
	goal = self:Leg(final)
	-- already there: no path is planned to where it stands (a search to its own area may find
	-- none, and a failed one is held), so it would answer "moving" for good
	if self:Arrived(goal, tolerance or mode.tolerance) then return "reached" end
	local path, afresh, planned, waits = self:Plan(mode, goal, tolerance, now)
	-- none found, now or by one held while its goal waits out its failure; none yet while its
	-- search waits its turn, so it holds a tick
	if not (path and path:IsValid()) then return waits and "moving" or "unreachable" end
	if planned and afresh and mode.looksAhead then
		bot:AttendAs("path", path:GetPositionOnPath(mode.lookahead) + LOOK_HEIGHT)
	end
	local traits = self:Traits(path)
	if traits.beside and bot:PassBesidePathGoal(path) then return "moving" end
	if traits.sprint and bot:SprintPathGoal(path) or traits.climb and bot:ClimbPathGoal(path) then
		return "moving"
	end
	-- a taunt is played standing still (HoldStill)
	if self.cooldowns:Active(STILL) then return "moving" end
	motion.followedAt = now
	if traits.ladder and bot:ClimbPathLadder(path) then return "moving" end
	-- stuck a moment ago against what its mesh does not know: a way over it, looked for ahead
	if Model.LooksAhead(bot.LocomotionDefaults.ClimbLedges, self.stuckAt, now) and bot:Vault() then
		self.stuckAt = nil
		return "moving"
	end
	path:Update(bot)
	-- no headway on its path for a while counts as stuck long before GMod's IsStuck says so
	local stalled
	self.progress, stalled = Model.Progress(self.progress, bot:GetPos(), now, motion.followed)
	if stalled and not Model.LooksAhead(true, self.stuckAt, now) then
		bot:DebugStep("locomotion", "stalled")
		self.stuckAt = now
	end
	motion.followed = now
	if not path:IsValid() then return goal == final and "reached" or "moving" end
	if bot.loco:IsStuck() then
		-- reported once (the class may vault or hop), then cleared, its path
		-- planned again from where it stands: GMod's locomotion stays stuck
		-- until told otherwise, as TF2's ClearStuckStatus
		bot.loco:ClearStuck()
		bot:DebugStep("locomotion", "obstacle")
		self.stuckAt = now
		self:Repath()
		return "obstacle"
	end
	return "moving"
end

-- Where it walks to on its way to goal: its next must_pass annotation's position (sv_model's
-- NextWaypoint over those binding it, each visited once it stands in its radius), else goal.
function Loco:Leg(goal)
	local told = self.bot:Annotations()
	local must = told and told.must
	if not must or #must == 0 then return goal end
	self.visited = self.visited or setmetatable({}, { __mode = "k" })
	local note = Model.NextWaypoint(must, self.visited, self.bot:GetPos(), goal)
	return note and note.pos or goal
end

-- Whether its hull passes from `from` to `at` with nothing but the target in
-- the way, from step height up: a slope or a stair under it is no wall.
local function Clear(bot, from, at, target)
	local mins, maxs = bot:GetCollisionBounds()
	return not bot:_TraceHull(at - from, {
		start = from,
		mins = Vector(mins.x, mins.y, bot.loco:GetStepHeight()),
		maxs = maxs,
		filter = { bot, target },
	}).Hit
end

-- Chases a moving target, as TF2's ChasePath: close on level ground with
-- nothing between them, straight at it; else along a path to where it is
-- going (Path.Lead, kept only on the nav mesh), made again often. What
-- Move answers, or "reached" once within the chase's tolerance.
function Loco:Chase(target, now)
	local bot, motion = self.bot, self.motion
	if motion.climb then return "moving" end
	local from, at = bot:GetPos(), target:GetPos()
	local distance = from:Distance(at)
	if distance <= CHASE.tolerance then return "reached" end
	if Path.Direct(CHASE, distance, at.z - from.z) and Clear(bot, from, at, target) then
		if not self.cooldowns:Active(STILL) then
			motion.approach, motion.followedAt = target, now
		end
		return "moving"
	end
	local lead = Path.Lead(at, target:GetVelocity(), distance, bot.loco:GetDesiredSpeed())
	local goal = Vector(lead.x, lead.y, lead.z)
	if not IsValid(navmesh.GetNearestNavArea(goal, false, LEAD_ON_MESH, false, true)) then goal = at end
	return self:Move(CHASE, goal, nil, now)
end

-------------------------------------------------------------------------------
-- The ENT's locomotion (TF2's ILocomotion, as NextBot's): its three
-- tools, each answering "unreachable", "reached", "obstacle" or "moving".

function ENT:GetPath() return self.state.loco:Path() end
function ENT:PlanPath(goal, tolerance) return self.state.loco:PlanFollow(goal, tolerance, CurTime()) end

-- To a moving target (an entity): led, repathed often, approached straight
-- on once close.
function ENT:ChasePath(target) return self.state.loco:Chase(target, CurTime()) end

-- To a goal that stands, or nearly (a point, or an entity where it stands).
function ENT:FollowPath(goal, tolerance) return self.state.loco:Follow(goal, tolerance, CurTime()) end

-- To a spot to stand on exactly (a point): through a doorway, a small gap,
-- a window, over complex geometry; within a few units, cutting no corners.
function ENT:PrecisePath(goal) return self.state.loco:Precise(goal, CurTime()) end

-- A climb (TF2's ClimbUpToLedge, JumpAcrossGap: a locomotion process
-- carried out over ticks, no coroutine): { duration, curve (a math.curve) or
-- at(t) -> position, done(), act and rate (what its body plays, or its usual
-- animation), jumps (it plays its jump) }, its momentum stopped each step
-- (sv_motion's climbing); nothing else moves it, and its intention waits,
-- until it ends. Refused where its locomotion cannot climb (CanClimb: a stand-in's).
function ENT:StartClimb(motion)
	local done = motion.done
	self.state.loco:Begin({
		duration = motion.duration,
		-- its curve made once, not each step
		curve = Motion.ClimbCurve(motion),
		-- made with no violence about it (unseen, unhurt, fighting no one): clever, rewarded
		done = function()
			if self:Violence(CurTime()) == 0 then self:RewardBattery("ManeuverReward") end
			if done then done() end
		end,
		act = motion.act,
		rate = motion.rate,
		jumps = motion.jumps,
		began = CurTime(),
	})
	self:SpendBattery("ClimbCost")
end

-- The climb under way ({ act, rate, jumps, began, ... }), or nil; whether it is in one;
-- whether one may begin (not where its locomotion cannot climb: a stand-in's).
function ENT:CurrentClimb() return self.state.loco:Climb() end
function ENT:IsClimbing() return self.state.loco:Climb() ~= nil end
function ENT:CanClimb() return self.state.loco:CanClimb() end

-- Its path planned again, from where a climb has set it or it stuck.
function ENT:Repath() self.state.loco:Repath() end

-- Its pace this update (its root's: sv_main), as its locomotion has it.
function ENT:Pace(gait) self.state.loco:Pace(gait, CurTime()) end

-- Whether it has come to goal, within `within` of it (its locomotion's Arrived).
function ENT:ArrivedAt(goal, within) return self.state.loco:Arrived(goal, within) end

-- The pace it moves at now in a gait this fast: held down while it recovers from a hard
-- landing (sv_model's Recovering).
function Loco:Recovering(gait, now) return Model.Recovering(gait, now, self.cooldowns:Until(IMPACT)) end

-- Whether it has come to goal: within `within` of it across the ground, its hull's height
-- the most the goal may lie under its feet (sv_model's Arrived).
function Loco:Arrived(goal, within)
	local bot = self.bot
	local mins, maxs = bot:GetCollisionBounds()
	return Model.Arrived(bot:GetPos(), goal, within, maxs.z - mins.z)
end

-- It hit the ground hard: slowed while it recovers.
function ENT:HardLanding()
	self.state.loco:Land(CurTime())
	self:DebugStep("locomotion", "landed hard")
end

-- It stands still for seconds, its path waiting (a taunt played whole).
function ENT:HoldStill(seconds) self.state.loco:Hold(seconds, CurTime()) end

-- The ladder move its path comes to next: the goal it walks to, or the one
-- after, reached before the engine's follower would take hold of the ladder.
local function NextLadderMove(path)
	local goal = path:GetCurrentGoal()
	if not goal then return nil end
	if IsValid(goal.ladder) then return goal end
	local after = path:NextSegment(goal)
	return after and IsValid(after.ladder) and after or nil
end

-- A climb of the ladder its path has brought it to (sv_ladder, and the ladder's own
-- geometry: the navmesh extension's GetClimbPoints, GetLandingNear), onto
-- the area the move enters, crouched if that area asks it; its path planned
-- again from there: whether it began one. Facing the ladder all the way.
function ENT:ClimbPathLadder(path)
	local move = NextLadderMove(path)
	if not move then return false end
	local mins, maxs = self:GetCollisionBounds()
	if not Ladder.CanMount(self:GetPos(), move.pos, maxs.z - mins.z) then return false end
	local ladder, area = move.ladder, move.area
	local down, halfWidth = move.type == Ladder.DOWN, math.max(maxs.x, maxs.y)
	local landing = area:GetLandingNear(down and ladder:GetBottom() or ladder:GetTop(), halfWidth)
	local climb, duration = Ladder.Climb(ladder:GetClimbPoints(self:GetPos(), halfWidth, landing, down, Ladder.LIP))
	local act, rate = self.state.body:LadderAnimation(down)
	self:DebugStep("locomotion", "ladder", down and "down" or "up")
	self:SetAngles(Angle(0, (-ladder:GetNormal()):Angle().y, 0))
	self:StartClimb({
		duration = duration,
		curve = climb,
		act = act,
		rate = rate,
		done = function()
			self:SetCrouching(area:HasAttributes(NAV_MESH_CROUCH))
			self:Repath()
		end,
	})
	return true
end

function ENT:FaceTowards(target)
	if isentity(target) then target = target:GetPos() end
	self.loco:FaceTowards(target)
end

function ENT:IsMoving() return self.loco:GetVelocity():Length2DSqr() > 1 end
function ENT:Jump() self.loco:Jump() end
function ENT:GetStepHeight() return self.loco:GetStepHeight() end
function ENT:GetDeathDropHeight() return self.loco:GetDeathDropHeight() end
function ENT:IsOnGround() return self.loco:IsOnGround() end

-- What a class adds to each link of its path, or below 0 to refuse it (DrGBase's contract;
-- ladder, a third argument, when it climbs one): nothing by default, and a class that keeps
-- the default is priced with no call to it.
function ENT:OnComputePath(from, to, ladder) return nil end
local DEFAULT_ON_COMPUTE_PATH = ENT.OnComputePath

-- Its path's cost, as data: the spec nextbot2.locomotion.path_cost.New takes, and the
-- Lua twin below reads. Its hull's clearance (each destination and opening traced once a
-- hull, the verdict kept); the mode's strategy (cost), else the base rule: the length of each
-- link or the ladder it climbs, plus OnComputePath, a link rising past its jump or falling
-- past its death drop refused (the mesh links a slope up to a deck no body climbs), and a
-- sprint jump the mesh lays refused to a bot that cannot make it; the search's bound, on
-- its cost and on the links it prices (nil: none); and the props' parts told it, as a compute
-- takes them (parted: PathParts, nil: none), gating every move whatever prices it.
function ENT:PathCostSpec(cost, bound, links, parted)
	local sprintJumps = self.LocomotionDefaults.SprintJumps
	return {
		parts = parted and parted.parts,
		start = parted and parted.start,
		from = parted and parted.from,
		goal = parted and parted.goal,
		to = parted and parted.to,
		refused = parted and parted.refused,
		bound = bound,
		links = links,
		clearance = Host.current:PathClearance(self),
		cost = cost,
		jumpHeight = self.loco:GetJumpHeight(),
		deathDropHeight = self.loco:GetDeathDropHeight(),
		sprints = navmesh.GetSprintLinks(),
		sprintJump = sprintJumps and function(fromId, toId) return self:SprintJumpOf(fromId, toId) ~= nil end or nil,
		sprintTold = sprintJumps and self:SprintTold() or nil,
		-- the small tops it goes round, not over (PassBeside)
		passBeside = self:BesideTops(),
		extra = self.OnComputePath ~= DEFAULT_ON_COMPUTE_PATH
			and function(from, to, ladder) return self:OnComputePath(from, to, ladder) end or nil,
		-- the base rule's alone: a mode's strategy prices its own steps
		annotations = not cost and self:PricedAnnotations() or nil,
	}
end

-- What the annotations binding it say (info_annotator's For: closed, factors, must), or nil
-- where none binds it or there is no annotator.
function ENT:Annotations()
	local Annotator = nextbot2.world.Annotator
	if not Annotator then return nil end
	local told = Annotator():BriefBot(self)
	if next(told.closed) == nil and next(told.factors) == nil and #told.must == 0 and told.parts == nil then
		return nil
	end
	return told
end

-- The props' parts told it (its annotations': docs/navgenplus-obstacles-plan.md §3) as a
-- compute to goal takes them (nextbot2.world.annotations' Parted), or nil where none are told:
-- its start's area the engine's (its last known), its goal's the engine's (the nearest within
-- GOAL_AREA_REACH, as Path::Compute finds it).
function ENT:PathParts(goal)
	local told = self:Annotations()
	if not told or told.parts == nil then return nil end
	local start = self:GetLastKnownArea()
	local goalArea = navmesh.GetNearestNavArea(goal, true, GOAL_AREA_REACH, true)
	return nextbot2.world.annotations.Parted(told, IsValid(start) and start:GetID() or nil, self:GetPos(),
		IsValid(goalArea) and goalArea:GetID() or nil, goal)
end

-- Its annotations as its path's cost reads them (closed, factors), or nil where none prices.
function ENT:PricedAnnotations()
	local told = self:Annotations()
	if not told or (next(told.closed) == nil and next(told.factors) == nil) then return nil end
	return told
end

-- Its path's cost as a spec the engine's own search prices with no Lua a link
-- (engine.ComputePath), or nil where pricing it calls Lua a link: a class that adds to a link
-- (OnComputePath), or a mode's strategy (the AI war's, WS.WarSoldier's own NativePathSpec).
function ENT:NativePathSpec(bound, links)
	local spec = self:PathCostSpec(nil, bound, links)
	if spec.extra then return nil end
	return spec
end

-- The cost its path search takes (Path:Compute's generator): cost, the mode's strategy (nil:
-- the base rule), within bound and links (nil: none). The Lua twin, unless the class asks for the native
-- (ENT.NativePathCost) and the binary reads the engine's areas directly
-- (nextbot2.locomotion.path_cost.Direct). Live, the two price a full-mesh search alike
-- (2.0 against 2.1 ms warm, the same routes), the native's first runs slower, and what a link
-- still costs is the Lua each calls (the class's OnComputePath, a ladder's IsValid): so the
-- twin stays the default until the native beats it.
ENT.NativePathCost = false

function ENT:GetPathGenerator(cost, bound, links, parted)
	local spec = self:PathCostSpec(cost, bound, links, parted)
	local native = nextbot2.locomotion.path_cost
	if self.NativePathCost and native and native.Direct then return native.New(spec) end
	return Model.PricedInLua(spec)
end

return Loco
