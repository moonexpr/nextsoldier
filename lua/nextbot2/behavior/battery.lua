-- A battery: what an actor, a squad or a team has left to spend, at once its fatigue in play and
-- the budget of its costly work. Three levels keep one each: an actor's (its tactical monitor:
-- sprinting, scanning, repathing, climbs), a squad's (its effectiveness: casualties, its
-- director's commands met or failed, ambushes sprung) and a team's (its mission's performance,
-- the mode's). Clever play recharges it: a manoeuvre toward a goal made unseen, an ambush
-- sprung.
--
-- It recharges by time (recharge, per second) up to its capacity, so nothing need tick it:
-- every read brings it up to `now` first. Spent down to `empty`, it is exhausted, and stays so
-- until it has recharged to `recovered`, so what it forces (slowing down, mustering, a brief
-- retreat) ends once, not on and off at the line.
--
-- Off by default (Enable): every battery then spends and recharges nothing and is never
-- exhausted, so nothing it forces happens, at any level, while the work under it is proven
-- live. Its costs and rewards stay where they are, calls that do nothing.
local error, max, min, setmetatable, tostring = error, math.max, math.min, setmetatable, tostring
module ("nextbot2.behavior.battery")

-- Whether batteries do anything (the owner's call: off until what they drive is tested).
local enabled = false

--- Turns every battery on or off at once. While batteries are off, each spends and recharges
--- nothing and is never exhausted.
---@param on boolean True to turn them on; anything else turns them off.
---@return nil
function Enable (on) enabled = on == true end

--- Whether batteries are on.
---@return boolean on True while they are on.
function Enabled () return enabled end

--- A store of charge spent by effort and recovered by rest. It recharges with time up to its capacity,
--- and every method brings it up to the time it is given first. Spent down to `empty`, it is
--- exhausted, and it stays so until it has recharged to `recovered`.
---@class nextbot2.behavior.battery.Battery
local Battery = {}
Battery.__index = Battery

--- Makes a full battery. A spec that breaks `0 <= empty < recovered <= capacity` raises an error.
---@param spec table The battery's measures, `{ capacity, recharge, empty, recovered }`, each in its own
--- units: `capacity` (100 where it is left out), `recharge` per second (0), `empty`, the charge it
--- is exhausted at (0), and `recovered`, the charge it recovers at (its capacity).
---@return nextbot2.behavior.battery.Battery battery The battery, full.
function New (spec)
	local capacity = spec.capacity or 100
	local empty = spec.empty or 0
	local recovered = spec.recovered or capacity
	if not (capacity > 0 and empty >= 0 and empty < recovered and recovered <= capacity) then
		error ("a battery's 0 <= empty < recovered <= capacity: " .. tostring (empty) .. ", " ..
			tostring (recovered) .. ", " .. tostring (capacity), 2)
	end
	return setmetatable (
		{
			capacity = capacity,
			recharge = spec.recharge or 0,
			empty = empty,
			recovered = recovered,
			charge = capacity,
			-- the time it was last brought up to; nil before its first read
			at = nil,
			exhausted = false
		}, Battery)
end

--- Brings the battery up to a time: it recharges for the time since it was last brought up, and
--- whether it is exhausted is settled.
---@param now number|nil The time, in seconds, or nil for the time it was last brought up to.
---@return nil
function Battery:Settle (now)
	now = now or self.at
	if now == nil then return end
	if self.at ~= nil and now > self.at then
		self.charge = min (self.capacity, self.charge + self.recharge * (now - self.at))
	end
	if self.at == nil or now > self.at then self.at = now end
	if self.charge <= self.empty then
		self.exhausted = true
	elseif self.charge >= self.recovered then
		self.exhausted = false
	end
end

--- The battery's charge at a time.
---@param now number|nil The time, in seconds, or nil for the time it was last brought up to.
---@return number charge Its charge.
function Battery:Level (now)
	self:Settle (now)
	return self.charge
end

--- The battery's charge at a time as a share of its capacity.
---@param now number|nil The time, in seconds, or nil for the time it was last brought up to.
---@return number share Its charge over its capacity, from 0 to 1.
function Battery:Fraction (now) return self:Level (now) / self.capacity end

--- Spends what the battery holds of an amount.
---@param now number|nil The time, in seconds, or nil for the time it was last brought up to.
---@param amount number|nil How much to spend; nil spends nothing.
---@return number spent What it spent, 0 while batteries are off.
function Battery:Draw (now, amount)
	if not enabled then return 0 end
	self:Settle (now)
	local spent = max (0, min (amount or 0, self.charge))
	self.charge = self.charge - spent
	self:Settle (now)
	return spent
end

--- Recharges the battery by an amount, up to its capacity.
---@param now number|nil The time, in seconds, or nil for the time it was last brought up to.
---@param amount number|nil How much to recharge it by; nil recharges nothing.
---@return nil
function Battery:Reward (now, amount)
	if not enabled then return end
	self:Settle (now)
	self.charge = min (self.capacity, self.charge + max (0, amount or 0))
	self:Settle (now)
end

--- Whether the battery is spent and has not yet recovered.
---@param now number|nil The time, in seconds, or nil for the time it was last brought up to.
---@return boolean exhausted True while it is exhausted, and never while batteries are off.
function Battery:Exhausted (now)
	if not enabled then return false end
	self:Settle (now)
	return self.exhausted
end
