-- Locomotion (ILocomotion): the path followed, priced by the class, and the
-- scrambles (climbs and jumps carried out over ticks: sv_jumps) that move it
-- while its path waits. Its state is self.state.loco, the native implementation
-- of nextsoldier.components' locomotion interface (Loco.NATIVE): the bot asks it
-- through the ENT methods below, and it asks the bot (never its vision or body).
--
-- Three tools move it, each a mode of nextsoldier.locomotion.pursuit:
--   ChasePath(target)    a moving target: led, repathed often, approached
--                        straight on once close
--   FollowPath(goal)     a goal that stands, or nearly
--   PrecisePath(goal)    a spot to stand on exactly: through a doorway, a
--                        small gap, a window, over complex geometry

local Ladder = nextsoldier.locomotion.ladder
local Pursuit = nextsoldier.locomotion.pursuit
local Locomotion = nextsoldier.locomotion
local NavGaps = nextsoldier.world.nav_gaps
local Host = nextsoldier.host
local Components = nextsoldier.components

local CHASE, FOLLOW, PRECISE = Pursuit.Mode("chase"), Pursuit.Mode("follow"), Pursuit.Mode("precise")
-- A path's segment types (Path:GetAllSegments) climbed or jumped (sv_jumps).
local CLIMB_UP, JUMP_OVER_GAP = 2, 3
-- A chased target's lead point is kept only on the nav mesh this near it;
-- else the target itself is chased.
local LEAD_ON_MESH = 64
-- A path is followed, or a target approached, every tick while its
-- intention asked for it this recently: its intention runs at the engine's
-- NextBot rate, slower with many bots, its locomotion every tick, as TF2's
-- does.
local FOLLOW_HOLD = 0.5
-- A point looked at along a path, at eye height.
local LOOK_HEIGHT = Vector(0, 0, 64)
-- What a body plays on a ladder, the first its model has: a player model's
-- climbing loop, an HL2 NPC's climb; TF2's bodies have no climb (TF2 has no
-- ladders), and hang as they do in a jump.
local LADDER_DOWN_ACT = ACT_CLIMB_DOWN
local LADDER_ACTS = { ACT_ZOMBIE_CLIMB_UP, ACT_CLIMB_UP, ACT_MP_JUMP_FLOAT_PRIMARY }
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
	return setmetatable({
		bot = bot,
		-- the path it follows (a GMod PathFollower), the goal it was made
		-- for, and its pursuit mode
		path = nil,
		goal = nil,
		mode = nil,
		-- no path computed again for that goal until then, the last having
		-- found no way to it (Pursuit.FailWait)
		failUntil = 0,
		-- its own scale on its paths' age limit, so a wave does not repath together
		ageScale = Pursuit.AgeScale(bot:EntIndex()),
		-- a chased target approached straight on, off its path (Chase), or nil
		approach = nil,
		-- when its intention last asked it to move (Move, Chase)
		followedAt = 0,
		-- when Move last followed its path (not again that tick), and what its path asks (Traits)
		followed = 0,
		-- it stands still until then (HoldStill: a taunt played whole)
		stillUntil = 0,
		-- slowed until then, recovering from a hard landing (HardLanding)
		impactUntil = 0,
		-- the scramble under way (Scramble), or nil
		scramble = nil,
	}, Loco)
end

-- The native locomotion, as nextsoldier.components.Parts takes it: a life's state for its bot
-- (made again each life), which needs a body, since its paths are priced for a hull that
-- crouches where the mesh says (Host's PathClearance) and a ladder into a crouch area crouches it.
Loco.NATIVE = {
	make = Loco.New,
	needs = { Components.BODY },
}

-- The scramble under way, or nil; whether one may begin (always, here); one begun, which
-- nothing else moves until it ends; none any more (its bot died).
function Loco:Scrambling() return self.scramble end
function Loco:CanScramble() return true end
function Loco:Begin(scramble) self.scramble = scramble end
function Loco:Halt() self.scramble = nil end

-- The path it follows, or nil.
function Loco:Path() return self.path end

-- Its pace: speed, slowed while it recovers from a hard landing (Land).
function Loco:Pace(speed, now)
	self.bot.loco:SetDesiredSpeed(Locomotion.Recovering(speed, now, self.impactUntil))
end

-- It hit the ground hard: slowed while it recovers (nextsoldier.locomotion).
function Loco:Land(now) self.impactUntil = now + Locomotion.IMPACT_RECOVERY end

-- It stands still for seconds from now, its path waiting (a taunt played whole).
function Loco:Hold(seconds, now) self.stillUntil = math.max(self.stillUntil, now + seconds) end

-- Each tick (TF2's ILocomotion::Update): a scramble under way, else the
-- target it approaches straight on or the path its intention follows; an
-- enemy in sight is faced, the path walked sideways or backing
-- (BodyMoveXY), as a player fights: the path's own turn comes first.
function Loco:Update(now)
	if self:ScrambleUpdate(now) then return end
	local bot, path, approach = self.bot, self.path, self.approach
	local asked = now - self.followedAt <= FOLLOW_HOLD
	if asked and approach and IsValid(approach) then
		bot.loco:Approach(approach:GetPos(), 1)
	elseif asked and path and self.followed ~= now and path:IsValid()
		and not (self:Traits(path).ladder and bot:ClimbPathLadder(path)) then
		-- not twice a tick: Move, its intention's, may have followed it already
		path:Update(bot)
	end
	local enemy = bot:GetEnemy()
	if enemy and bot:Sees(enemy) then bot.loco:FaceTowards(enemy:GetPos()) end
end

-- One step of the scramble under way, its momentum stopped; whether one was.
function Loco:ScrambleUpdate(now)
	local scramble = self.scramble
	if not scramble then return false end
	local bot = self.bot
	local t = math.min(1, (now - scramble.began) / scramble.duration)
	bot.loco:SetVelocity(vector_origin)
	bot:SetPos(scramble.at(t))
	if t >= 1 then
		self.scramble = nil
		if scramble.done then scramble.done() end
	end
	return true
end

-- What a path asks of its walker beyond walking it, found once a path (its segments read once,
-- not each tick): `ladder`, a ladder climbed; `climb`, a ledge climbed or a gap jumped; `sprint`,
-- a sprint jump the mesh lays. A path computed again is a path anew (its age).
function Loco:Traits(path)
	local traits, born = self.traits, CurTime() - path:GetAge()
	if traits and traits.path == path and math.abs(traits.born - born) < 0.001 then return traits end
	traits = { path = path, born = born, ladder = false, climb = false, sprint = false }
	local sprints, prior = NavGaps.SprintLinks(), nil
	for _, segment in ipairs(path:GetAllSegments() or {}) do
		if IsValid(segment.ladder) then traits.ladder = true end
		if segment.type == CLIMB_UP or segment.type == JUMP_OVER_GAP then traits.climb = true end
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

-- Its path planned again, from where a scramble has set it or it stuck.
function Loco:Repath()
	local path = self.path
	if path and path:IsValid() then path:Invalidate() end
	-- from where it now stands, a goal it failed may be reached
	self.failUntil = 0
end

-- The most links one search prices (Pursuit.SEARCH_LINKS): nextbot2_path_links.
local PATH_LINKS = CreateConVar("nextbot2_path_links", tostring(Pursuit.SEARCH_LINKS), FCVAR_ARCHIVE,
	"The most links one NextBot2 path search prices before it gives up (0: no limit)", 0)

-- The path computed, and when a debugger watches (DebugPathWatch), its
-- report raised as OnPathComputed: the route, its cost, and how long it took.
local function ComputePath(bot, path, goal)
	-- its cost bounded (Pursuit.SearchBound): a route already dearer than the bound is no
	-- route, so a search for a goal it cannot reach stops there rather than draining the mesh
	local bound = Pursuit.SearchBound(bot:GetPos():Distance(goal))
	-- and its links counted (nextbot2_path_links): past them each is refused, and the path is
	-- made to the area nearest its goal the search reached, as for a goal it cannot reach
	local links = PATH_LINKS:GetInt()
	links = links > 0 and links or nil
	local watch = bot.DebugPathWatch
	-- priced by the engine's own search with no Lua a link (engine.ComputePath), where its cost
	-- needs none and no debugger records each link's cost
	local engine = nextsoldier.engine
	local spec = engine.ComputePath and not (watch and watch.costs) and bot:NativePathSpec(bound, links)
	local generator = not spec and bot:GetPathGenerator(nil, bound, links) or nil
	local function Compute()
		if spec then return engine.ComputePath(path, bot, goal, spec) end
		return path:Compute(bot, goal, generator)
	end
	if not watch then return Compute() end

	local Debug = Host.current:PathDebug()
	local start = bot:GetPos()
	local recorder = watch.costs and generator and Debug.NewCostRecorder() or nil
	if recorder then
		local cost = generator
		generator = function(area, fromArea, ...)
			local result = cost(area, fromArea, ...)
			recorder:Record(area:GetID(), IsValid(fromArea) and fromArea:GetID() or nil, result)
			return result
		end
	end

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
		strategy = spec and bot:GetClass() .. ":engine.ComputePath"
			or generator and bot:GetClass() .. ":GetPathGenerator()" or "engine default",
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

-- The path searches every bot's ticks share (Pursuit's budget): nextbot2_path_budget_ms a tick.
local PATH_BUDGET = CreateConVar("nextbot2_path_budget_ms", tostring(Pursuit.PATH_BUDGET * 1000), FCVAR_ARCHIVE,
	"What NextBot2 bots' path searches may spend together in one tick, in ms; the rest wait a tick (0: no limit)",
	0, 1000)
local budget = Pursuit.NewBudget()
-- What a bot with no path yet is given while its search waits its turn: never computed, so never
-- valid.
local waiting

-- Its path to goal in a pursuit mode, planned again as the mode says
-- (Pursuit.Decide): kept while young or failing, retuned for the same goal
-- by another mode, else computed. Whether it was made afresh (none, another
-- mode's, or for a goal moved away), and whether it was planned now: planned
-- only, not followed. tolerance, when given, overrides the mode's. A path
-- that finds no way holds its goal a while (Pursuit.FailWait): the path
-- given back stays invalid until then. A search the tick's budget refuses waits a tick: the path
-- it has is given back (or one never valid), and the fourth result says it waits.
function Loco:Plan(mode, goal, tolerance, now)
	local path, bot = self.path, self.bot
	local valid = path and path:IsValid() or false
	local distance = bot:GetPos():Distance(goal)
	local moved = self.goal and self.goal:Distance(goal) or math.huge
	local decision = Pursuit.Decide(mode, {
		valid = valid,
		mode = self.mode,
		moved = moved,
		distance = distance,
		age = valid and path:GetAge() or math.huge,
		failing = now < self.failUntil,
		ageScale = self.ageScale,
	})
	if decision == "keep" then return path, false, false end
	if decision == "retune" then
		path:SetMinLookAheadDistance(mode.lookahead)
		path:SetGoalTolerance(tolerance or mode.tolerance)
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
	local afresh = not valid or mode ~= self.mode or Pursuit.Away(mode, moved, distance)
	path = Path("Follow")
	path:SetMinLookAheadDistance(mode.lookahead)
	path:SetGoalTolerance(tolerance or mode.tolerance)
	-- a goal off the mesh is not searched: it fails at once, and waits as any failure
	local began = SysTime()
	local found = IsValid(navmesh.GetNearestNavArea(goal, false, Pursuit.GOAL_SNAP)) and ComputePath(bot, path, goal)
	budget:Spend(tick, SysTime() - began)
	bot:SpendBattery("RepathCost")
	self.path, self.goal, self.mode = path, goal, mode
	self.failUntil = found and 0 or now + Pursuit.FailWait(distance)
	return path, afresh, true
end

-- Moves along a path to goal (a point, or an entity where it stands) in a
-- pursuit mode: "unreachable" (no path), "reached", "obstacle" (stuck
-- against something on its way) or "moving". A path made afresh, in a mode
-- that looks ahead, has it look along its new way a while (its attention's
-- "path" request).
function Loco:Move(mode, goal, tolerance, now)
	local bot = self.bot
	-- what asks may be the engine's action, updated whatever the body is doing
	if self.scramble then return "moving" end
	self.approach = nil
	if isentity(goal) then goal = goal:GetPos() end
	local path, afresh, planned, waits = self:Plan(mode, goal, tolerance, now)
	-- none found, now or by one held while its goal waits out its failure; none yet while its
	-- search waits its turn, so it holds a tick
	if not (path and path:IsValid()) then return waits and "moving" or "unreachable" end
	if planned and afresh and mode.looksAhead then
		bot:AttendAs("path", path:GetPositionOnPath(mode.lookahead) + LOOK_HEIGHT)
	end
	local traits = self:Traits(path)
	if traits.sprint and bot:SprintPathGoal(path) or traits.climb and bot:ClimbPathGoal(path) then
		return "moving"
	end
	-- a taunt is played standing still (HoldStill)
	if now < self.stillUntil then return "moving" end
	self.followedAt = now
	if traits.ladder and bot:ClimbPathLadder(path) then return "moving" end
	path:Update(bot)
	self.followed = now
	if not path:IsValid() then return "reached" end
	if bot.loco:IsStuck() then
		-- reported once (the class may vault or hop), then cleared, its path
		-- planned again from where it stands: GMod's locomotion stays stuck
		-- until told otherwise, as TF2's ClearStuckStatus
		bot.loco:ClearStuck()
		self:Repath()
		return "obstacle"
	end
	return "moving"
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
-- going (Pursuit.Lead, kept only on the nav mesh), made again often. What
-- Move answers, or "reached" once within the chase's tolerance.
function Loco:Chase(target, now)
	local bot = self.bot
	if self.scramble then return "moving" end
	local from, at = bot:GetPos(), target:GetPos()
	local distance = from:Distance(at)
	if distance <= CHASE.tolerance then return "reached" end
	if Pursuit.Direct(CHASE, distance, at.z - from.z) and Clear(bot, from, at, target) then
		if now >= self.stillUntil then
			self.approach, self.followedAt = target, now
		end
		return "moving"
	end
	local lead = Pursuit.Lead(at, target:GetVelocity(), distance, bot.loco:GetDesiredSpeed())
	local goal = Vector(lead.x, lead.y, lead.z)
	if not IsValid(navmesh.GetNearestNavArea(goal, false, LEAD_ON_MESH, false, true)) then goal = at end
	return self:Move(CHASE, goal, nil, now)
end

-------------------------------------------------------------------------------
-- The ENT's locomotion (TF2's ILocomotion, as NextBot's): its three
-- tools, each answering "unreachable", "reached", "obstacle" or "moving".

-- Its intention's three ways to move, and a path planned only (Loco's Move, Chase and Plan
-- in a pursuit mode, for the interface's verbs).
function Loco:Follow(goal, tolerance, now) return self:Move(FOLLOW, goal, tolerance, now) end
function Loco:Precise(goal, now) return self:Move(PRECISE, goal, nil, now) end
function Loco:PlanFollow(goal, tolerance, now) return self:Plan(FOLLOW, goal, tolerance, now) end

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

-- A scramble (TF2's ClimbUpToLedge, JumpAcrossGap: a locomotion process
-- carried out over ticks, no coroutine): { duration, at(t) -> position,
-- done(), act and rate (what its body plays, or its usual animation), jumps
-- (it plays its jump) }, its momentum stopped each step; nothing else moves
-- it, and its intention waits, until it ends.
function ENT:Scramble(motion)
	local done = motion.done
	self.state.loco:Begin({
		duration = motion.duration,
		at = motion.at,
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
	self:SpendBattery("ScrambleCost")
end

-- The scramble under way ({ act, rate, jumps, began, ... }), or nil; whether it is in one;
-- whether one may begin (not where its locomotion cannot scramble: a stand-in's).
function ENT:CurrentScramble() return self.state.loco:Scrambling() end
function ENT:IsScrambling() return self.state.loco:Scrambling() ~= nil end
function ENT:CanScramble() return self.state.loco:CanScramble() end
function ENT:ScrambleUpdate() return self.state.loco:ScrambleUpdate(CurTime()) end

-- Its path planned again, from where a scramble has set it or it stuck.
function ENT:Repath() self.state.loco:Repath() end

-- Its pace this update (its root's: sv_main), as its locomotion has it.
function ENT:Pace(speed) self.state.loco:Pace(speed, CurTime()) end

-- It hit the ground hard: slowed while it recovers.
function ENT:HardLanding() self.state.loco:Land(CurTime()) end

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

-- A climb of the ladder its path has brought it to (nextsoldier.locomotion.ladder), onto
-- the area the move enters, crouched if that area asks it; its path planned
-- again from there: whether it began one. Facing the ladder all the way.
function ENT:ClimbPathLadder(path)
	local move = NextLadderMove(path)
	if not move then return false end
	local mins, maxs = self:GetCollisionBounds()
	if not Ladder.CanMount(self:GetPos(), move.pos, maxs.z - mins.z) then return false end
	local ladder, area = move.ladder, move.area
	local q = {
		from = self:GetPos(),
		bottom = ladder:GetBottom(),
		top = ladder:GetTop(),
		normal = ladder:GetNormal(),
		halfWidth = math.max(maxs.x, maxs.y),
		down = move.type == Ladder.DOWN,
	}
	local near = q.down and q.bottom or q.top
	q.landing = Ladder.Landing(area:GetClosestPointOnArea(near), area:GetCenter(), q.halfWidth)
	local climb = Ladder.Climb(q)
	local act, rate = Ladder.Animation(function(candidate) return self:SelectWeightedSequence(candidate) >= 0 end,
		LADDER_DOWN_ACT, LADDER_ACTS, q.down)
	self:SetAngles(Angle(0, (-q.normal):Angle().y, 0))
	self:Scramble({
		duration = climb.duration,
		at = function(t)
			local p = climb:At(t)
			return Vector(p.x, p.y, p.z)
		end,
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

-- Its path's cost, as data: the spec nextsoldier.locomotion.path_cost.New takes, and the
-- Lua twin below reads. Its hull's clearance (each destination and opening traced once a
-- hull, the verdict kept); the mode's strategy (cost), else the base rule: the length of each
-- link or the ladder it climbs, plus OnComputePath, a link rising past its jump or falling
-- past its death drop refused (the mesh links a slope up to a deck no body climbs), and a
-- sprint jump the mesh lays refused to a bot that cannot make it; and the search's bound, on
-- its cost and on the links it prices (nil: none).
function ENT:PathCostSpec(cost, bound, links)
	local sprintJumps = self.LocomotionDefaults.SprintJumps
	return {
		bound = bound,
		links = links,
		clearance = Host.current:PathClearance(self),
		cost = cost,
		jumpHeight = self.loco:GetJumpHeight(),
		deathDropHeight = self.loco:GetDeathDropHeight(),
		sprints = NavGaps.SprintLinks(),
		sprintJump = sprintJumps and function(fromId, toId) return self:SprintJumpOf(fromId, toId) ~= nil end or nil,
		sprintTold = sprintJumps and self:SprintTold() or nil,
		extra = self.OnComputePath ~= DEFAULT_ON_COMPUTE_PATH
			and function(from, to, ladder) return self:OnComputePath(from, to, ladder) end or nil,
	}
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
-- (nextsoldier.locomotion.path_cost.Direct). Live, the two price a full-mesh search alike
-- (2.0 against 2.1 ms warm, the same routes), the native's first runs slower, and what a link
-- still costs is the Lua each calls (the class's OnComputePath, a ladder's IsValid): so the
-- twin stays the default until the native beats it.
ENT.NativePathCost = false

function ENT:GetPathGenerator(cost, bound, links)
	local spec = self:PathCostSpec(cost, bound, links)
	local native = nextsoldier.locomotion.path_cost
	if self.NativePathCost and native and native.Direct then return native.New(spec) end
	return Locomotion.PricedInLua(spec)
end

return Loco
