-- nextbot_walker: the bot player any gamemode can put in the game (a CLuaNextBotPlayer, on
-- base_nextbot_player), which walks where it is sent: by the engine's own follower where the
-- binary drives it (below), else by a route planned over the nav mesh in Lua
-- (nextbot2.locomotion.nav_route), followed by its path delegate
-- (nextbot2.locomotion.path_delegate) and walked by the keys its locomotion presses
-- (base_nextbot_player's ComposeUserCmd), where it climbs no higher than a stair step (it does
-- not jump) and falls no further than its profile's death drop.
--
--   inputController:WalkTo(me, goal) -> its route's points, or nil (WalkStatus UNREACHABLE)
--   inputController:WalkStatus(me) -> MOVING, REACHED, STUCK (path_delegate's), UNREACHABLE, or
--     nil (sent nowhere, or its walk ended by a death or a new life)
-- where inputController is the bot's (nextbot2.player.InputController(me)) and me the player.
--
-- With nb2_walker_follow_engine on, as it is unless turned off, where the binary drives bot
-- players, its walks are the engine's: its path searched for by NextBot2's native search and laid
-- where its body fits (engine.ComputePath's spec.fit), followed by the engine's own PathFollower
-- (engine.Drive's orders.path), its keys made natively. Nothing of the walk runs in Lua: no route
-- planned, no path delegate, no steering, no command composed; WalkStatus reads how its path
-- stands when it is asked.
--
-- Its file is a folder of init.lua alone in NextBot2's nextbots/: the server's, no client has it.
-- Its constants are its class's fields (nextbot2.player.Get("nextbot_walker").UNREACHABLE).
--
-- Its console commands (InstallCommands, which NextBot2 calls once the folders are loaded), for
-- superadmins and the server's console:
--   nb2_walker_add [name]       a walker in the game
--   nb2_walker_goto [x y z]     every walker sent to the point, else where its caller looks
local Player = nextbot2.player
local Registry = action_registry
local PathDelegate = nextbot2.locomotion.path_delegate
local Route = nextbot2.locomotion.nav_route
local NavmeshPort = nextbot2.world.navmesh_port
local G, ipairs, pairs, tonumber = _G, ipairs, pairs, tonumber

-- Its class's name, and its root's.
local NAME = "nextbot_walker"
local ROOT_NAME = "NextBotWalker"
BOT.NAME, BOT.ROOT_NAME = NAME, ROOT_NAME

-- No route to where it was sent.
local UNREACHABLE = "unreachable"
BOT.UNREACHABLE = UNREACHABLE

-- How far below a straight walk's line the floor is looked for under it.
local FOOTING_DROP = 64
BOT.FOOTING_DROP = FOOTING_DROP

-- How far from a point the mesh's area under it is looked for (navmesh.GetNearestNavArea's).
local AREA_REACH = 200
BOT.AREA_REACH = AREA_REACH

-- Its walks by the engine's follower: the switch, and how near its goal a path let go is a walk
-- reached (across the ground, and in height).
local FOLLOW_ENGINE_CONVAR, FOLLOW_ENGINE_DEFAULT = "nb2_walker_follow_engine", "1"
BOT.FOLLOW_ENGINE_CONVAR, BOT.FOLLOW_ENGINE_DEFAULT = FOLLOW_ENGINE_CONVAR, FOLLOW_ENGINE_DEFAULT
local FOLLOW_ARRIVE_RANGE, FOLLOW_ARRIVE_HEIGHT = 64, 80
BOT.FOLLOW_ARRIVE_RANGE, BOT.FOLLOW_ARRIVE_HEIGHT = FOLLOW_ARRIVE_RANGE, FOLLOW_ARRIVE_HEIGHT
-- How its drive pans its eyes along its way: it aims at nothing.
local DRIVE_PAN = { frequency = 2, damping = 1, pursuit = 1 }
local followEngine = G.CreateConVar and G.CreateConVar (
	FOLLOW_ENGINE_CONVAR,
	FOLLOW_ENGINE_DEFAULT,
	G.FCVAR_NONE or 0,
	"nextbot_walker's walks by the engine's PathFollower (1), or by its path delegate in Lua (0)",
	0,
	1
)

BOT.Base = Player.ROOT_CLASS
BOT.Behavior = ROOT_NAME

-------------------------------------------------------------------------------
-- Its root: base_nextbot_player's, then a tick of its walk.

local Base = Registry.Get ("NextBotPlayer")
local Root = Registry.Register (ROOT_NAME, {}, "NextBotPlayer")
BOT.ROOT = Root

function Root:Update (me, interval)
	Base.Update (self, me, interval)
	local inputController = Player.InputController (me)
	if inputController:IsAlive (me) then inputController:UpdateWalk (me, Player.current.Now ()) end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Its walk

-- The nav mesh as nav_route's port: GMod's navmesh, on the server (nextbot2.world.navmesh_port).
function BOT:NavMesh (me)
	return NavmeshPort.MeshPort (G.navmesh, G.Vector, AREA_REACH)
end

-- Whether a straight walk from `from` to `to` is clear for its hull, lifted a step, with a floor
-- all along it (path_delegate's Footing).
function BOT:WalkClear (me, from, to)
	local util, Vector = G.util, G.Vector
	local step = self.LocomotionDefaults.StepHeight
	local up = Vector (0, 0, step)
	local mins, maxs = me:GetHull ()
	local hull = util.TraceHull (
		{
			start = Vector (from.x, from.y, from.z) + up,
			endpos = Vector (to.x, to.y, to.z) + up,
			mins = mins,
			maxs = maxs - up,
			mask = G.MASK_PLAYERSOLID,
			filter = me
		}
	)
	if hull.Hit then return false end
	for _, p in ipairs (PathDelegate.Footing (from, to)) do
		local floor = util.TraceLine (
			{
				start = Vector (p.x, p.y, p.z + step),
				endpos = Vector (p.x, p.y, p.z - FOOTING_DROP),
				mask = G.MASK_PLAYERSOLID,
				filter = me
			}
		)
		if not floor.Hit then return false end
	end
	return true
end

-- The point it makes for on its way from pos to point: its locomotion's steering.
function BOT:WalkSteer (me, pos, point)
	local way = self:ActorOf (me, "locomotion"):Steer (me, pos, point)
	return way
end

-- What its path delegate asks of it: the player's position, its input controller's walk and its locomotion.
function BOT:PathWalker (me)
	local inputController = self
	return
	{
		Position = function () return me:GetPos () end,
		Clear = function (_, from, to) return inputController:WalkClear (me, from, to) end,
		Steer = function (_, pos, point) return inputController:WalkSteer (me, pos, point) end,
		Approach = function (_, point) inputController:ActorOf (me, "locomotion"):Approach (me, point) end
	}
end

-------------------------------------------------------------------------------
-- Its walks by the engine's follower

-- Whether its walks are the engine's: the switch on, and the binary driving it.
function BOT:FollowsEngine (me)
	local engine = Player.current.Engine
	return followEngine ~= nil and followEngine:GetBool () and not self.state.unbound
		and engine.Drive ~= nil and engine.ComputePath ~= nil and engine.DrivePathRefused == nil
end

-- A path follower for its walks: NextBot2's, calibrated to follow.
function BOT:NewPath (me) return G.Path ("follow") end

-- Whether its hull fits the mesh's areas and openings: its host's (nextbot2.host).
function BOT:PathClearance (me) return nextbot2.host.current:PathClearance (me) end

-- Its drive and the path it followed are let go: its keys its class's again.
function BOT:StopFollowing (me)
	local state = self.state
	if not state.follow then return end
	state.follow = nil
	Player.current.Engine.Undrive (me)
end

-- Sent to goal by the engine's follower: its path's points, or nil where the search found no
-- way there. Its measures are given the binary as it sets out (its hull is its life's).
function BOT:FollowTo (me, goal)
	local state, engine, profile = self.state, Player.current.Engine, self.LocomotionDefaults
	local measures = self:BodyMeasures (me)
	local path = state.followPath or self:NewPath (me)
	state.followPath, state.walk, state.loco.goal = path, nil, nil
	engine.Body (me, measures)
	local found = engine.ComputePath (
		path,
		me,
		G.Vector (goal.x, goal.y, goal.z),
		{
			clearance = self:PathClearance (me),
			annotations = self:PricedAnnotations (me),
			jumpHeight = profile.MaxJumpHeight,
			deathDropHeight = profile.DeathDropHeight,
			fit = measures
		}
	)
	if not (found and path:IsValid ()) then
		self:StopFollowing (me)
		state.walked = UNREACHABLE
		return nil
	end
	state.follow, state.walked = { path = path, goal = goal }, nil
	engine.Drive (
		me,
		{
			now = Player.current.Now (),
			interval = G.engine.TickInterval (),
			speed = profile.RunSpeed,
			pan = DRIVE_PAN,
			path = path
		}
	)
	local points = {}
	for i, segment in ipairs (path:GetAllSegments () or {}) do
		local p = segment.pos
		points [i] = { x = p.x, y = p.y, z = p.z }
	end
	return points
end

-- How a followed walk stands: under way while its path holds; let go by its follower, reached
-- where it stands at its goal, else stuck.
function BOT:FollowStatus (me)
	local follow = self.state.follow
	if follow.path:IsValid () then return PathDelegate.MOVING end
	local pos, goal = me:GetPos (), follow.goal
	local across = math.sqrt ((pos.x - goal.x) ^ 2 + (pos.y - goal.y) ^ 2)
	local there = across <= FOLLOW_ARRIVE_RANGE and math.abs (pos.z - goal.z) <= FOLLOW_ARRIVE_HEIGHT
	return there and PathDelegate.REACHED or PathDelegate.STUCK
end

-- While the engine's follower walks it, its keys are its drive's: no command is composed.
function BOT:StartCommand (me, cmd)
	if self.state.follow then return end
	return Player.Get (Player.ROOT_CLASS).StartCommand (self, me, cmd)
end

function BOT:WalkTo (me, goal)
	if self:FollowsEngine (me) then return self:FollowTo (me, goal) end
	self:StopFollowing (me)
	local state, profile = self.state, self.LocomotionDefaults
	local limits = { climb = profile.StepHeight, drop = profile.DeathDropHeight }
	local points = Route.Plan (self:NavMesh (me), me:GetPos (), goal, limits)
	state.loco.goal = nil
	if not points then
		state.walk, state.walked = nil, UNREACHABLE
		return nil
	end
	state.walk, state.walked = PathDelegate.New (points, self:PathWalker (me)), PathDelegate.MOVING
	return points
end

function BOT:WalkStatus (me)
	if self.state.follow then return self:FollowStatus (me) end
	return self.state.walked
end

-- A tick of its walk: over (reached or stuck), it stops.
function BOT:UpdateWalk (me, now)
	local state = self.state
	local walk = state.walk
	if not walk then return end
	local status = walk:Update (now)
	state.walked = status
	if status ~= PathDelegate.MOVING then state.walk, state.loco.goal = nil, nil end
end

-- A death, or a new life, ends its walk, the engine's follower's too.
local function Halt (inputController, me)
	inputController:StopFollowing (me)
	inputController.state.walk, inputController.state.walked = nil, nil
end

function BOT:OnDeath (me, dmg) Halt (self, me) end

function BOT:OnSpawn (me)
	Player.Get (Player.ROOT_CLASS).OnSpawn (self, me)
	Halt (self, me)
end

-------------------------------------------------------------------------------
-- Console commands

local function Walkers ()
	local list = {}
	for _, ply in ipairs (Player.All ()) do
		if Player.Of (ply) == NAME then list [#list + 1] = ply end
	end
	return list
end

local COMMANDS = {}
BOT.COMMANDS = COMMANDS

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
		if Player.InputController (bot):WalkTo (bot, goal) then routed = routed + 1 end
	end
	tell (ply, "nb2_walker_goto: " .. routed .. " of " .. #walkers .. " walkers have a route")
end

-- Adds each command (add: concommand.Add's), run only for a caller allowed(ply), its answers
-- told to the caller (tell(ply, text)). The server's console calls with no player (GMod's NULL
-- entity), which reaches a command as nil.
function BOT.InstallCommands (add, allowed, tell)
	for name, run in pairs (COMMANDS) do
		add (name, function (ply, _, args)
			if not allowed (ply) then return end
			if ply ~= nil and ply.IsValid and not ply:IsValid () then ply = nil end
			run (ply, args, tell)
		end)
	end
end
