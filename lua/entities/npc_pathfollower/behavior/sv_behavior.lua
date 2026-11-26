-- npc_pathfollower's bench as the engine's own actions: a tool's follower between Idle and
-- Travel as its stool says, and a console's on its Task. What they ask of the follower:
-- MayAct(), WantedBehavior() -> "Idle" or "Travel", UpdateToolBehavior(),
-- UpdateTask(). init.lua holds this as a local and gives InitialAction its first.
local Action = nextsoldier.behavior.action

local _M = {}
setfenv (1, _M)

-- registered as Path*: the AI war has an Idle and a Travel of its own, and a name is one class
Idle = Action.Extend ("PathIdle")
Travel = Action.Extend ("PathTravel")
Task = Action.Extend ("PathTask")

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

-- The first of them: a tool's follower waits to be sent.
function InitialAction (toolManaged)
	if toolManaged then return Idle:New () end
	return Task:New ()
end

return _M
