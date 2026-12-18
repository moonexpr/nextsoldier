-- Locomotion's jumps: onto a ledge, across a gap, over a rail and a plain
-- hop, on its path's asking or on a command (Hop). Each is a climb
-- (sv_locomotion, asked through the NPC: PerformClimb, Repath, CanClimb); the
-- retry, the hop asked for and the sprint verdicts are self.state.jumps
-- (Jumps.New, a life's).

local Leap = include("sv_leap.lua")
local Model = include("sv_model.lua")
local Polyline = math.polyline
local Host = nextbot2.host
local Cooldowns = timer.cooldowns

-- A path segment's type (GMod's PathFollower goals, NextBot's SegmentType).
local CLIMB_UP, JUMP_OVER_GAP = 2, 3
-- A climb begins this near the ledge's foot.
local CLIMB_REACH = 48
-- A ledge jump (ClimbLedge): how far in from its hull a soldier checks
-- the way up and the landing, so the wall it stands against is not in the
-- way; how long after a jump it found no way for it does not try another.
local LEAP_INSET, LEAP_RETRY = 2, 1
-- That wait, a cooldown of its jumps' own, on the server's clock.
local LEAP = "leap"
local CLOCK = { Now = function() return CurTime() end }
-- A vault (PerformVault) over what it cannot stand on, a railing: how far ahead
-- it looks for the obstacle; past its face, how far it looks for the floor
-- beyond, in steps of how much; and how far onto that floor it lands.
local VAULT_REACH, VAULT_SCAN, VAULT_SCAN_STEP, VAULT_LAND_IN = 48, 64, 8, 8
-- An obstacle's top is looked for along this far past where the hull met it,
-- this often: a rail a few units thick stands between lines farther apart.
local TOP_SCAN, TOP_SCAN_STEP = 16, 2
-- A plain hop when no vault fits: this fast the way it heads, up as high as
-- it climbs.
local HOP_SPEED = 200

-- A model's point (x, y, z) as an engine Vector.
local function V(p) return Vector(p.x, p.y, p.z) end
-- An engine Vector as a model's point.
local function Point(v) return { x = v.x, y = v.y, z = v.z } end

local Jumps = {}

-- A life's jump state (Reset begins it again).
function Jumps.New()
	return {
		-- what it waits out (LEAP: no ledge jump or vault tried, after one found no way)
		cooldowns = Cooldowns.New(CLOCK),
		-- the hop asked for (Hop), run at its next step, and why no vault fitted
		hop = nil,
		hopWhy = nil,
		-- its sprint verdicts (Jumps.SprintTold), and what they were told for
		sprintToldKey = nil,
		sprintTold = nil,
		-- the tops it found no way round (Jumps.PassBesidePathGoal), its paths' passBeside without them
		besideRefused = {},
		besideTold = nil,
		besideToldKey = nil,
		-- a vault under way (RunVault): the push across, given once its sole has risen past
		-- the top (Jumps.PushVault), or nil
		push = nil,
	}
end

-- A sprint jump begins this near its take-off; spent at it, the NPC holds this long a time,
-- recharging, rather than leap short.
local TAKEOFF_REACH, SPENT_HOLD = 48, 0.5

-- Its own limits for a sprint jump: its run, its jump, its gravity.
function Jumps.SprintLimits(bot)
	return bot.LocomotionDefaults.RunSpeed, bot.loco:GetJumpHeight(), bot.loco:GetGravity()
end

-- Its verdicts on the laid sprint jumps, told[fromId][toId] = whether it makes the jump: kept
-- across its path searches (each laid jump's arc is checked once, not once a search), anew when
-- its run, jump or gravity change or the jumps are laid again.
function Jumps.SprintTold(bot)
	local run, height, gravity = Jumps.SprintLimits(bot)
	local key = run .. " " .. height .. " " .. gravity .. " " .. navmesh.GetSprintGeneration()
	local jumps = bot.state.jumps
	if jumps.sprintToldKey ~= key then jumps.sprintToldKey, jumps.sprintTold = key, {} end
	return jumps.sprintTold
end

-- The sprint jump laid from area fromId into toId (navmesh.GetSprintJump: its navmesh extension), when it
-- can make it itself (SprintJumps, and its own run, jump and gravity carry it); else nil. Its
-- path's cost refuses the link where it cannot (GetPathGenerator).
function Jumps.SprintJumpOf(bot, fromId, toId)
	if not bot.LocomotionDefaults.SprintJumps then return nil end
	local jump = navmesh.GetSprintJump(fromId, toId)
	if not jump then return nil end
	local run, height, gravity = Jumps.SprintLimits(bot)
	if not Leap.Sprint(jump.from, jump.to, run, height, gravity) then return nil end
	return jump
end

-- A sprint jump made: from `from` along its flight's arc onto `to` (model points), playing its
-- jump, its path planned again from there; it costs its battery (SprintJumpCost, beside a
-- climb's), and made unseen it rewards it.
local function Sprint(bot, from, to, flight, gravity)
	bot:SpendBattery("SprintJumpCost")
	bot:FaceTowards(V(to))
	local arc = Leap.SprintPath(from, to, flight, gravity)
	bot:PerformClimb({
		duration = flight.duration,
		at = function(t) return V(arc:At(t)) end,
		jumps = true,
		done = function() bot:Repath() end,
	})
end

-- A sprint jump its path crosses next (sv_leap's Sprint), begun
-- within TAKEOFF_REACH of its take-off: from where it stands, along a real arc onto the
-- landing, playing its jump, its path planned again from there; it costs its battery
-- (SprintJumpCost, beside a climb's), and made unseen it rewards it. Spent, it holds and
-- recharges instead. Whether it did either.
function Jumps.SprintPathGoal(bot, path)
	local goal = path:GetCurrentGoal()
	if not goal or not IsValid(goal.area) then return false end
	local prior = path:PriorSegment(goal)
	if not prior or not IsValid(prior.area) then return false end
	local jump = Jumps.SprintJumpOf(bot, prior.area:GetID(), goal.area:GetID())
	if not jump then return false end
	local pos = bot:GetPos()
	if (pos - V(jump.from)):Length2D() > TAKEOFF_REACH then return false end
	if bot:IsExhausted() then
		bot:HoldStill(SPENT_HOLD)
		return true
	end
	local run, height, gravity = Jumps.SprintLimits(bot)
	local from = { x = pos.x, y = pos.y, z = pos.z }
	local flight = Leap.Sprint(from, jump.to, run, height, gravity)
	if not flight then
		-- from where it stands it falls short: from the take-off the mesh swept
		from, flight = jump.from, Leap.Sprint(jump.from, jump.to, run, height, gravity)
	end
	Sprint(bot, from, jump.to, flight, gravity)
	return true
end

--- Sprint jumps now, from where it stands, to a point, or into a nav area by the jump the mesh laid
--- into it from the area it stands on. Its path's own sprint jumps are its locomotion's.
---@param goal Vector|CNavArea A point, or a nav area reached by the jump laid into it.
---@return boolean took True where it took the jump.
---@return string? why Where it did not: its run and jump fall short, no jump is laid, its take-off is
--- too far, or its battery is spent.
-- An area's take-off is held within TAKEOFF_REACH (Jumps.SprintPathGoal is its path's).
function ENT:PerformSprintJump(goal)
	local run, height, gravity = Jumps.SprintLimits(self)
	local pos = self:GetPos()
	local from, to, takeoff = Point(pos), nil, nil
	if isvector(goal) then
		to = Point(goal)
	else
		local here = navmesh.GetNearestNavArea(pos)
		local jump = IsValid(here) and Jumps.SprintJumpOf(self, here:GetID(), goal:GetID())
		if not jump then return false, "no sprint jump it can make is laid from here into that area" end
		if (pos - V(jump.from)):Length2D() > TAKEOFF_REACH then return false, "too far from the jump's take-off" end
		to, takeoff = jump.to, jump.from
	end
	local flight = Leap.Sprint(from, to, run, height, gravity)
	if not flight and takeoff then
		-- from where it stands it falls short: from the take-off the mesh swept
		from, flight = takeoff, Leap.Sprint(takeoff, to, run, height, gravity)
	end
	if not flight then return false, "its run and jump fall short of it" end
	if self:IsExhausted() then return false, "spent" end
	Sprint(self, from, to, flight, gravity)
	return true
end

-- Its hull drawn in by LEAP_INSET, from step height up: a sloped floor is
-- no wall, nor the wall it stands against.
local function InsetHull(bot)
	local mins, maxs = bot:GetCollisionBounds()
	return {
		mins = Vector(mins.x + LEAP_INSET, mins.y + LEAP_INSET, bot.loco:GetStepHeight()),
		maxs = maxs - Vector(LEAP_INSET, LEAP_INSET, LEAP_INSET),
	}
end

-- A motion along at(t) (t from 0 to 1 over duration seconds), facing
-- toward: a climb that plays its jump, its path planned again from where
-- it lands.
local function Move(bot, duration, at, toward)
	bot:FaceTowards(toward)
	bot:PerformClimb({
		duration = duration,
		at = at,
		jumps = true,
		done = function() bot:Repath() end,
	})
end

-- A jump its path's next goal asks for, when the class jumps ledges (ClimbLedges),
-- asks to (ShouldClimb) and begins one (ClimbLedge): up a ledge, or over a
-- gap to the goal after, as the engine's follower jumps it (JumpOverGaps). Whether
-- it did.
function Jumps.ClimbPathGoal(bot, path)
	local locomotion = bot.LocomotionDefaults
	if not locomotion.ClimbLedges then return false end
	local goal = path:GetCurrentGoal()
	if not goal or (goal.type ~= CLIMB_UP and goal.type ~= JUMP_OVER_GAP) then return false end
	local pos = bot:GetPos()
	if (pos - goal.pos):Length2D() > CLIMB_REACH then return false end
	local after = path:NextSegment(goal)
	if not after then return false end
	local onto = Leap.Landing(after, pos, goal.type == CLIMB_UP)
	local height = onto.z - pos.z
	if height > locomotion.ClimbLedgesMaxHeight or not bot:ShouldClimb(onto, height, false) then return false end
	Jumps.ClimbLedge(bot, onto)
	return bot:IsClimbing()
end

-- The mesh's small tops, id -> the way round (sv_model's BesideTops), made again when the mesh
-- changes; a mesh's, shared by every NPC. A mesh changed keeps its count where as many areas
-- were made as removed, so the highest id is kept too: the engine gives a new area the next id.
local tops, topsKey, topsHigh, topsMade

local function MeshChanged(key)
	if topsKey ~= key then return true end
	return not IsValid(navmesh.GetNavAreaByID(topsHigh)) or IsValid(navmesh.GetNavAreaByID(topsHigh + 1))
end

local function MeshTops(radius, jumpHeight)
	local key = navmesh.GetNavAreaCount() .. ":" .. radius .. ":" .. jumpHeight
	if MeshChanged(key) then
		local areas, high = {}, 0
		for i, area in ipairs(navmesh.GetAllNavAreas()) do
			local around, seen = {}, {}
			for _, list in ipairs({ area:GetAdjacentAreas(), area:GetIncomingConnections() }) do
				for _, other in ipairs(list) do
					if not seen[other] then
						seen[other] = true
						around[#around + 1] = other:GetCenter().z
					end
				end
			end
			areas[i] = {
				id = area:GetID(), sizeX = area:GetSizeX(), sizeY = area:GetSizeY(),
				z = area:GetCenter().z, around = around,
			}
			high = math.max(high, area:GetID())
		end
		-- a key of its own each time made, so an NPC's tops less those refused are made again too
		tops, topsHigh = Model.BesideTops(areas, radius, jumpHeight), high
		topsKey = key
		topsMade = (topsMade or 0) + 1
	end
	return tops
end

local function Radius(bot)
	local mins, maxs = bot:GetCollisionBounds()
	return math.max(maxs.x - mins.x, maxs.y - mins.y) / 2
end

--- The obstacle tops its path goes round, the mesh's less those it found no way round, which its
--- path cost's spec takes as `passBeside`.
---@return table? tops Each top's detour by its area id, or nil where its class goes round none
--- (`PassBeside`).
function ENT:GetBesideTops()
	if not self.LocomotionDefaults.PassBeside then return nil end
	local jumps = self.state.jumps
	local all = MeshTops(Radius(self), self.loco:GetJumpHeight())
	if next(jumps.besideRefused) == nil then return all end
	if jumps.besideToldKey ~= topsMade then
		local told = {}
		for id, detour in pairs(all) do
			if not jumps.besideRefused[id] then told[id] = detour end
		end
		jumps.besideTold, jumps.besideToldKey = told, topsMade
	end
	return jumps.besideTold
end

-- The top a path's climb segment goes onto, and the area beyond it: in the path's segments,
-- the climb's (its type and place), the area of the segment after it, then the first after
-- that not the top. Nil where the path ends on the top.
local function TopBeyond(segments, climb)
	for i, segment in ipairs(segments) do
		if segment.type == CLIMB_UP and segment.pos == climb.pos then
			local onTop = segments[i + 1]
			local top = onTop and onTop.area
			if not IsValid(top) then return nil end
			for j = i + 2, #segments do
				local area = segments[j].area
				if IsValid(area) and area ~= top then return top, area end
			end
			return nil
		end
	end
	return nil
end

--- Whether a nav area is an obstacle's top it goes round.
---@param area CNavArea The area.
---@return boolean beside
function ENT:IsBesideTop(area)
	local tops = self:GetBesideTops()
	return tops ~= nil and IsValid(area) and tops[area:GetID()] ~= nil
end

-- A top its path's next goal climbs onto, gone round instead (PassBeside): from where it
-- stands, beside the top on the side its hull clears, to the floor beyond, walked as a
-- motion; its path planned again from there. Neither side clear, the top is refused it, and
-- its path planned again without it. Whether it began.
function Jumps.PassBesidePathGoal(bot, path)
	-- a climb's segment names the area climbed from; the top is the next segment's, and the
	-- floor beyond the first area after it that is not the top
	local goal = path:GetCurrentGoal()
	if not goal or goal.type ~= CLIMB_UP then return false end
	local pos = bot:GetPos()
	if (pos - goal.pos):Length2D() > CLIMB_REACH then return false end
	local top, beyond = TopBeyond(path:GetAllSegments() or {}, goal)
	if not (top and bot:IsBesideTop(top) and beyond) then return false end
	local center = top:GetCenter()
	local land = beyond:GetClosestPointOnArea(center)
	local hull, swept = InsetHull(bot), bot.DebugTraced and {} or nil
	local function Clear(a, b)
		hull.start = V(a) + Vector(0, 0, 1)
		local tr = bot:_TraceHull(V(b) - V(a), hull)
		if swept then
			swept[#swept + 1] = ("%.0f %.0f %.0f > %.0f %.0f %.0f%s"):format(a.x, a.y, a.z, b.x, b.y, b.z,
				tr.Hit and (" hit %.0f %.0f %.0f"):format(tr.HitPos.x, tr.HitPos.y, tr.HitPos.z) or "")
		end
		return not tr.Hit
	end
	local extent = math.max(top:GetSizeX(), top:GetSizeY()) / 2
	local around = { center = Point(center), extent = extent }
	local route = Model.PassBeside(Point(pos), Point(land), around, Radius(bot), Clear)
	if not route then
		bot.state.jumps.besideRefused[top:GetID()] = true
		bot.state.jumps.besideToldKey = nil
		if swept then bot:DebugStep("locomotion", "beside", "no way round a top: " .. table.concat(swept, "; ")) end
		bot:Repath()
		return false
	end
	local line = Polyline.New(route)
	local length = line:Length()
	bot:DebugStep("locomotion", "beside", "round a top")
	bot:FaceTowards(V(route[2]))
	bot:PerformClimb({
		duration = length / bot.LocomotionDefaults.WalkSpeed,
		at = function(t) return V(line:PointAt(t * length)) end,
		jumps = false,
		done = function() bot:Repath() end,
	})
	return bot:IsClimbing()
end

--- A hook for whether to jump a ledge its path asks it to climb. Where it answers true, the base jumps
--- onto it if the way up and across is clear and its body fits where it lands. The default agrees to
--- a ledge above it while it can climb, and not for a second after a jump with no way up.
---@param ledge Vector Where it would land.
---@param height number How high the ledge is above it.
---@param down boolean True for a ledge below it.
---@return boolean climb
function ENT:ShouldClimb(ledge, height, down)
	return isvector(ledge) and not down and self:CanClimb() and not self.state.jumps.cooldowns:Active(LEAP)
end

-- Jumps onto the ledge along sv_leap's arc (Move): if the way straight up to the arc's top and
-- across to its landing is clear (the arc stays inside that, and clears
-- the lip), and its body fits where it lands (a ledge that is a thin
-- plate's edge, a stage over open space, would leave it set inside the
-- plate); else it stays.
function Jumps.ClimbLedge(bot, ledge)
	local from = bot:GetPos()
	local hull = InsetHull(bot)
	local function Clear(a, b)
		hull.start = a
		return not bot:_TraceHull(b - a, hull).Hit
	end
	local arc = Leap.Arc(from, ledge)
	local land = V(arc:At(1))
	local top = Vector(from.x, from.y, land.z)
	if not (Clear(from, top) and Clear(top, land) and Clear(land, land)) then
		bot.state.jumps.cooldowns:Start(LEAP, LEAP_RETRY)
		return
	end
	bot:DebugStep("locomotion", "leap", "onto a ledge")
	Move(bot, Leap.DURATION, function(t) return V(arc:At(t)) end, ledge)
end

-- A vault over what stands toward dir (flat, of unit length) along
-- sv_leap's vault: when the obstacle's top is no higher than it
-- climbs (ClimbLedgesMaxHeight), the floor beyond is on the nav mesh no
-- farther down than it falls (the death drop), and its hull clears the
-- way up, over and down (Leap.VaultFits). The plan, { from, top, land },
-- or nil and why there is no way over.
function Jumps.PlanVault(bot, dir)
	local from = bot:GetPos()
	-- what it collides with here: a players' map's player clips too (the
	-- rail along a walkway a bullet passes), which MASK_NPCSOLID misses
	local mask = Host.current:SolidMask()
	local _, maxs = bot:GetCollisionBounds()
	local step = bot.loco:GetStepHeight()
	local hull = InsetHull(bot)
	local function Sweep(a, b)
		return util.TraceHull({ start = a, endpos = b, mins = hull.mins, maxs = hull.maxs, mask = mask, filter = bot })
	end
	-- nil when the hull passes from a to b, else what it hit
	local function Hits(a, b)
		local tr = Sweep(a, b)
		if not tr.Hit then return nil end
		return tr.HitWorld and "the map" or tostring(tr.Entity)
	end
	local function Line(a, b)
		return util.TraceLine({ start = a, endpos = b, mask = mask, filter = bot })
	end
	local blocked = Sweep(from, from + dir * VAULT_REACH)
	if not blocked.Hit then return nil, "nothing in the way" end
	-- the obstacle's face, and its top: the highest point of it above a
	-- step and within reach, over TOP_SCAN past the face, each line down
	-- from under whatever hangs above (a ceiling, a pipe)
	local face = from + dir * (blocked.Fraction * VAULT_REACH + maxs.x)
	local reach = bot.LocomotionDefaults.ClimbLedgesMaxHeight
	local top
	for d = -LEAP_INSET, TOP_SCAN, TOP_SCAN_STEP do
		local p = face + dir * d
		local floorStep, ceiling = p + Vector(0, 0, step), p + Vector(0, 0, reach + 1)
		-- over the obstacle the line up starts inside it: down from reach
		local up = Line(floorStep, ceiling)
		local start = (up.Hit and not up.StartSolid) and up.HitPos - Vector(0, 0, 1) or ceiling
		local down = Line(start, floorStep)
		if down.Hit and not down.StartSolid and (not top or down.HitPos.z > top.z) then top = down.HitPos end
	end
	-- none (a rail whose bars no line found, a lip it cannot stand on):
	-- it hops anyway, as high as it jumps, rather than ram it, the floor
	-- beyond and the way over checked as for a vault
	if not top then top = face + Vector(0, 0, reach) end
	-- the floor beyond: the first lower than the top, landed on a hull's width in
	local drop = bot.loco:GetDeathDropHeight()
	local function Down(p)
		return Line(Vector(p.x, p.y, top.z + Leap.CLEARANCE), Vector(p.x, p.y, from.z - drop - 1))
	end
	local land, crest
	for d = VAULT_SCAN_STEP, VAULT_SCAN, VAULT_SCAN_STEP do
		local p = face + dir * d
		local floor = Down(p)
		if floor.Hit and not floor.StartSolid and floor.HitPos.z < top.z - 1 then
			local under = Down(p + dir * (maxs.x + VAULT_LAND_IN))
			if under.Hit and not under.StartSolid then land = under.HitPos end
			-- it crosses at the top's far edge: over a block, not only a rail, it comes down past it
			crest = V(Leap.Crest(p, dir, VAULT_SCAN_STEP, top.z))
			break
		end
	end
	if not land then return nil, "no floor beyond" end
	if not Leap.VaultFits({ from = from, top = top, land = land, maxHeight = reach, maxDrop = drop }) then return nil, "too high or too far down" end
	if not IsValid(navmesh.GetNearestNavArea(land, false, VAULT_SCAN, true, true)) then return nil, "beyond is off the nav mesh" end
	local apex = Vector(from.x, from.y, top.z + Leap.CLEARANCE)
	local over = V(Leap.Vault(from, crest, land):At(Leap.VAULT_CROSS))
	local up, across, down = Hits(from, apex), Hits(apex, over), Hits(over, land)
	if up then return nil, string.format("%s in the way up (%d above)", up, top.z + Leap.CLEARANCE - from.z) end
	if across then return nil, string.format("%s in the way across", across) end
	if down then return nil, string.format("%s in the way down (%d below)", down, from.z - land.z) end
	return {
		from = from,
		top = crest,
		land = land,
	}
end

-- How long a vault's push across waits for its body to rise past the top, before it is let go.
local PUSH_WAIT = 1

-- A vault planned (Jumps.PlanVault), as impulses (sv_leap's VaultImpulses): a jump straight up now,
-- the push across once its sole has risen past the top (Jumps.PushVault); physics carries it the rest
-- of the way, so what flies at it in the air meets it.
local function RunVault(bot, plan)
	local from, top, land = plan.from, plan.top, plan.land
	local _, maxs = bot:GetCollisionBounds()
	local loco = bot.loco
	local push = Leap.VaultImpulses(from, top, land, loco:GetGravity(), maxs.x)
	bot:FaceTowards(land)
	-- the engine's jump takes its height from JumpHeight, whatever velocity is set beside it: the
	-- vault's for this jump, its own back once it is pushed across; asked for more than its apex,
	-- as the engine's jump falls short of what it is asked (sv_leap's JumpHeightFor)
	local gravity = loco:GetGravity()
	local jumpHeight = loco:GetJumpHeight()
	loco:SetJumpHeight(Leap.JumpHeightFor(push.up * push.up / (2 * gravity), gravity))
	loco:Jump()
	bot.state.jumps.push = {
		height = from.z + push.rise,
		across = Vector(push.across.x, push.across.y, 0),
		expires = CurTime() + PUSH_WAIT,
		jumpHeight = jumpHeight,
	}
end

-- Each tick: the push across a vault under way waits for, given once its sole has risen past
-- the top; let go if it never rises so far.
function Jumps.PushVault(bot)
	local push = bot.state.jumps.push
	if not push then return end
	if CurTime() > push.expires then
		bot.state.jumps.push = nil
		bot.loco:SetJumpHeight(push.jumpHeight)
	elseif bot:GetPos().z >= push.height then
		bot.state.jumps.push = nil
		bot.loco:SetJumpHeight(push.jumpHeight)
		bot.loco:SetVelocity(push.across + Vector(0, 0, bot.loco:GetVelocity().z))
	end
end

--- Vaults now, over what stands toward a direction or by a plan already made. Planning, the push
--- across each tick and the vault of what holds up its path are its locomotion's own.
---@param way Vector|table A direction, read flat, or a plan, `{ from, top, land }`.
---@return boolean vaulted True where it vaulted.
---@return string? why Where it did not: why there is no way over.
function ENT:PerformVault(way)
	local plan, why = way, nil
	if isvector(way) then
		local dir = Vector(way.x, way.y, 0)
		if dir:LengthSqr() < 1e-6 then return false, "no direction to vault in" end
		dir:Normalize()
		plan, why = Jumps.PlanVault(self, dir)
	end
	if not plan then return false, why end
	RunVault(self, plan)
	return true
end

-- Its path held up by an obstacle it cannot stand on (a railing, where
-- its route drops to the floor beyond, as a player jumps it), it vaults
-- it toward its path's next goal (Jumps.PlanVault). Not again for LEAP_RETRY
-- after finding no way over. Whether it vaulted.
function Jumps.VaultPath(bot)
	local cooldowns = bot.state.jumps.cooldowns
	-- one under way, or in the air: none
	if bot.state.jumps.push or not bot:IsOnGround() then return false end
	if cooldowns:Active(LEAP) then return false end
	cooldowns:Start(LEAP, LEAP_RETRY)
	local path = bot:GetPath()
	if not (path and path:IsValid()) then return false end
	local dir = path:GetCurrentGoal().pos - bot:GetPos()
	dir.z = 0
	if dir:Length2DSqr() < 1 then return false end
	local plan = Jumps.PlanVault(bot, dir:GetNormalized())
	if not plan then return false end
	cooldowns:Clear(LEAP)
	bot:DebugStep("locomotion", "vault", "over what holds up its path")
	RunVault(bot, plan)
	return true
end

--- Asks for a hop toward a point, for a stuck NPC: a vault where one fits, else a plain hop, taken as
--- it next moves along a path, whose step answers `"hopped"` or `"vaulted"`.
---@param p Vector The point it hops toward.
---@return boolean hops True, but where it stands at the point itself.
-- The orders' hop when stuck (the soldier port's Hop): a soldier hopping beats one ramming a wall.
-- Its jumps' hopWhy says why no vault fitted, for the AI war's report.
function ENT:Hop(p)
	local dir = p - self:GetPos()
	dir.z = 0
	if dir:Length2DSqr() < 1 then return false end
	dir:Normalize()
	local vault, why = Jumps.PlanVault(self, dir)
	local jumps = self.state.jumps
	jumps.hop = vault or { dir = dir }
	jumps.hopWhy = why
	return true
end

--- Hops now the way a direction points, as high as it climbs.
---@param dir Vector The direction, of length 1.
---@return boolean hopped True where it hopped.
---@return string? why Where it did not: the direction points no way.
-- Up as high as ClimbLedgesMaxHeight, HOP_SPEED across.
function ENT:PerformHop(dir)
	if dir:LengthSqr() < 1e-6 then return false, "no direction to hop in" end
	local up = math.sqrt(2 * self.loco:GetGravity() * self.LocomotionDefaults.ClimbLedgesMaxHeight)
	self.loco:Jump()
	self.loco:SetVelocity(dir * HOP_SPEED + Vector(0, 0, up))
	return true
end

-- The hop asked for (Hop), run at its next step: what became of it, or nil for
-- none asked.
function Jumps.TakeHop(bot)
	local jumps = bot.state.jumps
	local plan = jumps.hop
	if not plan then return nil end
	jumps.hop = nil
	if plan.dir then
		bot:PerformHop(plan.dir)
		bot:DebugStep("locomotion", "hop")
		return "hopped"
	end
	RunVault(bot, plan)
	bot:DebugStep("locomotion", "vault", "as a hop")
	return "vaulted"
end

return Jumps
