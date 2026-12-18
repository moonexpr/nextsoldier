-- How much of a threat an enemy is to a soldier or to its friend, in two tiers as L4D2's
-- survivors judge it (SurvivorIntention::IsDangerousTo, IsImmediatelyDangerousTo): DANGEROUS, it
-- will reach us (alert, or within MEDIUM_RANGE, or within FAR_RANGE with PACK_SIZE others within
-- PACK_RANGE of it; a boss anywhere within VERY_FAR); IMMEDIATE, it attacks now (within VERY_CLOSE,
-- alert and facing us in a clear line; a boss within MEDIUM_RANGE). One behind cover (no clear
-- line) is no danger yet. A soldier judges each threat for itself and for each friend, and fires
-- only on one dangerous to any of them; it is available to help (SurvivorBot::IsAvailable) when
-- not hit within HIT_GRACE, under no immediate threat and able to move.
local Enum = core.enum
local ipairs = ipairs
module ("nextsoldier.behavior.danger")

--- The tiers of danger, a `core.enum` from 0 in rising order: `NONE`, `DANGEROUS` and `IMMEDIATE`.
---@type table
TIER = Enum.New ("DangerTier", 0, { "NONE", "DANGEROUS", "IMMEDIATE" })

--- The ranges a threat is rated by, in units. Within `VERY_CLOSE` an alert enemy facing its subject
--- in a clear line is immediate; within `MEDIUM_RANGE` an enemy is dangerous and a boss immediate;
--- within `FAR_RANGE` an enemy with a pack near it is dangerous; within `VERY_FAR` a boss is dangerous.
--- A pack is `PACK_SIZE` other enemies within `PACK_RANGE` of it.
-- L4D2's: very close (a common in our face), sb_threat_medium_range, sb_threat_far_range,
-- sb_threat_very_far_range; a pack is iManyThreats within 250.
VERY_CLOSE, MEDIUM_RANGE, FAR_RANGE, VERY_FAR = 100, 300, 600, 1500
PACK_RANGE, PACK_SIZE = 250, 3
--- How long, in seconds, a soldier hit is too busy being beaten upon to help.
HIT_GRACE = 1

local function Dangerous (threat)
	if threat.boss then return threat.range < VERY_FAR end
	if threat.alert then return true end
	if threat.range < MEDIUM_RANGE then return true end
	return threat.range < FAR_RANGE and threat.packNear >= PACK_SIZE
end

local function Immediate (threat)
	if threat.boss then return threat.range < MEDIUM_RANGE end
	return threat.range < VERY_CLOSE and threat.alert and threat.facing
end

--- Rates a threat to one subject. One behind cover, with no clear line, is no danger yet.
---@param threat table What the host measured between one enemy and one subject, `{ range, alert, facing,
--- lineClear, boss, packNear }`: how far it is, whether it is roused (fighting or aware), whether it
--- looks at the subject, whether the subject's line to it is clear, whether it is a boss, and how many
--- other enemies are within `PACK_RANGE` of it.
---@return number tier Its tier, one of `TIER`.
function Rate (threat)
	if not threat.lineClear then return TIER.NONE end
	if Immediate (threat) then return TIER.IMMEDIATE end
	if Dangerous (threat) then return TIER.DANGEROUS end
	return TIER.NONE
end

--- The highest of a list of tiers.
---@param tiers table The tiers, a list of `TIER` numbers.
---@return number tier The highest, or `TIER.NONE` for an empty list.
function Worst (tiers)
	local worst = TIER.NONE
	for _, tier in ipairs (tiers) do
		if tier > worst then worst = tier end
	end
	return worst
end

--- The more dangerous of two threats, after `SurvivorBehavior::SelectMoreDangerousThreat`: the one of
--- the higher tier, or the nearer of a tie.
---@param a table A threat, as `Rate` takes it.
---@param b table Another threat.
---@return table|nil threat The more dangerous, or nil where neither is a danger.
function MoreDangerous (a, b)
	local ra, rb = Rate (a), Rate (b)
	if ra == TIER.NONE and rb == TIER.NONE then return nil end
	if ra ~= rb then return ra > rb and a or b end
	return a.range <= b.range and a or b
end

--- Whether a soldier may go and help a friend, after `SurvivorBot::IsAvailable`: not hit within
--- `HIT_GRACE`, under no immediate threat, and able to move.
---@param situation table `{ hurtSince, worst, canMove }`: the seconds since it was last hurt, or nil
--- for never; the worst tier among its threats; and whether it can move.
---@return boolean available True where it may.
function Available (situation)
	if situation.hurtSince and situation.hurtSince < HIT_GRACE then return false end
	if situation.worst == TIER.IMMEDIATE then return false end
	return situation.canMove == true
end
