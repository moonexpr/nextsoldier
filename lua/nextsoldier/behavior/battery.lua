-- A battery: what an actor, a squad or a team has left to spend, at once its fatigue in play and
-- the budget of its costly work. Three levels keep one each: an actor's (its tactical monitor:
-- sprinting, scanning, repathing, scrambles), a squad's (its effectiveness: casualties, its
-- director's commands met or failed, ambushes sprung) and a team's (its mission's performance,
-- the mode's). Clever play recharges it: a manoeuvre toward a goal made unseen, an ambush
-- sprung.
--
-- It recharges by time (recharge, per second) up to its capacity, so nothing need tick it:
-- every read brings it up to `now` first. Spent down to `empty`, it is exhausted, and stays so
-- until it has recharged to `recovered`, so what it forces (slowing down, mustering, a brief
-- retreat) ends once, not on and off at the line.
--
--   New{ capacity, recharge, empty, recovered }   full; all in its own units (seconds for time)
--   battery:Level(now)          its charge now
--   battery:Fraction(now)       its charge as a share of its capacity, 0 to 1
--   battery:Draw(now, amount)   spends what it can of amount; what it spent
--   battery:Reward(now, amount) recharges by amount, up to its capacity
--   battery:Exhausted(now)      whether it is spent and not yet recovered
--
-- `now` may be nil, for a draw with no clock to hand (a casualty told without its time): it is
-- then the time it was last brought up to.
--
-- Off by default (Enable): every battery then spends and recharges nothing and is never
-- exhausted, so nothing it forces happens, at any level, while the work under it is proven
-- live. Its costs and rewards stay where they are, calls that do nothing.
--
--   Enable(on), Enabled()       batteries on or off, for every battery at once
local error, max, min, setmetatable, tostring = error, math.max, math.min, setmetatable, tostring
module ("nextsoldier.behavior.battery")

-- Whether batteries do anything (the owner's call: off until what they drive is tested).
local enabled = false

function Enable (on) enabled = on == true end
function Enabled () return enabled end

local Battery = {}
Battery.__index = Battery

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

-- Brought up to now: recharged for the time since, and its exhaustion settled.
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

function Battery:Level (now)
	self:Settle (now)
	return self.charge
end

function Battery:Fraction (now) return self:Level (now) / self.capacity end

function Battery:Draw (now, amount)
	if not enabled then return 0 end
	self:Settle (now)
	local spent = max (0, min (amount or 0, self.charge))
	self.charge = self.charge - spent
	self:Settle (now)
	return spent
end

function Battery:Reward (now, amount)
	if not enabled then return end
	self:Settle (now)
	self.charge = min (self.capacity, self.charge + max (0, amount or 0))
	self:Settle (now)
end

function Battery:Exhausted (now)
	if not enabled then return false end
	self:Settle (now)
	return self.exhausted
end
