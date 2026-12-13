-- A walker's path cost that spreads bots over routes: CZombiePathCost's
-- preference term makes each bot favour different areas, and keeps its
-- choice for ten seconds so repaths follow the same route. A path strategy
-- (nextsoldier.locomotion.path_ground says what one is).
local cos, floor = math.cos, math.floor
local Ground = nextsoldier.locomotion.path_ground
module ("nextsoldier.locomotion.path_scatter")

local ROUTE_PERIOD = 10 -- seconds a bot keeps its preferences
local PREFERENCE_SPREAD = 50

function AreaPreference (entIndex, areaId, now)
	local timeMod = floor (now / ROUTE_PERIOD) + 1
	return 1 + PREFERENCE_SPREAD * (1 + cos (entIndex * areaId * timeMod))
end

-- The first area of a search has no from-area and no other fields, so it
-- is priced before the preference reads the area id.
function StepCost (step, limits, bot)
	if not step.hasFrom then return 0 end
	return Ground.WeightedCost (step, limits, AreaPreference (bot.entIndex, step.areaId, bot.now))
end

function WalkerModel (limits, bot)
	local model = Ground.WalkerModel (limits, bot)
	model.scatter, model.entIndex, model.now = true, bot.entIndex, bot.now
	return model
end
