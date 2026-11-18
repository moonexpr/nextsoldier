-- The root a bot adopts in place of GMod's CLuaBehaviour (nextsoldier.engine.Adopt): an engine
-- Action at the top of its Behavior, a substitute that does what CLuaBehaviour did and more.
-- As CLuaBehaviour's, its start calls the bot's BehaveStart and each update its BehaveUpdate,
-- and the NEXTBOT hooks (OnInjured, OnKilled, OnContact, ...) fire from CLuaBehaviour's own
-- handlers, which the binary keeps on it. Unlike it, it is an Action of ours: it contains the
-- class's first behaviour from the start (InitialAction, started by the engine before
-- BehaveStart), holds what engine.Insert puts under it, answers the engine's queries and
-- hears engine.Event's events through what it contains, and shows its name on the stack.
--
-- One per bot (ENT:RootAction): a class with a root of its own returns an instance of its own
-- class of action, whose hooks call through these.

local Action = nextsoldier.behavior.action

local Root = Action.Extend("NextBot2")

function Root:OnStart(me)
	me:BehaveStart()
	return self:Continue()
end

function Root:Update(me, interval)
	me:BehaveUpdate(interval)
	return self:Continue()
end

function Root:InitialContainedAction(me) return me:InitialAction() end

return Root
