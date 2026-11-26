-- MeleeInterval: a melee swing's timing and whether its blow lands, as TF2's
-- Horseless Headless Horsemann swings his axe (Source SDK 2013,
-- CHeadlessHatmanAttack): a swing starts (its gesture and sound), its blow
-- comes at the end of its windup (UpdateAxeSwing's m_axeSwingTimer), and the
-- next may start once its interval has passed (m_attackTimer). At the blow it
-- lands (AttackTarget) on a victim in reach, measured from the bot's feet to
-- the nearest point of the victim's bounds (INextBot::IsRangeLessThan), in
-- front of it within an angle that loosens as the victim gets closer, and in
-- clear sight.
--
--   New{ range, windup, interval } -> a swing's interval (seconds; windup no
--     longer than interval); refused with INVALID, naming the field
--   :Ready(now) -> whether a swing may start; :Start(now) starts one
--   :Impact(now) -> true once, as its windup ends
--   :InReach(range) -> range nearer than its own
--   :HitAngle(range) -> the least facing (forward . toward the victim) a blow
--     at range needs: 0 (anything in front) up to half its range, rising to
--     MAX_HIT_ANGLE at its edge
--   :Lands(range, facing, clear) -> whether a blow lands
--
-- Pure: base_nextbot2 measures range, facing and sight for it (sv_melee.lua).
local error, setmetatable, tostring, type = error, setmetatable, tostring, type
module ("nextsoldier.body.melee_interval")

INVALID = "InvalidMeleeInterval"

-- AttackTarget's hit angle at the edge of reach (a dot product)
MAX_HIT_ANGLE = 0.27
-- within this share of its range, anything in front is hit
CLOSE_SHARE = 0.5

local Interval = {}
Interval.__index = Interval

local function Refuse (field, why, value)
	error (("%s: %s %s, got %s"):format (INVALID, field, why, tostring (value)), 3)
end

function New (spec)
	if type (spec.range) ~= "number" or spec.range <= 0 then Refuse ("range", "must be above 0", spec.range) end
	if type (spec.interval) ~= "number" or spec.interval <= 0 then Refuse ("interval", "must be above 0", spec.interval) end
	if type (spec.windup) ~= "number" or spec.windup < 0 or spec.windup > spec.interval then
		Refuse ("windup", "must be from 0 to its interval", spec.windup)
	end
	return setmetatable ({
		range = spec.range,
		windup = spec.windup,
		interval = spec.interval,
		-- when its blow comes (nil: none coming), and when the next swing may start
		impactAt = nil,
		readyAt = nil,
	}, Interval)
end

function Interval:Ready (now)
	return self.readyAt == nil or now >= self.readyAt
end

function Interval:Start (now)
	self.impactAt = now + self.windup
	self.readyAt = now + self.interval
end

function Interval:Impact (now)
	if self.impactAt == nil or now < self.impactAt then return false end
	self.impactAt = nil
	return true
end

function Interval:InReach (range)
	return range < self.range
end

function Interval:HitAngle (range)
	local close = CLOSE_SHARE * self.range
	if range < close then return 0 end
	return (range - close) / (self.range - close) * MAX_HIT_ANGLE
end

function Interval:Lands (range, facing, clear)
	return self:InReach (range) and facing > self:HitAngle (range) and clear
end
