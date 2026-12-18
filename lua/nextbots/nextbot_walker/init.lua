-- nextbot_walker: the bot player any gamemode can put in the game (a CLuaNextBotPlayer, on
-- base_nextbot_player), which walks where it is sent, by the engine: its path searched for by
-- NextBot2's native search and laid where its body fits (engine.ComputePath's spec.fit), followed
-- by the engine's own PathFollower (engine.Drive's orders.path), its keys made natively. Nothing
-- of the walk runs in Lua: no route planned, no steering, no command composed; WalkStatus asks
-- the engine how its path stands (engine.PathOutcome) when it is asked.
--
--   inputController:WalkTo(me, goal) -> its path's points, or nil (WalkStatus UNREACHABLE)
--   inputController:WalkStatus(me) -> MOVING, REACHED, STUCK, UNREACHABLE, or nil (sent nowhere,
--     or its walk ended by a death or a new life): REACHED where the engine's follower arrived at
--     its path's end, STUCK where it let the path go short of it or gave it up stuck, or where
--     something else let it go (its path no longer valid), wherever the walker stands
--   inputController:GetPaths(me) -> the path its follower walks it along, its locomotion's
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

BOT.Base = Player.ROOT_CLASS

-------------------------------------------------------------------------------
-- Its walk

-- Its path follower (NewPath), its hull's clearance (PathClearance) and its drive's pan (DrivePan) are
-- the base's.

-- Its drive and the path it followed are let go: its keys its class's again.
function BOT:StopFollowing (me)
	local state = self.state
	if not state.follow then return end
	state.follow = nil
	Player.current.Engine.StopDriving (me)
end

-- Sent to goal by the engine's follower: its path's points, or nil where the search found no
-- way there. Its measures are given the binary as it sets out (its hull is its life's).
function BOT:FollowTo (me, goal)
	local state, engine, profile = self.state, Player.current.Engine, self.LocomotionDefaults
	local measures = self:GetBodyMeasures (me)
	local path = state.followPath or self:NewPath (me)
	state.followPath, state.loco.goal = path, nil
	engine.SetBodyMeasures (me, measures)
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
			pan = self.DrivePan,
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

-- How the engine's follower let its path go (engine.PathOutcome), as a walk's status.
local OUTCOMES = { arrived = REACHED, failed = STUCK, stuck = STUCK }

-- How a followed walk stands, by the engine's word: under way until its follower lets the path
-- go, then reached where it arrived at the path's end, else stuck. A path no longer valid that
-- the follower has no word on was let go of by something else (Lua, the mesh changing under it):
-- stuck, short of its goal. Where the walker stands is not asked: at a ladder's foot it may be
-- within a step of a goal above it.
function BOT:FollowStatus (me)
	local outcome = OUTCOMES [Player.current.Engine.PathOutcome (me)]
	if outcome then return outcome end
	return self.state.follow.path:IsValid () and MOVING or STUCK
end

-- Its paths (the core contract's): the one the engine's follower walks it along (else the base's
-- kept move's), its locomotion's, then its actions'.
function BOT:GetPaths (me)
	local follow = self.state.follow
	if not follow then return Player.Get (Player.ROOT_CLASS).GetPaths (self, me) end
	return nextbot2.behavior.action.PathsOf (me, follow.path)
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
	for _, ply in nextbot2.player.Iterator () do
		if Player.Of (ply) == NAME then list [#list + 1] = ply end
	end
	return list
end

local COMMANDS = {}
BOT.COMMANDS = COMMANDS

--- Puts a `nextbot_walker` in the game, named as given, or says why none was made: no binary
--- module, or no free slot.
function COMMANDS.nb2_walker_add (ply, args, tell)
	local name = args [1] or ("Walker " .. (#Walkers () + 1))
	local bot, why = Player.Create (NAME, name)
	if not bot then
		tell (ply, "nb2_walker_add: " .. why)
		return
	end
	tell (ply, "nb2_walker_add: " .. bot:Nick () .. " is in the game")
end

--- Sends every walker to the point, or, with no arguments, to where the caller looks.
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
