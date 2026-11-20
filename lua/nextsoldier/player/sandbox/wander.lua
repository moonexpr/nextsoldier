-- A sandbox player's wander mission (nextsoldier.player.sandbox): from hiding spot to hiding
-- spot about the map, hiding a while at each. SandboxGoToHidingSpot draws a spot (not the one
-- it left, nor one it could not reach), plans a route there and walks it
-- (nextsoldier.locomotion.route_walk); there, SandboxHide crouches still for a time drawn from
-- its profile (HideMin to HideMax), then it goes on to another. A spot with no route there, or
-- a walk that stalls, is given up for another; with no spot at all it stands and looks again
-- RETRY seconds later. Each changes to the other, so the mission never ends.
local Sandbox = nextsoldier.player.sandbox
local Action = nextsoldier.behavior.action
local RouteWalk = nextsoldier.locomotion.route_walk
local Distance2D = math.geometry.Distance2D
local ipairs, next = ipairs, next
module ("nextsoldier.player.sandbox.wander")

-- With nowhere to go, how long it stands before it looks again, in seconds.
RETRY = 3
-- How near a spot, across the ground, it is there.
ARRIVE = RouteWalk.ON

local GoTo = Action.Extend ("SandboxGoToHidingSpot")
local Hide = Action.Extend ("SandboxHide")
GoToHidingSpot, HideAtSpot = GoTo, Hide

-- One of spots that keep() keeps, drawn from the world; nil for none.
local function Draw (world, spots, keep)
	local kept = {}
	for _, spot in ipairs (spots) do
		if keep (spot) then kept [#kept + 1] = spot end
	end
	if #kept == 0 then return nil end
	return kept [world.Random (1, #kept)]
end

-- The spot it goes to next: one it did not just leave and has not failed to reach; else the
-- one it left, if no other; else, all being ones it failed to reach, any (it tries them anew).
local function Pick (me)
	local world, memory = me:World (), me:Memory ()
	local spots = world.HidingSpots ()
	local spot = Draw (world, spots, function (s) return s ~= memory.last and not memory.avoid [s] end)
		or Draw (world, spots, function (s) return not memory.avoid [s] end)
	if spot or next (memory.avoid) == nil then return spot end
	memory.avoid = {}
	return Draw (world, spots, function () return true end)
end

-- Draws a spot and plans its way there: walking, it takes its first step at once; a spot with
-- no route there is given up, and another drawn at its next update; with none at all, it looks
-- again in RETRY seconds.
local function Seek (self, me)
	local spot = Pick (me)
	if not spot then
		self.retryAt = me:Now () + RETRY
		return
	end
	local pos = me:GetPos ()
	local route = me:World ().PlanRoute (pos, spot)
	if not route then
		me:Memory ().avoid [spot] = true
		return
	end
	self.spot, self.walk = spot, RouteWalk.New (route)
end

-- One step of its walk: there, it hides; else it makes for the walk's next waypoint, unless
-- the walk has stalled (no nearer its waypoint for RouteWalk.STALL_TIME, counted from the step
-- that set it), and it gives the spot up.
local function Step (self, me)
	local pos, now = me:GetPos (), me:Now ()
	if Distance2D (pos, self.spot) <= ARRIVE then
		me:StopMoving ()
		return self:ChangeTo (Hide:New ({ spot = self.spot }), "At a hiding spot")
	end
	local world = me:World ()
	local point = self.walk:Next (pos, function (p) return world.CanWalk (pos, p) end) or self.spot
	if self.walk:Stalled (pos, now) then
		me:Memory ().avoid [self.spot] = true
		self.spot, self.walk = nil, nil
		me:StopMoving ()
		return nil
	end
	me:MoveToward (point)
	return nil
end

function GoTo:OnStart (me)
	me:Crouch (false)
	Seek (self, me)
	if self.walk then return Step (self, me) or self:Continue () end
	return self:Continue ()
end

function GoTo:Update (me)
	if not self.walk and me:Now () >= (self.retryAt or 0) then
		self.retryAt = nil
		Seek (self, me)
	end
	if self.walk then return Step (self, me) or self:Continue () end
	return self:Continue ()
end

function Hide:OnStart (me)
	local profile = me.SandboxDefaults
	me:Memory ().last = self.spot
	me:StopMoving ()
	me:Crouch (true)
	self.untilTime = me:Now () + me:World ().Random (profile.HideMin, profile.HideMax)
	return self:Continue ()
end

function Hide:Update (me)
	if me:Now () >= self.untilTime then return self:ChangeTo (GoTo:New (), "Time to move") end
	return self:Continue ()
end

function Hide:OnEnd (me) me:Crouch (false) end

Sandbox.RegisterMission ("wander", function () return GoTo:New () end)
