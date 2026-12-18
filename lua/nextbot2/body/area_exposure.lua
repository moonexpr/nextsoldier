-- The areas an actor is exposed to and has not yet looked at, as L4D2's survivors keep them
-- (SurvivorBot::OnNavAreaChanged, LookAround): entering an area adds what is completely visible
-- from it, newest last; idle looking aims at the newest, and clears an area once it is within
-- NEAR_RANGE of the eyes, or in view (the dot from the view direction above VIEW_CONE) with the
-- head steady ClearTime(size) seconds, CLEAR_RATE a side of its area, held to CLEAR_MAX; every
-- PRUNE_INTERVAL seconds the areas no longer potentially visible from where it stands are
-- dropped. The exposed area left (ExposedArea) is the quantity pace takes as exposedArea; an actor
-- player passes it 0 for now.
--
-- Positions are { x, y, z }; an area is { id, center, size } (size: its area in square units).
local sqrt, setmetatable, ipairs = math.sqrt, setmetatable, ipairs
module ("nextbot2.body.area_exposure")

--- An area within `NEAR_RANGE` units of the eyes is cleared, one is in view where the dot product of the
--- view and the way to it is above `VIEW_CONE`, and the areas no longer visible are dropped
--- `PRUNE_INTERVAL` seconds apart.
NEAR_RANGE, VIEW_CONE, PRUNE_INTERVAL = 100, 0.8, 1
--- Clearing an area in view takes `CLEAR_RATE` seconds of steady looking a unit of its side, and at most
--- `CLEAR_MAX` seconds.
CLEAR_RATE, CLEAR_MAX = 0.005, 1

--- The nav areas an actor is exposed to and has not looked at yet, newest last. `Size ()` says how many it
--- holds: GMod's LuaJIT ignores `__len` on a table, so `#exposure` is always 0 there.
---@class nextbot2.body.area_exposure.AreaExposure
local AreaExposure = {}
AreaExposure.__index = AreaExposure
AreaExposure.__len = function (self) return #self.areas end

--- Makes an exposure that holds no area.
---@param eyeHeight number How far over an area's centre it looks, in units.
---@return nextbot2.body.area_exposure.AreaExposure exposure
function New (eyeHeight)
	return setmetatable ({ eyeHeight = eyeHeight, areas = {}, held = {}, prunedAt = nil }, AreaExposure)
end

--- How long the head holds steady on an area in view to clear it.
---@param size number The area's size, in square units.
---@return number seconds The time, at most `CLEAR_MAX`.
function ClearTime (size)
	local seconds = CLEAR_RATE * sqrt (size)
	if seconds > CLEAR_MAX then return CLEAR_MAX end
	return seconds
end

--- How many areas it holds.
---@return number count
function AreaExposure:Size () return #self.areas end

--- The area added last.
---@return table? area `{ id, center, size }`, or nil where it holds none.
function AreaExposure:NewestArea () return self.areas [#self.areas] end

--- How much area the actor is exposed to: the sizes of the areas held, summed.
---@return number size The sum, in square units.
function AreaExposure:ExposedArea ()
	local total = 0
	for _, area in ipairs (self.areas) do total = total + area.size end
	return total
end

--- Forgets every area.
---@return nil
function AreaExposure:ClearAll ()
	self.areas, self.held = {}, {}
end

--- Adds each area not held yet, newest last: what is visible from an area the actor enters.
---@param areas table[] The areas, each `{ id, center, size }`.
---@return nil
function AreaExposure:EnterArea (areas)
	for _, area in ipairs (areas) do
		if not self.held [area.id] then
			self.held [area.id] = true
			self.areas [#self.areas + 1] = area
		end
	end
end

-- Drops the areas keepArea(area) refuses, keeping the order of the rest.
local function KeepAreas (self, keepArea)
	local areas, kept = self.areas, 1
	for i = 1, #areas do
		local area = areas [i]
		if keepArea (area) then
			areas [kept], kept = area, kept + 1
		else
			self.held [area.id] = nil
		end
	end
	for i = #areas, kept, -1 do areas [i] = nil end
end

--- Drops the areas no longer visible, at most once each `PRUNE_INTERVAL` seconds.
---@param now number The time, in seconds.
---@param visible fun(id: number): boolean Whether the area of an id is visible from where the actor stands.
---@return nil
function AreaExposure:PruneHidden (now, visible)
	if self.prunedAt and now - self.prunedAt < PRUNE_INTERVAL then return end
	self.prunedAt = now
	KeepAreas (self, function (area) return visible (area.id) end)
end

-- Whether an area is seen from eye looking along view: near, or in view and looked at steadily
-- long enough for its size.
local function SeenArea (self, area, eye, view, steady)
	local dx, dy, dz = area.center.x - eye.x, area.center.y - eye.y, area.center.z + self.eyeHeight - eye.z
	local range = sqrt (dx * dx + dy * dy + dz * dz)
	if range < NEAR_RANGE then return true end
	local dot = (dx * view.x + dy * view.y + dz * view.z) / range
	return dot > VIEW_CONE and steady > ClearTime (area.size)
end

--- Where to look, and the areas looked at cleared: those near the eyes, and those in view with the head
--- steady long enough for their size.
---@param now number The time, in seconds.
---@param eye table Where the eyes are, as `{ x, y, z }`.
---@param view table The way they look, a unit vector as `{ x, y, z }`.
---@param steady number How long the head has been steady, in seconds.
---@return table? spot The point to look at, over the newest area's centre, as `{ x, y, z }`; nil where it
--- holds none.
function AreaExposure:LookAround (now, eye, view, steady)
	local newest = self.areas [#self.areas]
	if not newest then return nil end
	local spot = { x = newest.center.x, y = newest.center.y, z = newest.center.z + self.eyeHeight }
	KeepAreas (self, function (area) return not SeenArea (self, area, eye, view, steady) end)
	return spot
end
