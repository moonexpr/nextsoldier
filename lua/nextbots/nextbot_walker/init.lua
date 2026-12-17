-- nextbot_walker: the bot player any gamemode can put in the game (a CLuaNextBotPlayer, on
-- base_nextbot_player), which walks where it is sent, by the engine: its path searched for by
-- NextBot2's native search and laid where its body fits (engine.ComputePath's spec.fit), followed
-- by the engine's own PathFollower (engine.Drive's orders.path), its keys made natively. Nothing
-- of the walk runs in Lua: no route planned, no steering, no command composed; WalkStatus reads
-- how its path stands when it is asked.
--
--   inputController:WalkTo(me, goal) -> its path's points, or nil (WalkStatus UNREACHABLE)
--   inputController:WalkStatus(me) -> MOVING, REACHED, STUCK, UNREACHABLE, or nil (sent nowhere,
--     or its walk ended by a death or a new life)
-- where inputController is the bot's (nextbot2.player.InputController(me)) and me the player.
--
-- Its file is a folder of init.lua alone in NextBot2's nextbots/: the server's, no client has it.
-- Its constants are its class's fields (nextbot2.player.Get("nextbot_walker").UNREACHABLE).
--
-- Its console commands (InstallCommands, which NextBot2 calls once the folders are loaded), for
-- superadmins and the server's console:
--   nb2_walker_add [name]       a walker in the game
--   nb2_walker_goto [x y z]     every walker sent to the point, else where its caller looks
local Player = nextbot2.player
local G, ipairs, pairs, tonumber = _G, ipairs, pairs, tonumber

-- Its class's name.
local NAME = "nextbot_walker"
BOT.NAME = NAME

-- How a walk stands (WalkStatus): under way, at its goal, let go of short of it, and no path to
-- where it was sent.
local MOVING, REACHED, STUCK, UNREACHABLE = "moving", "reached", "stuck", "unreachable"
BOT.MOVING, BOT.REACHED, BOT.STUCK, BOT.UNREACHABLE = MOVING, REACHED, STUCK, UNREACHABLE

-- How near its goal a path let go of is a walk reached (across the ground, and in height).
local FOLLOW_ARRIVE_RANGE, FOLLOW_ARRIVE_HEIGHT = 64, 80
BOT.FOLLOW_ARRIVE_RANGE, BOT.FOLLOW_ARRIVE_HEIGHT = FOLLOW_ARRIVE_RANGE, FOLLOW_ARRIVE_HEIGHT
-- How its drive pans its eyes along its way: it aims at nothing.
local DRIVE_PAN = { frequency = 2, damping = 1, pursuit = 1 }

BOT.Base = Player.ROOT_CLASS

-------------------------------------------------------------------------------
-- Its walk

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
	local measures = self:GetBodyMeasures (me)
	local path = state.followPath or self:NewPath (me)
	state.followPath, state.loco.goal = path, nil
	engine.Body (me, measures)
	local found = engine.ComputePath (
		path,
		me,
		G.Vector (goal.x, goal.y, goal.z),
		{
			clearance = self:PathClearance (me),
			annotations = self:GetPricedAnnotations (me),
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
	if follow.path:IsValid () then return MOVING end
	local pos, goal = me:GetPos (), follow.goal
	local across = math.sqrt ((pos.x - goal.x) ^ 2 + (pos.y - goal.y) ^ 2)
	local there = across <= FOLLOW_ARRIVE_RANGE and math.abs (pos.z - goal.z) <= FOLLOW_ARRIVE_HEIGHT
	return there and REACHED or STUCK
end

-- While the engine's follower walks it, its keys are its drive's: no command is composed.
function BOT:StartCommand (me, cmd)
	if self.state.follow then return end
	return Player.Get (Player.ROOT_CLASS).StartCommand (self, me, cmd)
end

function BOT:WalkTo (me, goal) return self:FollowTo (me, goal) end

function BOT:WalkStatus (me)
	if self.state.follow then return self:FollowStatus (me) end
	return self.state.walked
end

-- A death, or a new life, ends its walk.
local function Halt (inputController, me)
	inputController:StopFollowing (me)
	inputController.state.walked = nil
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
	local bot, why = Player.Create (NAME, name)
	if not bot then
		tell (ply, "nb2_walker_add: " .. why)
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
