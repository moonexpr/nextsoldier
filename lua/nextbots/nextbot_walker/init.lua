-- nextbot_walker: the bot player any gamemode can put in the game (a CLuaNextBotPlayer, on
-- base_nextbot_player), which walks where it is sent, by the engine: its path searched for by
-- NextBot2's native search and laid where its body fits (its base's ComputePath), followed
-- by the engine's own PathFollower (engine.DispatchVInputs' commands.path), its keys made natively. Nothing
-- of the walk runs in Lua: no route planned, no steering, no command composed; WalkStatus asks
-- the engine how its path stands (engine.PathOutcome) when it is asked. A mode sends it with
-- WalkTo and asks how its walk stands with WalkStatus, on the bot player's input controller
-- (nextbot2.player.InputController(me)).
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

local NAME = "nextbot_walker"
--- The class's name, `"nextbot_walker"`.
---@type string
BOT.NAME = NAME

--- What `WalkStatus` answers while a walk is under way.
---@type string
BOT.MOVING = "moving"
--- What `WalkStatus` answers once a walk has come to its goal.
---@type string
BOT.REACHED = "reached"
--- What `WalkStatus` answers once a walk was let go of short of its goal.
---@type string
BOT.STUCK = "stuck"
--- What `WalkStatus` answers where there was no path to where it was sent.
---@type string
BOT.UNREACHABLE = "unreachable"
local MOVING, REACHED, STUCK, UNREACHABLE = BOT.MOVING, BOT.REACHED, BOT.STUCK, BOT.UNREACHABLE

--- `"base_nextbot_player"`, NextBot2's root class.
---@type string
BOT.Base = Player.ROOT_CLASS

-------------------------------------------------------------------------------
-- Its walk

-- Its path follower (NewPath), its hull's clearance (PathClearance) and its VInputs' pan (VInputsPan)
-- are the base's.

--- Stops dispatching its VInputs and lets go of the path it followed, so its keys are its class's again.
---@param me Player The bot player.
---@return nil
function BOT:StopFollowing (me)
	local state = self.state
	if not state.follow then return end
	state.follow = nil
	Player.current.Engine.StopDispatchingVInputs (me)
end

--- What `WalkTo` calls: searches for its path to a goal by its base's `ComputePath` and has the
--- engine's follower walk it along it (its base's `DispatchVInputs`), which give the binary its body's
--- measures once a life. Where this tick's searches have spent their budget, the goal is kept
--- pending and asked for again each tick (`StartCommand`), `WalkStatus` answering `MOVING` meanwhile.
---@param me Player The bot player.
---@param goal Vector|table Where it goes: a Vector, or a table of `x`, `y` and `z`.
---@return table|nil points Its path's points, each `{ x, y, z }`, or nil where the search found no way
--- there or is still pending.
function BOT:FollowTo (me, goal)
	local state, profile = self.state, self.LocomotionDefaults
	local path = state.followPath or self:NewPath (me)
	state.followPath, state.loco.goal, state.pending = path, nil, nil
	local found = self:ComputePath (
		me,
		path,
		G.Vector (goal.x, goal.y, goal.z),
		{
			clearance = self:PathClearance (me),
			jumpHeight = profile.MaxJumpHeight,
			deathDropHeight = profile.DeathDropHeight
		}
	)
	if found == nil then
		self:StopFollowing (me)
		state.pending, state.walked = goal, nil
		return nil
	end
	if not (found and path:IsValid ()) then
		self:StopFollowing (me)
		state.walked = UNREACHABLE
		return nil
	end
	state.follow, state.walked = { path = path, goal = goal }, nil
	self:DispatchVInputs (
		me,
		{
			now = Player.current.Now (),
			interval = G.engine.TickInterval (),
			speed = profile.RunSpeed,
			pan = self.VInputsPan,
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

--- What `WalkStatus` calls while it follows a path: how the walk stands by the engine's word
--- (`nextbot2.engine.PathOutcome`). It is under way until the follower lets the path go, then
--- reached where the follower arrived at the path's end, and stuck where it let the path go short
--- of it or gave it up stuck. A path no longer valid that the engine has no word on was let go of
--- by something else, such as Lua or the mesh changing under it, and that walk is stuck too. Where
--- the walker stands is not asked: at a ladder's foot it may be within a step of a goal above it.
---@param me Player The bot player.
---@return string status `MOVING`, `REACHED` or `STUCK`.
function BOT:FollowStatus (me)
	local outcome = OUTCOMES [Player.current.Engine.PathOutcome (me)]
	if outcome then return outcome end
	return self.state.follow.path:IsValid () and MOVING or STUCK
end

--- Every path it follows (the core contract's): the path of the walk it was last sent on, as its
--- locomotion's, then each action's. That path is held from `WalkTo` until the walk is let go of
--- (`StopFollowing`: a walk with no path there, a death or a new life), so it is still answered
--- after the engine's follower has let it go. With no walk held, the base's.
---@param me Player The bot player.
---@return table paths A list of `{ path, owner }`s.
function BOT:GetPaths (me)
	local follow = self.state.follow
	if not follow then return Player.Get (Player.ROOT_CLASS).GetPaths (self, me) end
	return nextbot2.behavior.action.PathsOf (me, follow.path)
end

--- Each tick's command: a pending goal is asked for again first (`FollowTo`). While it holds a walk,
--- none is composed: the engine makes its keys from the VInputs dispatched. Otherwise, a goal still
--- pending included, the base's, so a bot player waiting for a search's budget stands as its class makes it.
--- A walk is held from `WalkTo` until it is let go of (`StopFollowing`: a walk with no path there, a
--- death or a new life), so one the engine's follower has ended, reached or stuck, still keeps the
--- base's command from being composed.
---@param me Player The bot player.
---@param cmd CUserCmd The engine's command for this tick.
---@return nil
function BOT:StartCommand (me, cmd)
	local state = self.state
	if state.pending then self:FollowTo (me, state.pending) end
	if state.follow then return end
	return Player.Get (Player.ROOT_CLASS).StartCommand (self, me, cmd)
end

--- Sends it to a goal, walked by the engine's follower.
---@param me Player The bot player.
---@param goal Vector|table Where it goes: a Vector, or a table of `x`, `y` and `z`.
---@return table|nil points Its path's points, each `{ x, y, z }`, or nil where there is no path there
--- (`WalkStatus` then answers `UNREACHABLE`) or the search waits for a later tick's budget (`MOVING`).
function BOT:WalkTo (me, goal) return self:FollowTo (me, goal) end

--- How its walk stands. A followed walk's status is the engine's word on its path, wherever the
--- bot player stands (`FollowStatus`); a goal still pending a search is `MOVING`.
---@param me Player The bot player.
---@return string|nil status `MOVING`, `REACHED`, `STUCK` or `UNREACHABLE`, or nil where it was sent
--- nowhere or its walk was ended by a death or a new life.
function BOT:WalkStatus (me)
	if self.state.follow then return self:FollowStatus (me) end
	if self.state.pending then return MOVING end
	return self.state.walked
end

-- A death, or a new life, ends its walk.
local function Halt (inputController, me)
	inputController:StopFollowing (me)
	inputController.state.walked, inputController.state.pending = nil, nil
end

--- Dead: its walk ends.
---@param me Player The bot player.
---@param dmg CTakeDamageInfo The damage that killed it.
---@return nil
function BOT:OnDeath (me, dmg) Halt (self, me) end

--- A life begins: the base's, then its walk ends.
---@param me Player The bot player.
---@return nil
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
--- Its console commands by name, `nb2_walker_add` and `nb2_walker_goto`, each run as
--- `(ply, args, tell)`.
---@type table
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

--- Adds each of its console commands, run only for a caller it allows, its answers told to the
--- caller. NextBot2 calls it once the classes are loaded, for superadmins and the server's console.
--- It is called with a dot, on the class. The server's console calls with no player (GMod's NULL
--- entity), which reaches a command as nil.
---@param add function Adds a console command: GMod's `concommand.Add`.
---@param allowed function `allowed (ply)`: whether a caller may run the commands.
---@param tell function `tell (ply, text)`: tells a caller a command's answer.
---@return nil
function BOT.InstallCommands (add, allowed, tell)
	for name, run in pairs (COMMANDS) do
		add (name, function (ply, _, args)
			if not allowed (ply) then return end
			if ply ~= nil and ply.IsValid and not ply:IsValid () then ply = nil end
			run (ply, args, tell)
		end)
	end
end
