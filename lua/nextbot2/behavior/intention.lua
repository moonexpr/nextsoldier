-- What a soldier with an enemy does about it: base_nextsoldier's intention
-- (TF2's IIntention), its decisions as plain values.
local error, ipairs, type = error, ipairs, type
module ("nextbot2.behavior.intention")

--- What an actor does about an enemy at a distance: chase one farther than its reach, avoid one nearer
--- than its avoid range, or hold where it is.
CHASE, AVOID, HOLD = "chase", "avoid", "hold"
--- How an actor attacks an enemy: with a melee weapon, or with a gun.
MELEE, RANGED = "melee", "ranged"

--- Makes the ranges an actor decides by, once, from its class's `ReachEnemyRange`, `AvoidEnemyRange`,
--- `RangeAttackRange` and `MeleeAttackRange`. A range that is no number raises an error.
---@param spec table The ranges, `{ reach, avoid, range, melee }`, each a distance.
---@return table ranges The ranges, by the same keys.
function Ranges (spec)
	for _, key in ipairs ({ "reach", "avoid", "range", "melee" }) do
		if type (spec [key]) ~= "number" then error ("ranges need a number " .. key, 2) end
	end
	return { reach = spec.reach, avoid = spec.avoid, range = spec.range, melee = spec.melee }
end

--- What an actor does about an enemy at a distance, which decides the hook it raises (`OnChaseEnemy`,
--- `OnAvoidEnemy` or `OnIdleEnemy`).
---@param distance number How far away the enemy is.
---@param ranges table The actor's ranges, as `Ranges` makes them.
---@return string stage `CHASE` beyond its reach, `AVOID` within its avoid range, and `HOLD` between.
function Stage (distance, ranges)
	if distance > ranges.reach then return CHASE end
	if distance < ranges.avoid then return AVOID end
	return HOLD
end

--- How an actor attacks an enemy at a distance, if at all. Only an enemy in sight is attacked.
---@param distance number How far away the enemy is.
---@param ranges table The actor's ranges, as `Ranges` makes them.
---@param visible boolean Whether the actor sees the enemy.
---@param melee boolean Whether the actor holds a melee weapon.
---@return string|nil attack `MELEE` within melee reach of a melee weapon, `RANGED` within range of a
--- gun, and nil otherwise.
function Attack (distance, ranges, visible, melee)
	if not visible then return nil end
	if melee then
		if distance <= ranges.melee then return MELEE end
		return nil
	end
	if distance <= ranges.range then return RANGED end
	return nil
end
