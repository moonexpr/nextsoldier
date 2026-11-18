-- Locomotion (ILocomotion): the path followed, priced by the class, and the
-- scrambles (climbs and jumps carried out over ticks: sv_jumps) that move it
-- while its path waits. Its state is self.state.loco.
--
-- Three tools move it, each a mode of nextsoldier.locomotion.pursuit:
--   ChasePath(target)    a moving target: led, repathed often, approached
--                        straight on once close
--   FollowPath(goal)     a goal that stands, or nearly
--   PrecisePath(goal)    a spot to stand on exactly: through a doorway, a
--                        small gap, a window, over complex geometry

local Ladder = nextsoldier.locomotion.ladder
local Pursuit = nextsoldier.locomotion.pursuit
local NavGaps = nextsoldier.world.nav_gaps
local Host = nextsoldier.host
local Walkable = wetsands.path.Walkable

local CHASE, FOLLOW, PRECISE = Pursuit.Mode("chase"), Pursuit.Mode("follow"), Pursuit.Mode("precise")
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
-- host, once; the first life's locomotion state.
function Loco.Initialize(bot)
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
	return Loco.New(bot)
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
		-- it stands still until then (HoldStill: a taunt played whole)
		stillUntil = 0,
		-- slowed until then, recovering from a hard landing (HardLanding)
		impactUntil = 0,
		-- the scramble under way (Scramble), or nil
		scramble = nil,
		-- no ledge jump or vault tried until then, after one found no way (sv_jumps)
		leapRetry = 0,
		-- the hop asked for (Hop), run at its next step, and why no vault fitted
		hop = nil,
		hopWhy = nil,
	}, Loco)
end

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
	elseif asked and path and path:IsValid() and not bot:ClimbPathLadder(path) then
		path:Update(bot)
	end
	local enemy = bot:GetEnemy()
	if enemy and bot.state.senses.sight:Visible(enemy) then bot.loco:FaceTowards(enemy:GetPos()) end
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

-- Its path planned again, from where a scramble has set it or it stuck.
function Loco:Repath()
	local path = self.path
	if path and path:IsValid() then path:Invalidate() end
	-- from where it now stands, a goal it failed may be reached
	self.failUntil = 0
end

-- Its cost bounded (Pursuit.SearchBound): a route already dearer than the bound is no route,
-- so a search for a goal it cannot reach stops there rather than draining the mesh.
local function Bounded(generator, bound)
	if not generator then return nil end
	return function(area, fromArea, ...)
		if IsValid(fromArea) and fromArea:GetCostSoFar() > bound then return -1 end
		return generator(area, fromArea, ...)
	end
end

-- The path computed, and when a debugger watches (DebugPathWatch), its
-- report raised as OnPathComputed: the route, its cost, and how long it took.
local function ComputePath(bot, path, goal)
	local generator = Bounded(bot:GetPathGenerator(), Pursuit.SearchBound(bot:GetPos():Distance(goal)))
	local watch = bot.DebugPathWatch
	if not watch then return path:Compute(bot, goal, generator) end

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
	local found = path:Compute(bot, goal, generator)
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
		strategy = generator and bot:GetClass() .. ":GetPathGenerator()" or "engine default",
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

-- Its path to goal in a pursuit mode, planned again as the mode says
-- (Pursuit.Decide): kept while young or failing, retuned for the same goal
-- by another mode, else computed. Whether it was made afresh (none, another
-- mode's, or for a goal moved away), and whether it was planned now: planned
-- only, not followed. tolerance, when given, overrides the mode's. A path
-- that finds no way holds its goal a while (Pursuit.FailWait): the path
-- given back stays invalid until then.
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
	local afresh = not valid or mode ~= self.mode or Pursuit.Away(mode, moved, distance)
	path = Path("Follow")
	path:SetMinLookAheadDistance(mode.lookahead)
	path:SetGoalTolerance(tolerance or mode.tolerance)
	-- a goal off the mesh is not searched: it fails at once, and waits as any failure
	local found = IsValid(navmesh.GetNearestNavArea(goal, false, Pursuit.GOAL_SNAP)) and ComputePath(bot, path, goal)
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
	local path, afresh, planned = self:Plan(mode, goal, tolerance, now)
	-- none found, now or by one held while its goal waits out its failure
	if not (path and path:IsValid()) then return "unreachable" end
	if planned and afresh and mode.looksAhead then
		bot:AttendAs("path", path:GetPositionOnPath(mode.lookahead) + LOOK_HEIGHT)
	end
	if bot:SprintPathGoal(path) or bot:ClimbPathGoal(path) then return "moving" end
	-- a taunt is played standing still (HoldStill)
	if now < self.stillUntil then return "moving" end
	self.followedAt = now
	if bot:ClimbPathLadder(path) then return "moving" end
	path:Update(bot)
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
-- The ENT's locomotion (nextsoldier.base's LOCOMOTION methods): its three
-- tools, each answering "unreachable", "reached", "obstacle" or "moving".

function ENT:GetPath() return self.state.loco.path end
function ENT:PlanPath(goal, tolerance) return self.state.loco:Plan(FOLLOW, goal, tolerance, CurTime()) end

-- To a moving target (an entity): led, repathed often, approached straight
-- on once close.
function ENT:ChasePath(target) return self.state.loco:Chase(target, CurTime()) end

-- To a goal that stands, or nearly (a point, or an entity where it stands).
function ENT:FollowPath(goal, tolerance) return self.state.loco:Move(FOLLOW, goal, tolerance, CurTime()) end

-- To a spot to stand on exactly (a point): through a doorway, a small gap,
-- a window, over complex geometry; within a few units, cutting no corners.
function ENT:PrecisePath(goal) return self.state.loco:Move(PRECISE, goal, nil, CurTime()) end

-- A scramble (TF2's ClimbUpToLedge, JumpAcrossGap: a locomotion process
-- carried out over ticks, no coroutine): { duration, at(t) -> position,
-- done(), act and rate (what its body plays, or its usual animation), jumps
-- (it plays its jump) }, its momentum stopped each step; nothing else moves
-- it, and its intention waits, until it ends.
function ENT:Scramble(motion)
	self:SpendBattery("ScrambleCost")
	local done = motion.done
	self.state.loco.scramble = {
		duration = motion.duration,
		at = motion.at,
		-- made with no violence about it (unseen, unhurt, fighting no one): clever, rewarded
		done = function()
			if self.state.senses:Violence(CurTime()) == 0 then self:RewardBattery("ManeuverReward") end
			if done then done() end
		end,
		act = motion.act,
		rate = motion.rate,
		jumps = motion.jumps,
		began = CurTime(),
	}
end

function ENT:IsScrambling() return self.state.loco.scramble ~= nil end
function ENT:ScrambleUpdate() return self.state.loco:ScrambleUpdate(CurTime()) end

-- It hit the ground hard: slowed while it recovers (nextsoldier.locomotion).
function ENT:HardLanding()
	self.state.loco.impactUntil = CurTime() + nextsoldier.locomotion.IMPACT_RECOVERY
end

-- It stands still for seconds, its path waiting (a taunt played whole).
function ENT:HoldStill(seconds)
	local loco = self.state.loco
	loco.stillUntil = math.max(loco.stillUntil, CurTime() + seconds)
end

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
			self.state.loco:Repath()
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

-- The path's cost by default: the length of each link (or the ladder it
-- climbs), with the class's OnComputePath added (-1 refuses the link, as
-- DrGBase's contract has it; ladder, a third argument, when it climbs one).
-- A link rising past its jump or falling past its death drop is refused: the
-- mesh links a slope up to a deck beside it that no body climbs.
-- Lua traces the engine's collision hull through each destination and
-- opening, then passes that verdict to the native or Lua-twin cost function.
function ENT:GetPathGenerator(cost)
	local clearance = Host.current:PathClearance(self)
	local limits = {
		jumpHeight = self.loco:GetJumpHeight(),
		deathDropHeight = self.loco:GetDeathDropHeight(),
	}
	cost = cost or function(area, fromArea, ladder, elevator, length, fits)
		if not IsValid(fromArea) then return 0 end
		if fits == false then return -1 end
		if not IsValid(ladder) and not Walkable(fromArea:ComputeAdjacentConnectionHeightChange(area), limits) then return -1 end
		-- a sprint jump the mesh lays is a link only for a bot that can make it
		if NavGaps.SprintOf(fromArea:GetID(), area:GetID()) and not self:SprintJumpOf(fromArea:GetID(), area:GetID()) then
			return -1
		end
		local extra = self:OnComputePath(fromArea, area, ladder)
		if extra ~= nil and extra < 0 then return -1 end
		local link = IsValid(ladder) and ladder:GetLength()
			or length and length > 0 and length or area:GetCenter():Distance(fromArea:GetCenter())
		return fromArea:GetCostSoFar() + link + (extra or 0)
	end
	return function(area, fromArea, ladder, elevator, length)
		local fits
		if IsValid(fromArea) then
			fits = clearance:Area(area)
			if fits and not IsValid(ladder) then fits = clearance:Link(fromArea, area) end
		end
		return cost(area, fromArea, ladder, elevator, length, fits)
	end
end

return Loco
