-- The base's own helpers, on both realms: what DrGBase's soldiers called as
-- Timer, TraceHull and TraceLine (DrGBase's names, which the base dropped), named apart
-- with a leading _ as the base's, not the interface's.

-- Its hull standing (half its width, its height): DrGBase's soldiers' size,
-- which the war's routes and posts were tuned against.
local HULL_MINS, HULL_MAXS = Vector(-10, -10, 0), Vector(10, 10, 72)

-- Its hull standing: its profile's (its half width and height, as DrGBase's
-- CollisionBounds), else a player's.
function ENT:_Hull()
	local bounds = self.BodyDefaults.CollisionBounds
	if not bounds then return HULL_MINS, HULL_MAXS end
	return Vector(-bounds.x, -bounds.y, 0), Vector(bounds.x, bounds.y, bounds.z)
end

-- fn(self, ...) after delay seconds, while it is valid.
function ENT:_Timer(delay, fn, ...)
	local args = { ... }
	timer.Simple(delay, function() if IsValid(self) then fn(self, unpack(args)) end end)
end

-- A hull or line from data.start (else where it stands) along offset, its
-- standing hull, solid mask and itself filtered unless data says.
function ENT:_TraceHull(offset, data)
	data = data or {}
	local start = data.start or self:GetPos()
	local mins, maxs = self:_Hull()
	return util.TraceHull({ start = start, endpos = start + offset, mins = data.mins or mins,
		maxs = data.maxs or maxs, mask = data.mask or self:GetSolidMask(), filter = data.filter or self })
end

function ENT:_TraceLine(offset, data)
	data = data or {}
	local start = data.start or self:GetPos()
	return util.TraceLine({ start = start, endpos = start + offset, mask = data.mask or self:GetSolidMask(),
		filter = data.filter or self })
end
