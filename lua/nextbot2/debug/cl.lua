-- The NextBot debug layer's view (nextbot2.debug), after Sandcastle's wetsands
-- (features/nbdebug/cl.lua, cl_marks.lua, aiwar_overlay.lua's layout): it
-- draws what the controller (sv.lua) sends for nb2_debug's layers.
-- Lines and areas in the world after the translucent renderables: PATH (each
-- leg in its move's colour, the goal a sphere, green if reached), COST (the
-- selected actor's explored areas by cost), NAV (the areas near it), NOTES (the
-- annotations near it, each a sphere of its radius in its kind's colour, dim where it binds
-- another actor, and the areas they brief it outlined by why: the model's Annotations), MARKS
-- (where something stepped in on it), each custom slot a library claimed (GAME1, ADDON1 to
-- ADDON3: its own drawer, nextbot2.debug.model's Claim) and the selection's ring. Then in
-- HUDPaint one box per actor above its head with every layer's lines for it
-- (BEHAVIOR: its action stack and recent changes), laid out so none covers
-- another, and the labels. Needs no developer mode.
local Debug = nextbot2.debug.model

local NO_SELECTION = Debug.NO_SELECTION
local CORNERS = 4

local STALE = 2 -- seconds a periodic snapshot stays drawn without a newer one
local BOX_MARGIN = 8 -- a box's anchor above the actor's bounding box
local BOX_PADDING, BOX_LINE_GAP, BOX_GAP = 6, 1, 4
local BOX_BACKGROUND = Color(24, 24, 28)
local NPC_COLOR = Color(255, 190, 40)
local SELECTED_COLOR = Color(90, 230, 120)
local COST_LIFT, NAV_LIFT = Vector(0, 0, 2), Vector(0, 0, 3)
local COST_FILL_ALPHA = 60
local COST_TEXT_DISTANCE = 400
local NAV_COLOR = Color(220, 220, 220)
local NOTES_LIFT, NOTE_LABEL_LIFT = Vector(0, 0, 4), Vector(0, 0, 24)
local NOTE_UNBOUND_ALPHA = 70
local NOTE_SPHERE_DETAIL = 12
local GOAL_RADIUS = 12
local GOAL_REACHED_COLOR, GOAL_SHORT_COLOR = Color(90, 230, 120), Color(255, 60, 60)
local NODE_TICK = Vector(0, 0, 8)
local SELECT_RING_RADIUS, SELECT_RING_SEGMENTS = 25, 24
local SELECT_RING_LIFT = Vector(0, 0, 5)
local LABEL_OUTLINE = 2

local MARK_COLOR = Color(255, 70, 200)
local MARK_LIFT = Vector(0, 0, 40) -- the arrow at chest height
local MARK_LABEL_LIFT = Vector(0, 0, 80)
local MARK_POST = Vector(0, 0, 72) -- the post standing where it was
local MARK_HEAD = 16 -- the arrowhead's length
local UP = Vector(0, 0, 1)

surface.CreateFont("NextBot2DebugHeading", { font = "Tahoma", size = 15, weight = 800 })
surface.CreateFont("NextBot2DebugDetail", { font = "Tahoma", size = 13, weight = 500 })
surface.CreateFont("NextBot2DebugLabel", { font = "Tahoma", size = 15, weight = 800 })

local function ToColor(rgb, alpha)
	return Color(rgb[1], rgb[2], rgb[3], alpha)
end

local MOVE_COLOR = {}
for move, rgb in pairs(Debug.MOVE_COLORS) do MOVE_COLOR[move] = ToColor(rgb) end

local view = {
	layers = {},
	selected = NO_SELECTION,
	paths = {}, -- entity index -> the last path the server reported
	cost = nil, -- the selected actor's explored areas
	behavior = {}, -- entity index -> lines
	behaviorReceived = -math.huge,
	nav = {},
	navReceived = -math.huge,
	notes = { notes = {}, areas = {} }, -- the selected actor's, as the model decided
	notesReceived = -math.huge,
	vision = {}, -- each actor's sight, as last sent
	visionReceived = -math.huge,
	lookAt = {}, -- each actor's attention, as last sent
	lookAtReceived = -math.huge,
	marks = {},
}

local function Live(received)
	return CurTime() - received < STALE
end

local function Lifted(corners, lift)
	local lifted = {}
	for i = 1, CORNERS do lifted[i] = corners[i] + lift end
	return lifted
end

local function Center(corners)
	return (corners[1] + corners[2] + corners[3] + corners[4]) / CORNERS
end

local Listen = nextbot2.debug.wire.Listen

Listen("state", function(fields)
	local layers = {}
	for _, name in ipairs(fields.layers) do layers[name] = true end
	view.layers = layers
	view.selected = fields.selected
	-- the server resends what the new view needs
	view.paths, view.cost, view.behavior, view.nav, view.vision, view.lookAt = {}, nil, {}, {}, {}, {}
	view.notes = { notes = {}, areas = {} }
	-- the context menu (cl_menu.lua) checks the layers on and the actor selected
	hook.Run("NextBot2DebugState", layers, fields.selected)
end)

Listen("path", function(fields)
	view.paths[fields.index] = fields
end)

Listen("cost", function(fields)
	local cost = { index = fields.index, total = fields.total, areas = {} }
	for i, sent in ipairs(fields.areas) do
		local area = { id = sent.id, cost = sent.cost, impassable = sent.impassable, corners = Lifted(sent.corners, COST_LIFT) }
		area.center = Center(area.corners)
		cost.areas[i] = area
	end
	cost.lo, cost.hi = Debug.CostRange(cost.areas)
	for _, area in ipairs(cost.areas) do
		local rgb = Debug.IMPASSABLE_COLOR
		if not area.impassable then rgb = { Debug.CostColor(area.cost, cost.lo, cost.hi) } end
		area.outline, area.fill = ToColor(rgb), ToColor(rgb, COST_FILL_ALPHA)
		area.text = area.impassable and "impassable" or tostring(math.Round(area.cost))
	end
	view.cost = cost
end)

Listen("behavior", function(fields)
	local behavior = {}
	for _, npc in ipairs(fields.npcs) do behavior[npc.index] = npc.lines end
	view.behavior, view.behaviorReceived = behavior, CurTime()
end)

Listen("nav", function(fields)
	local nav = {}
	for i, area in ipairs(fields.areas) do
		local corners = Lifted(area.corners, NAV_LIFT)
		nav[i] = { corners = corners, center = Center(corners), label = Debug.NavLabel(area.id, area.attributes) }
	end
	view.nav, view.navReceived = nav, CurTime()
end)

Listen("notes", function(fields)
	local notes, areas = {}, {}
	for i, note in ipairs(fields.notes) do
		local alpha = note.binds and 255 or NOTE_UNBOUND_ALPHA
		local color = ToColor(Debug.NOTE_COLORS[note.kind], alpha)
		notes[i] = { pos = note.pos, radius = note.radius, color = color, label = Debug.NoteLabel(note) }
	end
	for i, area in ipairs(fields.areas) do
		local corners = Lifted(area.corners, NOTES_LIFT)
		local color = ToColor(Debug.BRIEF_COLORS[area.brief])
		areas[i] = { corners = corners, center = Center(corners), color = color, label = Debug.BriefLabel(area) }
	end
	view.notes, view.notesReceived = { notes = notes, areas = areas }, CurTime()
end)

Listen("vision", function(fields)
	view.vision, view.visionReceived = fields.npcs, CurTime()
end)

Listen("look_at", function(fields)
	view.lookAt, view.lookAtReceived = fields.npcs, CurTime()
end)

Listen("npc_removed", function(fields)
	local index = fields.index
	view.paths[index], view.behavior[index] = nil, nil
	if view.cost and view.cost.index == index then view.cost = nil end
	if view.selected == index then
		view.selected, view.nav, view.notes = NO_SELECTION, {}, { notes = {}, areas = {} }
		hook.Run("NextBot2DebugState", view.layers, view.selected)
	end
end)

Listen("mark", function(fields)
	view.marks[#view.marks + 1] = { line = Debug.MarkLine(fields), from = fields.from, to = fields.to, at = CurTime() }
end)

-------------------------------------------------------------------------------
-- The world pass

local function DrawPath(path)
	local points = path.points
	cam.IgnoreZ(true)
	for i = 1, #points do
		local point = points[i]
		local color = MOVE_COLOR[point.move]
		render.DrawLine(point.pos, point.pos + NODE_TICK, color, false)
		if points[i + 1] then render.DrawLine(point.pos, points[i + 1].pos, color, false) end
	end
	render.DrawWireframeSphere(path.goal, GOAL_RADIUS, 8, 8, path.found and GOAL_REACHED_COLOR or GOAL_SHORT_COLOR, false)
	cam.IgnoreZ(false)
end

local function Outline(corners, color)
	for i = 1, CORNERS do render.DrawLine(corners[i], corners[i % CORNERS + 1], color, false) end
end

local function DrawCost(cost)
	render.SetColorMaterial()
	for _, area in ipairs(cost.areas) do
		local c = area.corners
		render.DrawQuad(c[1], c[2], c[3], c[4], area.fill)
		render.DrawQuad(c[4], c[3], c[2], c[1], area.fill)
		Outline(c, area.outline)
	end
end

local function DrawNav(nav)
	for _, area in ipairs(nav) do Outline(area.corners, NAV_COLOR) end
end

local function DrawNotes(notes)
	for _, note in ipairs(notes.notes) do
		render.DrawWireframeSphere(note.pos, note.radius, NOTE_SPHERE_DETAIL, NOTE_SPHERE_DETAIL, note.color, false)
	end
	for _, area in ipairs(notes.areas) do Outline(area.corners, area.color) end
end

local function MarkColor(alpha)
	return Color(MARK_COLOR.r, MARK_COLOR.g, MARK_COLOR.b, math.floor(255 * alpha))
end

-- The marks still drawn at now, each with its alpha; the expired dropped.
local function LiveMarks(now)
	local live = {}
	for _, mark in ipairs(view.marks) do
		local alpha = Debug.MarkAlpha(now - mark.at)
		if alpha then
			mark.alpha = alpha
			live[#live + 1] = mark
		end
	end
	view.marks = live
	return live
end

-- A post where it was, and an arrow to where it was sent.
local function DrawMarks(now)
	for _, mark in ipairs(LiveMarks(now)) do
		local color = MarkColor(mark.alpha)
		render.DrawLine(mark.from, mark.from + MARK_POST, color, false)
		if mark.to then
			local a, b = mark.from + MARK_LIFT, mark.to + MARK_LIFT
			render.DrawLine(a, b, color, false)
			local back = (a - b):GetNormalized() * MARK_HEAD
			local side = back:Cross(UP):GetNormalized() * (MARK_HEAD / 2)
			render.DrawLine(b, b + back + side, color, false)
			render.DrawLine(b, b + back - side, color, false)
		end
	end
end

-- VISION: its field of view from its eyes (an arc between its two edges), the
-- ring within which it notices whatever stands there, a line to each body near
-- it (bright while in sight, dim while not, brightest once recognized) and to
-- its enemy, with a sphere where it believes the enemy is.
local CONE_COLOR = Color(80, 180, 255)
local NOTICE_COLOR = Color(80, 180, 255, 90)
local SEEN_COLOR, RECOGNIZED_COLOR, UNSEEN_COLOR = Color(90, 220, 90), Color(160, 255, 160), Color(140, 140, 140, 90)
local ENEMY_COLOR, ESTIMATE_COLOR = Color(255, 60, 60), Color(255, 170, 40)
local ARC_SEGMENTS, ESTIMATE_RADIUS = 12, 8

local function ToVector(point)
	return Vector(point.x, point.y, point.z)
end

local function Ring(center, radius, color)
	local last
	for i = 0, ARC_SEGMENTS * 2 do
		local angle = i / (ARC_SEGMENTS * 2) * math.pi * 2
		local point = center + Vector(math.cos(angle) * radius, math.sin(angle) * radius, 0)
		if last then render.DrawLine(last, point, color, false) end
		last = point
	end
end

local function SightingColor(sighting)
	if sighting.recognized then return RECOGNIZED_COLOR end
	return sighting.visible and SEEN_COLOR or UNSEEN_COLOR
end

local function DrawVision(item)
	local eyes = item.eyes
	local left, right = Debug.ConeEdges(eyes, item.yaw, item.fov, Debug.CONE_LENGTH)
	render.DrawLine(eyes, ToVector(left), CONE_COLOR, false)
	render.DrawLine(eyes, ToVector(right), CONE_COLOR, false)
	local last
	for i = 0, ARC_SEGMENTS do
		local edge = Debug.ConeEdges(eyes, item.yaw - item.fov / 2 + item.fov * i / ARC_SEGMENTS, 0, Debug.CONE_LENGTH)
		local point = ToVector(edge)
		if last then render.DrawLine(last, point, CONE_COLOR, false) end
		last = point
	end
	if item.notice > 0 then Ring(eyes, item.notice, NOTICE_COLOR) end
	for _, sighting in ipairs(item.sightings) do
		render.DrawLine(eyes, sighting.pos, SightingColor(sighting), false)
	end
	local enemy = item.enemy
	if enemy then
		render.DrawLine(eyes, enemy.pos, ENEMY_COLOR, false)
		if enemy.estimate then
			render.DrawLine(enemy.pos, enemy.estimate, ESTIMATE_COLOR, false)
			render.DrawWireframeSphere(enemy.estimate, ESTIMATE_RADIUS, 6, 6, ESTIMATE_COLOR, false)
		end
	end
end

-- LOOK_AT: a line from its eyes to its attention's focus, a sphere there, red
-- while its head snaps to it (urgent).
local LOOK_COLOR, URGENT_COLOR = Color(255, 230, 60), Color(255, 90, 40)
local FOCUS_RADIUS = 6

local function DrawLookAt(item)
	if not item.looking then return end
	local color = item.urgent and URGENT_COLOR or LOOK_COLOR
	render.DrawLine(item.eyes, item.point, color, false)
	render.DrawWireframeSphere(item.point, FOCUS_RADIUS, 6, 6, color, false)
end

-- nb_select's green circle at the selected actor's feet.
local function DrawSelection(ent)
	local center, last = ent:GetPos() + SELECT_RING_LIFT, nil
	for i = 0, SELECT_RING_SEGMENTS do
		local angle = i / SELECT_RING_SEGMENTS * math.pi * 2
		local point = center + Vector(math.cos(angle) * SELECT_RING_RADIUS, math.sin(angle) * SELECT_RING_RADIUS, 0)
		if last then render.DrawLine(last, point, SELECTED_COLOR, false) end
		last = point
	end
end

hook.Add("PostDrawTranslucentRenderables", "nextbot2.debug", function(_, skybox)
	if skybox then return end
	if view.layers[Debug.COST] and view.cost then DrawCost(view.cost) end
	if view.layers[Debug.NAV] and Live(view.navReceived) then DrawNav(view.nav) end
	if view.layers[Debug.NOTES] and Live(view.notesReceived) then DrawNotes(view.notes) end
	if view.layers[Debug.MARKS] then DrawMarks(CurTime()) end
	if view.layers[Debug.PATH] then
		for _, path in pairs(view.paths) do DrawPath(path) end
	end
	if view.layers[Debug.VISION] and Live(view.visionReceived) then
		for _, item in ipairs(view.vision) do DrawVision(item) end
	end
	if view.layers[Debug.LOOK_AT] and Live(view.lookAtReceived) then
		for _, item in ipairs(view.lookAt) do DrawLookAt(item) end
	end
	-- the custom slots: each claimed one's drawer, while this view shows it
	for _, claim in ipairs(Debug.Claims()) do
		if view.layers[claim.slot] then claim.draw() end
	end
	local selected = Entity(view.selected)
	if view.selected ~= NO_SELECTION and IsValid(selected) then DrawSelection(selected) end
end)

-------------------------------------------------------------------------------
-- The HUD pass: one box per actor with every layer's lines for it

local function Append(list, lines)
	for _, line in ipairs(lines) do list[#list + 1] = line end
end

-- Every actor with something to show, as { ent, heading, color, details }.
local function Boxes()
	local byIndex, order = {}, {}
	local function BoxOf(ent)
		local index = ent:EntIndex()
		local box = byIndex[index]
		if not box then
			box = { ent = ent, heading = string.format("%s #%d", ent:GetClass(), index), color = NPC_COLOR, details = {} }
			byIndex[index], order[#order + 1] = box, box
		end
		return box
	end
	if view.layers[Debug.PATH] then
		for index, path in pairs(view.paths) do
			local ent = Entity(index)
			if IsValid(ent) then Append(BoxOf(ent).details, Debug.PathLines(path, CurTime())) end
		end
	end
	local cost = view.cost
	if view.layers[Debug.COST] and cost and IsValid(Entity(cost.index)) then
		Append(BoxOf(Entity(cost.index)).details, {
			string.format("Cost: %d areas considered, %d drawn, %s to %s", cost.total, #cost.areas, math.Round(cost.lo), math.Round(cost.hi)),
		})
	end
	if view.layers[Debug.BEHAVIOR] and Live(view.behaviorReceived) then
		for index, lines in pairs(view.behavior) do
			local ent = Entity(index)
			if IsValid(ent) then Append(BoxOf(ent).details, lines) end
		end
	end
	local selected = Entity(view.selected)
	if view.selected ~= NO_SELECTION and IsValid(selected) then
		local box = BoxOf(selected)
		box.heading = box.heading .. " (selected)"
	end
	return order
end

local function Measure(box)
	surface.SetFont("NextBot2DebugHeading")
	local width, headingHeight = surface.GetTextSize(box.heading)
	surface.SetFont("NextBot2DebugDetail")
	local _, lineHeight = surface.GetTextSize("Ag")
	for _, detail in ipairs(box.details) do width = math.max(width, (surface.GetTextSize(detail))) end
	local height = headingHeight + #box.details * (lineHeight + BOX_LINE_GAP)
	return width + BOX_PADDING * 2, height + BOX_PADDING * 2, headingHeight, lineHeight
end

local function Overlaps(a, b)
	return a.left < b.left + b.w + BOX_GAP and b.left < a.left + a.w + BOX_GAP
		and a.top < b.top + b.h + BOX_GAP and b.top < a.top + a.h + BOX_GAP
end

-- Boxes centred above their heads, in the order given (nearest first, so the
-- nearest stay put); one that would overlap a box already placed moves up
-- above it, until it overlaps none.
local function Layout(boxes)
	local placed = {}
	for i, box in ipairs(boxes) do
		local rect = { left = box.x - box.w / 2, top = box.bottom - box.h, w = box.w, h = box.h, moved = false }
		local moving = true
		while moving do
			moving = false
			for _, other in ipairs(placed) do
				if Overlaps(rect, other) then
					rect.top = other.top - rect.h - BOX_GAP
					rect.moved = true
					moving = true
				end
			end
		end
		placed[i] = rect
	end
	return placed
end

-- The heading in bold and the box's colour, then the details in white, on an
-- opaque background; a box moved off its actor keeps a line to its head.
local function DrawBox(box, rect)
	local color, anchor = box.color, box.anchor
	if rect.moved then
		surface.SetDrawColor(color)
		surface.DrawLine(rect.left + rect.w / 2, rect.top + rect.h, anchor.x, anchor.y)
	end
	draw.RoundedBox(4, rect.left - 1, rect.top - 1, rect.w + 2, rect.h + 2, color)
	draw.RoundedBox(4, rect.left, rect.top, rect.w, rect.h, BOX_BACKGROUND)
	local x, y = rect.left + BOX_PADDING, rect.top + BOX_PADDING
	draw.SimpleText(box.heading, "NextBot2DebugHeading", x, y, color)
	y = y + box.headingHeight
	for _, detail in ipairs(box.details) do
		draw.SimpleText(detail, "NextBot2DebugDetail", x, y, color_white)
		y = y + box.lineHeight + BOX_LINE_GAP
	end
end

local function DrawBoxes()
	local eye = EyePos()
	local shown = {}
	for _, box in ipairs(Boxes()) do
		local head = box.ent:GetPos() + Vector(0, 0, box.ent:OBBMaxs().z + BOX_MARGIN)
		local screen = head:ToScreen()
		if screen.visible then
			box.anchor, box.distance = screen, eye:DistToSqr(head)
			shown[#shown + 1] = box
		end
	end
	table.sort(shown, function(a, b) return a.distance < b.distance end)
	local rects = {}
	for i, box in ipairs(shown) do
		local w, h, headingHeight, lineHeight = Measure(box)
		box.headingHeight, box.lineHeight = headingHeight, lineHeight
		rects[i] = { x = box.anchor.x, bottom = box.anchor.y, w = w, h = h }
	end
	rects = Layout(rects)
	-- farthest first, so a leader line never crosses a nearer box
	for i = #shown, 1, -1 do DrawBox(shown[i], rects[i]) end
end

local function Label(pos, text, color)
	local screen = pos:ToScreen()
	if not screen.visible then return end
	draw.SimpleTextOutlined(text, "NextBot2DebugLabel", screen.x, screen.y, color, TEXT_ALIGN_CENTER, TEXT_ALIGN_BOTTOM, LABEL_OUTLINE, color_black)
end

local function DrawLabels()
	local eye = EyePos()
	if view.layers[Debug.COST] and view.cost then
		for _, area in ipairs(view.cost.areas) do
			if eye:DistToSqr(area.center) < COST_TEXT_DISTANCE * COST_TEXT_DISTANCE then Label(area.center, area.text, area.outline) end
		end
	end
	if view.layers[Debug.NAV] and Live(view.navReceived) then
		for _, area in ipairs(view.nav) do Label(area.center, area.label, NAV_COLOR) end
	end
	if view.layers[Debug.NOTES] and Live(view.notesReceived) then
		for _, note in ipairs(view.notes.notes) do Label(note.pos + NOTE_LABEL_LIFT, note.label, note.color) end
		for _, area in ipairs(view.notes.areas) do Label(area.center, area.label, area.color) end
	end
	if view.layers[Debug.MARKS] then
		for _, mark in ipairs(view.marks) do
			if mark.alpha then Label(mark.from + MARK_LABEL_LIFT, mark.line, MarkColor(mark.alpha)) end
		end
	end
end

hook.Add("HUDPaint", "nextbot2.debug", function()
	if next(view.layers) == nil and view.selected == NO_SELECTION then return end
	DrawBoxes()
	DrawLabels()
end)
