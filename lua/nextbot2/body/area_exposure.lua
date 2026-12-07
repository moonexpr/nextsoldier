-- The areas a bot is exposed to and has not yet looked at, as L4D2's survivors keep them
-- (SurvivorBot::OnNavAreaChanged, LookAround): entering an area adds what is completely visible
-- from it, newest last; idle looking aims at the newest, and clears an area once it is within
-- NEAR_RANGE of the eyes, or in view (the dot from the view direction above VIEW_CONE) with the
-- head steady ClearTime(size) seconds, CLEAR_RATE a side of its area, held to CLEAR_MAX; every
-- PRUNE_INTERVAL seconds the areas no longer potentially visible from where it stands are
-- dropped. The exposed area left (ExposedArea) is what pace reads: a leader exposed to much walks.
--
-- Positions are { x, y, z }; an area is { id, center, size } (size: its area in square units).
--   New(eyeHeight) -> exposure, eyeHeight how far over an area's centre it looks
--   exposure:EnterArea(areas)                   adds each area not held, newest last
--   exposure:PruneHidden(now, visible)          drops the areas visible(id) refuses, PRUNE_INTERVAL
--                                               apart
--   exposure:LookAround(now, eye, view, steady) -> the spot to look at (the newest's), or nil for
--                                               none; clears what is near, or in view with the head
--                                               steady (steady seconds) long enough
--   exposure:NewestArea() -> the area added last;  exposure:ExposedArea() -> the sizes summed
--   #exposure (Size);  exposure:ClearAll()
--   ClearTime(size) -> seconds the head holds steady on an area of size to clear it
local sqrt, setmetatable, ipairs = math.sqrt, setmetatable, ipairs
module ("nextbot2.body.area_exposure")

NEAR_RANGE, VIEW_CONE, PRUNE_INTERVAL = 100, 0.8, 1
CLEAR_RATE, CLEAR_MAX = 0.005, 1

local AreaExposure = {}
AreaExposure.__index = AreaExposure
AreaExposure.__len = function (self) return #self.areas end

function New (eyeHeight)
	return setmetatable ({ eyeHeight = eyeHeight, areas = {}, held = {}, prunedAt = nil }, AreaExposure)
end

function ClearTime (size)
	local seconds = CLEAR_RATE * sqrt (size)
	if seconds > CLEAR_MAX then return CLEAR_MAX end
	return seconds
end

function AreaExposure:Size () return #self.areas end

function AreaExposure:NewestArea () return self.areas [#self.areas] end

function AreaExposure:ExposedArea ()
	local total = 0
	for _, area in ipairs (self.areas) do total = total + area.size end
	return total
end

function AreaExposure:ClearAll ()
	self.areas, self.held = {}, {}
end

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

function AreaExposure:LookAround (now, eye, view, steady)
	local newest = self.areas [#self.areas]
	if not newest then return nil end
	local spot = { x = newest.center.x, y = newest.center.y, z = newest.center.z + self.eyeHeight }
	KeepAreas (self, function (area) return not SeenArea (self, area, eye, view, steady) end)
	return spot
end
