-- A walker's path cost that spreads actors over routes: CZombiePathCost's
-- preference term makes each actor favour different areas, and keeps its
-- choice for ten seconds so repaths follow the same route. A path strategy,
-- as nextsoldier.locomotion.path_ground is.
local cos, floor = math.cos, math.floor
local Ground = nextsoldier.locomotion.path_ground
module ("nextsoldier.locomotion.path_scatter")

local ROUTE_PERIOD = 10 -- seconds an actor keeps its preferences
local PREFERENCE_SPREAD = 50

--- An actor's preference for an area, by which the area's distance is multiplied: from 1 to 101, the
--- same for ten seconds at a time.
---@param entIndex number The actor's entity index.
---@param areaId number The area's id.
---@param now number The time, in seconds.
---@return number preference The preference; lower is favoured.
function AreaPreference (entIndex, areaId, now)
	local timeMod = floor (now / ROUTE_PERIOD) + 1
	return 1 + PREFERENCE_SPREAD * (1 + cos (entIndex * areaId * timeMod))
end

-- The first area of a search has no from-area and no other fields, so it
-- is priced before the preference reads the area id.
--- The cost of a step, or impassable, its distance weighed by the actor's preference for the area.
---@param step table The move into an area: `{ hasFrom, traversable, ladderLength, length,
--- centerDistance, heightChange, fromCostSoFar, areaId }`.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param bot table `{ entIndex, now }`: the actor whose preferences weigh the step.
---@return number cost The cost, the cost so far included, or `path_walker.IMPASSABLE`.
function StepCost (step, limits, bot)
	if not step.hasFrom then return 0 end
	return Ground.WeightedCost (step, limits, AreaPreference (bot.entIndex, step.areaId, bot.now))
end

--- The same cost as a walker model.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param bot table `{ entIndex, now }`: the actor whose preferences weigh each step.
---@return table model The walker model, for `path_walker.New`.
function WalkerModel (limits, bot)
	local model = Ground.WalkerModel (limits, bot)
	model.scatter, model.entIndex, model.now = true, bot.entIndex, bot.now
	return model
end
