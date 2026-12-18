-- MeleeInterval: a melee swing's timing and whether its blow lands, as TF2's
-- Horseless Headless Horsemann swings his axe (Source SDK 2013,
-- CHeadlessHatmanAttack): a swing starts (its gesture and sound), its blow
-- comes at the end of its windup (UpdateAxeSwing's m_axeSwingTimer), and the
-- next may start once its interval has passed (m_attackTimer). At the blow it
-- lands (AttackTarget) on a victim in reach, measured from the actor's feet to
-- the nearest point of the victim's bounds (INextBot::IsRangeLessThan), in
-- front of it within an angle that loosens as the victim gets closer, and in
-- clear sight.
--
-- Pure: base_nextbot2 measures range, facing and sight for it (sv_melee.lua).
local error, setmetatable, tostring, type = error, setmetatable, tostring, type
module ("nextbot2.body.melee_interval")

--- The refusal `New` raises for a spec it cannot take, at the start of its message, which names the
--- field.
INVALID = "InvalidMeleeInterval"

-- AttackTarget's hit angle at the edge of reach (a dot product)
--- The least facing a blow at the edge of reach needs, a dot product of the actor's forward and the way
--- to the victim.
MAX_HIT_ANGLE = 0.27
--- Within this share of its range, anything in front is hit.
CLOSE_SHARE = 0.5

--- A melee swing's timing: when a swing may start and when its blow comes.
---@class nextbot2.body.melee_interval.Interval
local Interval = {}
Interval.__index = Interval

local function Refuse (field, why, value)
	error (("%s: %s %s, got %s"):format (INVALID, field, why, tostring (value)), 3)
end

--- Makes a swing's interval. A spec with a field out of its range is refused with `INVALID`, naming
--- the field, blamed on the caller.
---@param spec table `{ range, windup, interval }`: its reach in units, above 0; the seconds from a
--- swing's start to its blow, from 0 to its interval; and the seconds from a swing's start to the
--- next's, above 0.
---@return nextbot2.body.melee_interval.Interval interval The interval, ready to swing.
function New (spec)
	if type (spec.range) ~= "number" or spec.range <= 0 then Refuse ("range", "must be above 0", spec.range) end
	if type (spec.interval) ~= "number" or spec.interval <= 0 then Refuse ("interval", "must be above 0", spec.interval) end
	if type (spec.windup) ~= "number" or spec.windup < 0 or spec.windup > spec.interval then
		Refuse ("windup", "must be from 0 to its interval", spec.windup)
	end
	return setmetatable (
		{
			range = spec.range,
			windup = spec.windup,
			interval = spec.interval,
			-- when its blow comes (nil: none coming), and when the next swing may start
			impactAt = nil,
			readyAt = nil
		}, Interval)
end

--- Whether a swing may start: its interval has passed since the last one started.
---@param now number The time, in seconds.
---@return boolean ready True where one may.
function Interval:Ready (now)
	return self.readyAt == nil or now >= self.readyAt
end

--- Starts a swing: its blow comes once its windup ends.
---@param now number The time, in seconds.
---@return nil
function Interval:Start (now)
	self.impactAt = now + self.windup
	self.readyAt = now + self.interval
end

--- Whether the blow comes now: true once, as the windup ends.
---@param now number The time, in seconds.
---@return boolean impact True the first time it is asked after the windup ends.
function Interval:Impact (now)
	if self.impactAt == nil or now < self.impactAt then return false end
	self.impactAt = nil
	return true
end

--- Whether a victim is within its reach.
---@param range number How far the victim is, from the actor's feet to the nearest point of its bounds.
---@return boolean inReach True where it is nearer than the reach.
function Interval:InReach (range)
	return range < self.range
end

--- The least facing a blow at a range needs: 0, anything in front, up to `CLOSE_SHARE` of its reach,
--- rising to `MAX_HIT_ANGLE` at its edge.
---@param range number How far the victim is.
---@return number facing The least dot product of the actor's forward and the way to the victim.
function Interval:HitAngle (range)
	local close = CLOSE_SHARE * self.range
	if range < close then return 0 end
	return (range - close) / (self.range - close) * MAX_HIT_ANGLE
end

--- Whether a blow lands: the victim is within reach, in front within its hit angle, and in clear
--- sight.
---@param range number How far the victim is.
---@param facing number The dot product of the actor's forward and the way to the victim.
---@param clear boolean Whether the actor sees the victim clearly.
---@return boolean lands True where it lands.
function Interval:Lands (range, facing, clear)
	return self:InReach (range) and facing > self:HitAngle (range) and clear
end
