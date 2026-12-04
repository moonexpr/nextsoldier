-- nextbot_walker: the bot player any gamemode can put in the game (a CLuaNextBotPlayer, on
-- base_nextbot_player), which walks where it is sent. Its route is planned over the nav mesh in
-- Lua (nextbot2.locomotion.nav_route), followed by its path delegate
-- (nextbot2.locomotion.path_delegate), and walked by the keys its locomotion presses
-- (base_nextbot_player's ComposeUserCmd), bound or not. It climbs no higher than a stair step
-- (it does not jump) and falls no further than its profile's death drop.
--
--   ply:WalkTo(goal) -> its route's points, or nil (WalkStatus UNREACHABLE)
--   ply:WalkStatus() -> MOVING, REACHED, STUCK (path_delegate's), UNREACHABLE, or nil (sent
--     nowhere, or its walk ended by a death or a new life)
--
-- Its console commands (InstallCommands), for superadmins and the server's console:
--   nb2_walker_add [name]       a walker in the game
--   nb2_walker_goto [x y z]     every walker sent to the point, else where its caller looks
local Player = nextbot2.player
local Registry = action_registry
local PathDelegate = nextbot2.locomotion.path_delegate
local Route = nextbot2.locomotion.nav_route
local G, ipairs, tonumber = _G, ipairs, tonumber
module ("nextbot2.player.nextbot_walker")

-- Its class's name, and its root's.
NAME = "nextbot_walker"
ROOT_NAME = "NextBotWalker"

-- No route to where it was sent.
UNREACHABLE = "unreachable"

-- How far below a straight walk's line the floor is looked for under it.
FOOTING_DROP = 64

-- How far from a point the mesh's area under it is looked for (navmesh.GetNearestNavArea's).
AREA_REACH = 200

local PLAYER = { Base = Player.ROOT_CLASS, Behavior = ROOT_NAME }
CLASS = PLAYER

-------------------------------------------------------------------------------
-- Its root: base_nextbot_player's, then a tick of its walk.

local Base = Registry.Get ("NextBotPlayer")
local Root = Registry.Register (ROOT_NAME, {}, "NextBotPlayer")
ROOT = Root

function Root:Update (me, interval)
	Base.Update (self, me, interval)
	if me:IsAlive () then me:UpdateWalk (Player.current.Now ()) end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Its walk

-- The nav mesh as nav_route's port: GMod's navmesh, on the server.
function PLAYER:NavMesh ()
	local navmesh, Vector = G.navmesh, G.Vector
	local function Area (id) return navmesh.GetNavAreaByID (id) end
	local function At (p) return Vector (p.x, p.y, p.z) end
	local mesh = {}
	function mesh:AreaAt (p)
		local area = navmesh.GetNearestNavArea (At (p), false, AREA_REACH, false, true)
		return area and area:GetID () or nil
	end
	function mesh:Neighbors (id)
		local ids = {}
		for i, area in ipairs (Area (id):GetAdjacentAreas ()) do ids [i] = area:GetID () end
		return ids
	end
	function mesh:Center (id) return Area (id):GetCenter () end
	function mesh:Closest (id, p) return Area (id):GetClosestPointOnArea (At (p)) end
	return mesh
end

-- Whether a straight walk from `from` to `to` is clear for its hull, lifted a step, with a floor
-- all along it (path_delegate's Footing).
function PLAYER:WalkClear (from, to)
	local util, Vector = G.util, G.Vector
	local step = self.LocomotionDefaults.StepHeight
	local up = Vector (0, 0, step)
	local mins, maxs = self:GetHull ()
	local hull = util.TraceHull (
		{
			start = Vector (from.x, from.y, from.z) + up,
			endpos = Vector (to.x, to.y, to.z) + up,
			mins = mins,
			maxs = maxs - up,
			mask = G.MASK_PLAYERSOLID,
			filter = self
		}
	)
	if hull.Hit then return false end
	for _, p in ipairs (PathDelegate.Footing (from, to)) do
		local floor = util.TraceLine (
			{
				start = Vector (p.x, p.y, p.z + step),
				endpos = Vector (p.x, p.y, p.z - FOOTING_DROP),
				mask = G.MASK_PLAYERSOLID,
				filter = self
			}
		)
		if not floor.Hit then return false end
	end
	return true
end

-- The point it makes for on its way from pos to point: its locomotion's steering.
function PLAYER:WalkSteer (pos, point)
	local way = self:Actor ("locomotion"):Steer (self, pos, point)
	return way
end

-- What its path delegate asks of it.
function PLAYER:PathWalker ()
	local me = self
	return {
		Position = function () return me:GetPos () end,
		Clear = function (_, from, to) return me:WalkClear (from, to) end,
		Steer = function (_, pos, point) return me:WalkSteer (pos, point) end,
		Approach = function (_, point) me:Actor ("locomotion"):Approach (me, point) end
	}
end

function PLAYER:WalkTo (goal)
	local state, profile = self.state, self.LocomotionDefaults
	local limits = { climb = profile.StepHeight, drop = profile.DeathDropHeight }
	local points = Route.Plan (self:NavMesh (), self:GetPos (), goal, limits)
	state.loco.goal = nil
	if not points then
		state.walk, state.walked = nil, UNREACHABLE
		return nil
	end
	state.walk, state.walked = PathDelegate.New (points, self:PathWalker ()), PathDelegate.MOVING
	return points
end

function PLAYER:WalkStatus () return self.state.walked end

-- A tick of its walk: over (reached or stuck), it stops.
function PLAYER:UpdateWalk (now)
	local state = self.state
	local walk = state.walk
	if not walk then return end
	local status = walk:Update (now)
	state.walked = status
	if status ~= PathDelegate.MOVING then state.walk, state.loco.goal = nil, nil end
end

-- A death, or a new life, ends its walk.
local function Halt (self) self.state.walk, self.state.walked = nil, nil end

function PLAYER:OnDeath (dmg) Halt (self) end

function PLAYER:OnSpawn ()
	Player.Get (Player.ROOT_CLASS).OnSpawn (self)
	Halt (self)
end

Player.Register (NAME, PLAYER)

-------------------------------------------------------------------------------
-- Console commands

local function Walkers ()
	local list = {}
	for _, ply in ipairs (Player.All ()) do
		if Player.Of (ply) == NAME then list [#list + 1] = ply end
	end
	return list
end

COMMANDS = {}

function COMMANDS.nb2_walker_add (ply, args, tell)
	local name = args [1] or ("Walker " .. (#Walkers () + 1))
	local bot = Player.Create (NAME, name)
	if not bot then
		tell (ply, "nb2_walker_add: the game made no player (no slot free)")
		return
	end
	tell (ply, "nb2_walker_add: " .. bot:Nick () .. " is in the game")
end

function COMMANDS.nb2_walker_goto (ply, args, tell)
	local goal
	if #args > 0 then
		local x, y, z = tonumber (args [1]), tonumber (args [2]), tonumber (args [3])
		if not (x and y and z) then
			tell (ply, "nb2_walker_goto: give a point as x y z, or none to send them where you look")
			return
		end
		goal = { x = x, y = y, z = z }
	elseif ply then
		goal = ply:GetEyeTrace ().HitPos
	else
		tell (ply, "nb2_walker_goto: from the server's console, give a point as x y z")
		return
	end
	local walkers, routed = Walkers (), 0
	for _, bot in ipairs (walkers) do
		if bot:WalkTo (goal) then routed = routed + 1 end
	end
	tell (ply, "nb2_walker_goto: " .. routed .. " of " .. #walkers .. " walkers have a route")
end

-- Adds each command (add: concommand.Add's), run only for a caller allowed(ply), its answers
-- told to the caller (tell(ply, text)). The server's console calls with no player (GMod's NULL
-- entity), which reaches a command as nil.
function InstallCommands (add, allowed, tell)
	for name, run in G.pairs (COMMANDS) do
		add (name, function (ply, _, args)
			if not allowed (ply) then return end
			if ply ~= nil and ply.IsValid and not ply:IsValid () then ply = nil end
			run (ply, args, tell)
		end)
	end
end
