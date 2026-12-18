-- NextSoldier's layer of nb2_debug, the client's half: it claims the same addon slot the server
-- did (the first vacant, both realms loading the same addons in the same order) and draws the
-- squads the server last sent (squad/sv_overlay.lua) until they go stale: a ring at each leader's
-- feet, a line from each member to its leader, its order's point, and above the leader its order,
-- its legs' mode and its strength.
local Debug = nextbot2.debug.model
local Overlay = nextsoldier.squad.overlay
local Wire = nextbot2.debug.wire
-- a client's alone: GMod's drawing is no other realm's
if not CLIENT then return end

local EVENT = "nextsoldier_squads"
local STALE = 2 -- seconds the last squads sent stay drawn without newer ones
local SQUAD_COLOR = Color (120, 200, 255)
local LEADER_RING, RING_SEGMENTS = 28, 24
local LIFT = Vector (0, 0, 8)
local POINT_RADIUS = 12
local LABEL_LIFT, LABEL_SCALE, LABEL_LINE = Vector (0, 0, 90), 0.25, 60

local squads, received = {}, -math.huge

Wire.Listen (EVENT, function (fields)
	squads, received = fields.squads, CurTime ()
end)

local function Ring (center, radius, color)
	local last
	for i = 0, RING_SEGMENTS do
		local angle = i / RING_SEGMENTS * math.pi * 2
		local point = center + Vector (math.cos (angle) * radius, math.sin (angle) * radius, 0)
		if last then render.DrawLine (last, point, color, false) end
		last = point
	end
end

local function Label (squad)
	-- upright, turned to face the viewer
	cam.Start3D2D (squad.leaderAt + LABEL_LIFT, Angle (0, EyeAngles ().y - 90, 90), LABEL_SCALE)
	for i, line in ipairs (squad.lines) do
		draw.SimpleTextOutlined (line, "DermaLarge", 0, (i - 1) * LABEL_LINE, SQUAD_COLOR, TEXT_ALIGN_CENTER,
			TEXT_ALIGN_TOP, 2, color_black)
	end
	cam.End3D2D ()
end

local function Draw ()
	if CurTime () - received > STALE then return end
	for _, squad in ipairs (squads) do
		local point = Vector (squad.point.x, squad.point.y, squad.point.z or 0)
		render.DrawWireframeSphere (point, POINT_RADIUS, 8, 8, SQUAD_COLOR, false)
		if squad.leaderAt then
			Ring (squad.leaderAt + LIFT, LEADER_RING, SQUAD_COLOR)
			for _, member in ipairs (squad.members) do
				if not member.leads then render.DrawLine (member.at + LIFT, squad.leaderAt + LIFT, SQUAD_COLOR, false) end
			end
			Label (squad)
		end
	end
end

local slot = Debug.FirstVacant ("addon", Overlay.HOLDER)
if slot then Debug.Claim (slot, Overlay.HOLDER, Overlay.LABEL, Draw) end
