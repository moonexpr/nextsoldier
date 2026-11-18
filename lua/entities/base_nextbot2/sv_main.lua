-- NextBot2: the action at the root of a bot's Behavior (ENT.Behavior names it, in
-- action_registry), which the bot adopts in place of GMod's CLuaBehaviour
-- (nextsoldier.engine.Adopt). The root is the entity's own behaviour, not a way into Lua
-- hooks: each update it does what a NextBot does every update (its pace), and it contains
-- the class's first behaviour (ENT:InitialAction), which the engine starts before it. The
-- NEXTBOT hooks (ENT:OnInjured, OnKilled, OnContact, ...) still fire: the binary keeps
-- CLuaBehaviour's handlers on the root.
--
-- A class with more to do each update registers its own, deriving from this one, and names
-- it (base_nextsoldier's NextSoldier):
--
--   local Base = action_registry.Get("NextBot2")
--   local Mine = action_registry.Register("Mine", {}, "NextBot2")
--   function Mine:Update(me, interval)
--       Base.Update(self, me, interval)
--       ...
--       return self:Continue()
--   end
--   ENT.Behavior = "Mine"

local Locomotion = nextsoldier.locomotion
local Action = nextsoldier.behavior.action

local Root = action_registry.Register("NextBot2", {})

-- Alive and not scrambling, its pace: the class's, slowed while it recovers from a hard
-- landing, and to its walk while its battery is exhausted; faster than its walk, a sprint, which
-- its battery pays for by the second.
function Root:Update(me, interval)
	if me:IsAlive() and not me:IsScrambling() then
		local walk = me.LocomotionDefaults.WalkSpeed
		local speed = me:CalcDesiredSpeed()
		if me:IsExhausted() then speed = math.min(speed, walk) end
		if speed > walk then me:SpendBattery("SprintCost", interval) end
		me.loco:SetDesiredSpeed(Locomotion.Recovering(speed, CurTime(), me.state.loco.impactUntil))
	end
	return self:Continue()
end

-- Its battery exhausted, it would rather retreat a while (its tactical monitor's question):
-- asked last, so what it runs answers first.
function Root:ShouldRetreat(me)
	if me:IsExhausted() then return Action.ANSWER_YES end
end

function Root:InitialContainedAction(me) return me:InitialAction() end
