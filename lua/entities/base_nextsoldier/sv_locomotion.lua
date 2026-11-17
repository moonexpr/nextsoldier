-- Locomotion (ILocomotion): the path followed, priced by the class, and the
-- scrambles (climbs and jumps carried out over ticks: sv_jumps) that move it
-- while its path waits. Its state is self.state.loco.

local Ladder = nextsoldier.locomotion.ladder
local Host = nextsoldier.host
local Walkable = wetsands.path.Walkable

-- A path is computed again for a goal moved this far, or this old.
local REPATH_DISTANCE, REPATH_AGE = 64, 2
local PATH_LOOKAHEAD = 300
local GOAL_TOLERANCE = 20
-- A path is followed every tick while its intention asked for it this
-- recently (FollowPath): its intention runs at the engine's NextBot rate,
-- slower with many bots, its locomotion every tick, as TF2's does.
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
		-- the path it follows (a GMod PathFollower) and the goal it was made for
		path = nil,
		goal = nil,
		-- when its intention last asked it to follow its path (FollowPath)
		followedAt = 0,
		-- it stands still until then (HoldStill: a taunt played whole)
		stillUntil = 0,
		-- slowed until then, recovering from a hard landing (NSImpact)
		impactUntil = 0,
		-- the scramble under way (Scramble), or nil
		scramble = nil,
		-- no ledge jump or vault tried until then, after one found no way (sv_jumps)
		leapRetry = 0,
		-- the hop asked for (NSHop), run at its next step, and why no vault fitted
		hop = nil,
		hopWhy = nil,
	}, Loco)
end

-- Each tick (TF2's ILocomotion::Update): a scramble under way, else the path
-- its intention follows; an enemy in sight is faced, the path walked
-- sideways or backing (BodyMoveXY), as a player fights: the path's own turn
-- comes first.
function Loco:Update(now)
	if self:ScrambleUpdate(now) then return end
	local bot, path = self.bot, self.path
	if path and path:IsValid() and now - self.followedAt <= FOLLOW_HOLD and not bot:ClimbPathLadder(path) then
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

-- Its path planned again, from where a scramble has set it.
function Loco:Repath()
	local path = self.path
	if path and path:IsValid() then path:Invalidate() end
end

-- The path computed, and when a debugger watches (NSDebugPathWatch), its
-- report raised as OnPathComputed: the route, its cost, and how long it took.
local function ComputePath(bot, path, goal)
	local generator = bot:GetPathGenerator()
	local watch = bot.NSDebugPathWatch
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

-- Its path to goal, planned again when the goal has moved or the path has
-- aged, whether it was made afresh (none, or for a goal moved), and whether
-- it was planned now: planned only, not followed.
function Loco:Plan(goal, tolerance)
	local path = self.path
	local afresh = not (path and path:IsValid())
		or (self.goal and self.goal:DistToSqr(goal) > REPATH_DISTANCE * REPATH_DISTANCE)
	if not afresh and path:GetAge() <= REPATH_AGE then return path, false, false end
	path = Path("Follow")
	path:SetMinLookAheadDistance(PATH_LOOKAHEAD)
	path:SetGoalTolerance(tolerance or GOAL_TOLERANCE)
	ComputePath(self.bot, path, goal)
	self.path, self.goal = path, goal
	return path, afresh, true
end

-- Follows a path to goal: "unreachable" (no path), "reached", "obstacle"
-- (stuck against something on its way) or "moving". A path made afresh has
-- it look PATH_LOOKAHEAD along its new way a while (its attention's "path"
-- request).
function Loco:Follow(goal, tolerance, now)
	local bot = self.bot
	-- what asks may be the engine's action, updated whatever the body is doing
	if self.scramble then return "moving" end
	if isentity(goal) then goal = goal:GetPos() end
	local path, afresh, planned = self:Plan(goal, tolerance)
	if planned then
		if not path:IsValid() then return "unreachable" end
		if afresh then bot:AttendAs("path", path:GetPositionOnPath(PATH_LOOKAHEAD) + LOOK_HEIGHT) end
	end
	if bot:ClimbPathGoal(path) then return "moving" end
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
		path:Invalidate()
		return "obstacle"
	end
	return "moving"
end

-------------------------------------------------------------------------------
-- The ENT's locomotion (nextsoldier.base's LOCOMOTION methods)

function ENT:GetPath() return self.state.loco.path end
function ENT:PlanPath(goal, tolerance) return self.state.loco:Plan(goal, tolerance) end
function ENT:FollowPath(goal, tolerance) return self.state.loco:Follow(goal, tolerance, CurTime()) end

-- A scramble (TF2's ClimbUpToLedge, JumpAcrossGap: a locomotion process
-- carried out over ticks, no coroutine): { duration, at(t) -> position,
-- done(), act and rate (what its body plays, or its usual animation), jumps
-- (it plays its jump) }, its momentum stopped each step; nothing else moves
-- it, and its intention waits, until it ends.
function ENT:Scramble(motion)
	self.state.loco.scramble = {
		duration = motion.duration,
		at = motion.at,
		done = motion.done,
		act = motion.act,
		rate = motion.rate,
		jumps = motion.jumps,
		began = CurTime(),
	}
end

function ENT:IsScrambling() return self.state.loco.scramble ~= nil end
function ENT:ScrambleUpdate() return self.state.loco:ScrambleUpdate(CurTime()) end

-- It hit the ground hard: slowed while it recovers (nextsoldier.locomotion).
function ENT:NSImpact()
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
