-- How much of a threat an enemy is to a soldier or to its friend, in two tiers as L4D2's
-- survivors judge it (SurvivorIntention::IsDangerousTo, IsImmediatelyDangerousTo): DANGEROUS, it
-- will reach us (alert, or within MEDIUM_RANGE, or within FAR_RANGE with PACK_SIZE others within
-- PACK_RANGE of it; a boss anywhere within VERY_FAR); IMMEDIATE, it attacks now (within VERY_CLOSE,
-- alert and facing us in a clear line; a boss within MEDIUM_RANGE). One behind cover (no clear
-- line) is no danger yet. A soldier judges each threat for itself and for each friend, and fires
-- only on one dangerous to any of them; it is available to help (SurvivorBot::IsAvailable) when
-- not hit within HIT_GRACE, under no immediate threat and able to move.
--
--   Rate(threat) -> TIER, threat a plain table of what the host measured between one enemy and
--     one subject: range, alert (roused: fighting or aware), facing (it looks at the subject),
--     lineClear (the subject's line to it is clear), boss, packNear (other enemies within
--     PACK_RANGE of it)
--   Worst(tiers) -> the highest of a list, NONE for none
--   MoreDangerous(a, b) -> the threat of the higher tier, the nearer of a tie, or nil when
--     neither is a danger (SurvivorBehavior::SelectMoreDangerousThreat)
--   Available(situation) -> whether a soldier may go help: { hurtSince (seconds, or nil for
--     never), worst (the worst tier among its threats), canMove }
local Enum = core.enum
local ipairs = ipairs
module ("nextsoldier.behavior.danger")

TIER = Enum.New ("DangerTier", 0, { "NONE", "DANGEROUS", "IMMEDIATE" })

-- L4D2's: very close (a common in our face), sb_threat_medium_range, sb_threat_far_range,
-- sb_threat_very_far_range; a pack is iManyThreats within 250.
VERY_CLOSE, MEDIUM_RANGE, FAR_RANGE, VERY_FAR = 100, 300, 600, 1500
PACK_RANGE, PACK_SIZE = 250, 3
-- Seconds after a hit a soldier is too busy being beaten upon to help.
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

function Rate (threat)
	if not threat.lineClear then return TIER.NONE end
	if Immediate (threat) then return TIER.IMMEDIATE end
	if Dangerous (threat) then return TIER.DANGEROUS end
	return TIER.NONE
end

function Worst (tiers)
	local worst = TIER.NONE
	for _, tier in ipairs (tiers) do
		if tier > worst then worst = tier end
	end
	return worst
end

function MoreDangerous (a, b)
	local ra, rb = Rate (a), Rate (b)
	if ra == TIER.NONE and rb == TIER.NONE then return nil end
	if ra ~= rb then return ra > rb and a or b end
	return a.range <= b.range and a or b
end

function Available (situation)
	if situation.hurtSince and situation.hurtSince < HIT_GRACE then return false end
	if situation.worst == TIER.IMMEDIATE then return false end
	return situation.canMove == true
end
