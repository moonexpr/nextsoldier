-- A walker's path cost: the body CZombiePathCost and CHeadlessHatmanPathCost
-- share. A path strategy, as each of nextsoldier.locomotion.path_<name> is:
--   StepCost(step, limits, bot) -> cost or IMPASSABLE, where
--     step   = { hasFrom, traversable, ladderLength, length, centerDistance,
--                heightChange, fromCostSoFar, areaId } for the move into an area,
--     limits = the walker's (stepHeight, jumpHeight, deathDropHeight, and
--              whether it crouches and climbs ladders),
--     bot    = { entIndex, now };
--   WalkerModel(limits, bot) -> the same cost as a walker's parameters, what
--     nextsoldier.locomotion.path_walker prices a step with.
-- WeightedCost(step, limits, preference) is the body with the distance weighed
-- by a preference; StepCost uses none.
local PathWalker = nextsoldier.locomotion.path_walker
local IsWalkable = wetsands.navsearch.IsWalkable
module ("nextsoldier.locomotion.path_ground")

JUMP_PENALTY = 5 -- jumping is slower than flat ground

local IMPASSABLE = PathWalker.IMPASSABLE
local NO_PREFERENCE = 1

local function StepDistance (step)
	if step.ladderLength then return step.ladderLength end
	if step.length > 0 then return step.length end
	return step.centerDistance
end

function WeightedCost (step, limits, preference)
	if not step.hasFrom then return 0 end
	if not step.traversable then return IMPASSABLE end
	local dist = StepDistance (step)
	local deltaZ = step.heightChange
	if not IsWalkable (deltaZ, limits) then return IMPASSABLE end
	if deltaZ >= limits.stepHeight then dist = dist + JUMP_PENALTY * dist end
	return dist * preference + step.fromCostSoFar
end

function StepCost (step, limits, bot)
	return WeightedCost (step, limits, NO_PREFERENCE)
end

-- WeightedCost's walker, its jump penalty added to the distance.
function WalkerModel (limits, bot)
	return PathWalker.LimitsModel (limits, { jumpAdded = JUMP_PENALTY })
end
