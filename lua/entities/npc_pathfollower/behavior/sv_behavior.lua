-- npc_pathfollower's bench as the engine's own actions: a tool's follower between Idle and
-- Travel as its stool says, a console's on its Task, and nb2_probe's on its Probe. What they
-- ask of the follower: MayAct(), WantedBehavior() -> "Idle" or "Travel", UpdateToolBehavior(),
-- UpdateTask(), UpdateProbe(). init.lua holds this as a local and gives InitialAction its first.
local Action = nextsoldier.behavior.action

local _M = {}
setfenv (1, _M)

-- registered as Path*: the AI war has an Idle and a Travel of its own, and a name is one class
Idle = Action.Extend ("PathIdle")
Travel = Action.Extend ("PathTravel")
Task = Action.Extend ("PathTask")
Probe = Action.Extend ("PathProbe")

local function Steered (me)
	if me:MayAct () then me:UpdateToolBehavior () end
end

function Idle:Update (me)
	if me:WantedBehavior () == "Travel" then return self:ChangeTo (Travel:New (), "Sent somewhere") end
	Steered (me)
	return self:Continue ()
end

function Travel:Update (me)
	if me:WantedBehavior () == "Idle" then return self:ChangeTo (Idle:New (), "Told to stop") end
	Steered (me)
	return self:Continue ()
end

function Task:Update (me)
	if me:MayAct () then me:UpdateTask () end
	return self:Continue ()
end

function Probe:Update (me)
	if me:MayAct () then me:UpdateProbe () end
	return self:Continue ()
end

-- The first of them, by what the follower is for ("tool", "task" or "probe"): a tool's
-- follower waits to be sent.
local FIRST = { tool = Idle, task = Task, probe = Probe }

function InitialAction (purpose)
	return FIRST [purpose]:New ()
end

return _M
