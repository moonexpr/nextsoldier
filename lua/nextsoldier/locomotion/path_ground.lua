-- A walker's path cost: the body CZombiePathCost and CHeadlessHatmanPathCost
-- share. A path strategy, as each of nextsoldier.locomotion.path_<name> is: a
-- StepCost, a step's cost in Lua, and a WalkerModel, the same cost as the
-- parameters nextsoldier.locomotion.path_walker prices a step with.
local PathWalker = nextsoldier.locomotion.path_walker
local IsWalkable = graph.meshsearch.IsWalkable
module ("nextsoldier.locomotion.path_ground")

--- What a jump adds to a step's cost, as a multiple of its distance: a jump is slower than flat
--- ground.
JUMP_PENALTY = 5 -- jumping is slower than flat ground

local IMPASSABLE = PathWalker.IMPASSABLE
local NO_PREFERENCE = 1

local function StepDistance (step)
	if step.ladderLength then return step.ladderLength end
	if step.length > 0 then return step.length end
	return step.centerDistance
end

--- The cost of a step with its distance weighed by a preference, or impassable. A step up as high as
--- `limits.stepHeight` is a jump, its distance raised by `JUMP_PENALTY` times itself.
---@param step table The move into an area: `{ hasFrom, traversable, ladderLength, length,
--- centerDistance, heightChange, fromCostSoFar, areaId }`.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param preference number What the step's distance is multiplied by.
---@return number cost The cost, the cost so far included, or `path_walker.IMPASSABLE`.
function WeightedCost (step, limits, preference)
	if not step.hasFrom then return 0 end
	if not step.traversable then return IMPASSABLE end
	local dist = StepDistance (step)
	local deltaZ = step.heightChange
	if not IsWalkable (deltaZ, limits) then return IMPASSABLE end
	if deltaZ >= limits.stepHeight then dist = dist + JUMP_PENALTY * dist end
	return dist * preference + step.fromCostSoFar
end

--- The cost of a step, or impassable, weighed by no preference.
---@param step table The move into an area: `{ hasFrom, traversable, ladderLength, length,
--- centerDistance, heightChange, fromCostSoFar, areaId }`.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param bot table `{ entIndex, now }`, which this strategy does not read.
---@return number cost The cost, the cost so far included, or `path_walker.IMPASSABLE`.
function StepCost (step, limits, bot)
	return WeightedCost (step, limits, NO_PREFERENCE)
end

--- The same cost as a walker model, its jump penalty added to the distance.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param bot table `{ entIndex, now }`, which this strategy does not read.
---@return table model The walker model, for `path_walker.New`.
function WalkerModel (limits, bot)
	return PathWalker.LimitsModel (limits, { jumpAdded = JUMP_PENALTY })
end
