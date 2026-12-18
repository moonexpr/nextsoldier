-- What a client draws of a tool's follower (its overlay, state.net.overlay): its path,
-- as its server sends it (ENT.PathMessage) each time one is planned; the way it heads,
-- an arrow at its feet; and while it travels, its goal. Drawn over the world, wherever
-- the follower is on screen or not.
local PATH_COLOR = Color (80, 220, 255)
local HEADING_COLOR = Color (255, 90, 210)
local GOAL_COLOR = Color (120, 255, 120)
-- The arrow: its length, its head's length and half width, how high over its feet.
local ARROW, HEAD, HEAD_HALF, FEET = 80, 16, 9, Vector (0, 0, 3)
local POINT_RADIUS, GOAL_RADIUS = 5, 12

-- The path last sent for each follower, by entity (gone with it).
local paths = setmetatable ({}, { __mode = "k" })

net.Receive (ENT.PathMessage, function ()
	local follower = net.ReadEntity ()
	local points = {}
	for i = 1, net.ReadUInt (11) do points [i] = net.ReadVector () end
	if IsValid (follower) then paths [follower] = points end
end)

local function DrawPath (points)
	for i, point in ipairs (points) do
		local after = points [i + 1]
		if after then render.DrawLine (point, after, PATH_COLOR, true) end
		render.DrawWireframeSphere (point, POINT_RADIUS, 5, 5, PATH_COLOR, true)
	end
end

local function DrawHeading (origin, heading)
	if heading:Length2DSqr () == 0 then return end
	local tip = origin + heading * ARROW
	local side = Vector (-heading.y, heading.x, 0) * HEAD_HALF
	render.DrawLine (origin, tip,                         HEADING_COLOR, true)
	render.DrawLine (tip,    tip - heading * HEAD + side, HEADING_COLOR, true)
	render.DrawLine (tip,    tip - heading * HEAD - side, HEADING_COLOR, true)
end

--- Draws a tool's follower's overlay over the world: its path as the server last sent it, the way it
--- heads as an arrow at its feet, and its goal while it travels. A follower showing no overlay draws
--- nothing. It is the client's.
---@return nil
function ENT:DrawOverlay ()
	local nw = self.state.net
	if not nw.overlay then return end
	DrawPath (paths [self] or {})
	DrawHeading (self:GetPos () + FEET, nw.heading)
	if nw.behavior == "Travel" then render.DrawWireframeSphere (nw.goal, GOAL_RADIUS, 8, 8, GOAL_COLOR, true) end
end

local CLASS = "npc_pathfollower"

hook.Add ("PostDrawTranslucentRenderables", "nextsoldier.pathfollower", function (depth, skybox)
	if depth or skybox then return end
	for _, follower in ipairs (ents.FindByClass (CLASS)) do
		if follower.state then follower:DrawOverlay () end
	end
end)
