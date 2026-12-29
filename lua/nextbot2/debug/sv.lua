-- The NextBot debug layer's controller (nextbot2.debug), after Sandcastle's
-- wetsands (features/nbdebug/sv.lua): for each superadmin who asks, what every
-- NextSoldier actor (base_nextbot2 and every class derived from it) is
-- doing, after the engine's nb_select, nb_debug and nb_debug_filter. The rules
-- are nextbot2.debug.model's; this file keeps one Subscription per admin,
-- watches the path searches (DebugPathWatch, reported as OnPathComputed) and
-- the Behaviors (DebugWatch) of the actors someone draws, and sends each admin
-- only what they asked for (wire.lua's Send). The view is cl.lua; the
-- context menu (C, right-click an actor) is cl_menu.lua.
-- Each command is described above its key in COMMANDS.
local Debug = nextbot2.debug.model
local Subjects = nextbot2.debug.subjects
local Wire = nextbot2.debug.wire
local Commands = nextbot2.debug.commands
local Send = Wire.Send

local MAX_POINTS, MAX_NPCS, MAX_LINES = Debug.MAX_POINTS, Debug.MAX_NPCS, Debug.MAX_LINES
local NO_SELECTION = Debug.NO_SELECTION

local TICK_INTERVAL = 0.25
local NAV_INTERVAL = 0.5
local NAV_STEP_DOWN, NAV_STEP_UP = 200, 200 -- navmesh.Find's reach below and above the actor
local NW, SW = 0, 3 -- CNavArea::GetCorner's NavCornerType, first and last
-- The explored areas sent of one search: a net table carries far more per area
-- than wetsands' bit-packed event, so fewer fit one message.
local COST_AREAS = 300

-- The bodies near an actor its VISION shows, at most.
local MAX_SIGHTINGS = 24

local Clock = {}
function Clock:Now () return CurTime () end

local Controller =
{
	subscriptions = {}, -- player -> nextbot2.debug.model Subscription
	bots = {}, -- entity -> actor, as the model sees one, from the last collection
	pathWatches = {}, -- entity -> { costs }, as last set
	reports = {}, -- entity -> its last path report, while watched
	logs = {}, -- entity -> its BehaviorLog, while watched
	nextTick = 0,
	nextNav = 0
}

local function Tell (ply, text)
	ply:ChatPrint (text)
end

function Controller:SubscriptionOf (ply)
	local sub = self.subscriptions [ply]
	if not sub then
		sub = Debug.NewSubscription ()
		self.subscriptions [ply] = sub
	end
	return sub
end

-- The subscriptions of players still here.
function Controller:Subscriptions ()
	local list = {}
	for ply, sub in pairs (self.subscriptions) do
		if IsValid (ply) then
			list [#list + 1] = sub
		else
			self.subscriptions [ply] = nil
		end
	end
	return list
end

-- Every actor, as the model sees one, with its subject (nextbot2.debug.subjects): base_nextbot2's
-- and the NextBotPlayers, and those a host offers through NextBot2DebugBots(found).
function Controller:Collect ()
	local own = {}
	for _, bot in nextbot2.Iterator () do
		if IsValid (bot) and (bot:IsPlayer () or bot.DebugStack) then own [#own + 1] = bot end
	end
	local offered = {}
	hook.Run ("NextBot2DebugBots", offered)
	local bots = {}
	for ent, subject in pairs (Subjects.Collect (own, offered, nextbot2.player.InputController)) do
		if IsValid (ent) then
			local class = ent:GetClass ()
			bots [ent] =
			{
				key = ent,
				index = ent:EntIndex (),
				class = class,
				variant = class,
				subject = subject,
				name = ent:IsPlayer () and ent:Nick () or nil
			}
		end
	end
	self.bots = bots
end

local function SameWatch (a, b)
	if a == nil or b == nil then return a == b end
	return a.costs == b.costs
end

function Controller:SetPathWatch (ent, subject, watch)
	subject:PathWatch (watch)
	if SameWatch (self.pathWatches [ent], watch) then return end
	self.pathWatches [ent] = watch
	if watch == nil then self.reports [ent] = nil end
end

function Controller:SetBehaviorWatch (ent, subject, on)
	local log = self.logs [ent]
	if on and not log then
		log = Debug.NewBehaviorLog (Clock, Debug.BEHAVIOR_LOG_SIZE)
		self.logs [ent] = log
		subject:Watch (log)
	elseif not on and log then
		subject:Watch (nil)
		self.logs [ent] = nil
	end
end

-- Watches what the subscriptions want of each actor, and nothing more.
function Controller:ApplyWatches (subs)
	for ent, bot in pairs (self.bots) do
		self:SetPathWatch (ent, bot.subject, Debug.PathWatch (subs, bot))
		self:SetBehaviorWatch (ent, bot.subject, Debug.WatchesBehavior (subs, bot))
	end
end

function Controller:Forget (ent)
	local bot = self.bots [ent]
	if bot and IsValid (ent) then bot.subject:PathWatch (nil) end
	self.pathWatches [ent], self.reports [ent], self.logs [ent] = nil, nil, nil
	self.bots [ent] = nil
	for _, sub in pairs (self.subscriptions) do sub:Forget (ent) end
end

-------------------------------------------------------------------------------
-- Sending

local function Recipients (self, bot, layer)
	local list = {}
	for ply, sub in pairs (self.subscriptions) do
		if IsValid (ply) and sub:Wants (bot, layer) then list [#list + 1] = ply end
	end
	return list
end

local function Corners (area)
	local corners = {}
	for corner = NW, SW do corners [#corners + 1] = area:GetCorner (corner) end
	return corners
end

function Controller:SendState (ply, sub)
	local selected = sub.selected
	Send ("state",
		{
			layers = Debug.LayerNames (sub.layers),
			selected = IsValid (selected) and selected:EntIndex () or NO_SELECTION
		}, ply)
end

function Controller:SendPath (recipients, bot, report)
	if #recipients == 0 then return end
	local points = {}
	for i = 1, math.min (#report.points, MAX_POINTS) do
		points [i] = { pos = report.points [i].pos, move = report.points [i].move }
	end
	Send ("path",
		{
			index = bot.index,
			strategy = report.strategy,
			source = report.source,
			found = report.found,
			totalCost = report.totalCost,
			microseconds = report.microseconds,
			nodesExpanded = report.nodesExpanded,
			computedAt = report.computedAt,
			goal = report.goal,
			points = points
		}, recipients)
end

-- The explored areas, decimated to fit one message; none when this search's
-- costs were not recorded (the actor was selected after it began).
function Controller:SendCost (recipients, bot, report)
	if #recipients == 0 or report.explored == nil then return end
	local areas = {}
	for _, explored in ipairs (Debug.Decimate (report.explored, report.areaIds, COST_AREAS)) do
		local area = navmesh.GetNavAreaByID (explored.id)
		if IsValid (area) then
			areas [#areas + 1] =
			{
				id = explored.id,
				cost = explored.cost,
				impassable = explored.impassable,
				corners = Corners (area)
			}
		end
	end
	Send ("cost", { index = bot.index, total = #report.explored, areas = areas }, recipients)
end

-- What the server already knows, to a player whose view just changed.
function Controller:Resend (ply)
	local sub = self.subscriptions [ply]
	for ent, report in pairs (self.reports) do
		local bot = self.bots [ent]
		if bot and sub:Wants (bot, Debug.PATH) then self:SendPath ({ ply }, bot, report) end
		if bot and sub:Wants (bot, Debug.COST) then self:SendCost ({ ply }, bot, report) end
	end
end

function Controller:SendBehavior (ply, sub, now)
	local items = {}
	for ent, bot in pairs (self.bots) do
		local log = self.logs [ent]
		if log and sub:Wants (bot, Debug.BEHAVIOR) and #items < MAX_NPCS then
			local name, frames = bot.subject:Stack ()
			local all = Debug.BehaviorLines (name, frames, log:Entries (), now)
			local lines = {}
			for i = 1, math.min (#all, MAX_LINES) do lines [i] = all [i] end
			items [#items + 1] = { index = bot.index, lines = lines }
		end
	end
	Send ("behavior", { npcs = items }, ply)
end

local function Body (ent)
	return IsValid (ent) and (ent:IsPlayer () or ent:IsNPC () or ent:IsNextBot ()) and ent:Health () > 0
end

-- What an actor's vision says of target: where it is, whether in sight as of its
-- last look, and whether recognized (in sight its reaction time).
local function Sighting (vision, target, now)
	return
	{
		index = target:EntIndex (),
		pos = target:WorldSpaceCenter (),
		visible = vision:Visible (target) == true,
		recognized = vision:Recognized (target, now) == true
	}
end

-- Each actor's sight (VISION): its eyes and facing, the bodies near it and
-- whether each is in sight, and its enemy, with where it believes the enemy is.
function Controller:SendVision (ply, sub, now)
	local items = {}
	for ent, bot in pairs (self.bots) do
		local vision = sub:Wants (bot, Debug.VISION) and bot.subject:Vision ()
		if vision and #items < MAX_NPCS then
			local sightings = {}
			for _, other in ipairs (ents.FindInSphere (ent:GetPos (), Debug.SIGHTINGS_RADIUS)) do
				if other ~= ent and Body (other) and #sightings < MAX_SIGHTINGS then
					sightings [#sightings + 1] = Sighting (vision, other, now)
				end
			end
			local fov, notice = Debug.GetVisionCone (bot.subject:GetVisionParameters ())
			local yaw = ent:IsPlayer () and ent:EyeAngles ().y or ent:GetAngles ().y
			local item = { index = bot.index, eyes = ent:EyePos (), yaw = yaw, fov = fov, notice = notice, sightings = sightings }
			local enemy = vision:Enemy ()
			if IsValid (enemy) then
				item.enemy = Sighting (vision, enemy, now)
				local at = vision:Estimate (enemy, now)
				if at then item.enemy.estimate = Vector (at.x, at.y, at.z) end
			end
			items [#items + 1] = item
		end
	end
	Send ("vision", { npcs = items }, ply)
end

-- Each actor's attention (LOOK_AT): what its head turns to (base_nextbot2's
-- networked look), and whether it snaps there.
function Controller:SendLookAt (ply, sub)
	local items = {}
	for ent, bot in pairs (self.bots) do
		local net = sub:Wants (bot, Debug.LOOK_AT) and bot.subject:Look ()
		if net and #items < MAX_NPCS then
			items [#items + 1] =
			{
				index = bot.index,
				eyes = ent:EyePos (),
				looking = net.looking == true,
				point = net.lookAt,
				target = IsValid (net.look) and net.look:EntIndex () or nil,
				urgent = net.urgent == true
			}
		end
	end
	Send ("look_at", { npcs = items }, ply)
end

function Controller:SendNav (ply, sub)
	local pos = sub.selected:GetPos ()
	local items = {}
	for _, area in ipairs (navmesh.Find (pos, Debug.NAV_RADIUS, NAV_STEP_DOWN, NAV_STEP_UP)) do
		items [#items + 1] = { area = area, distance = area:GetCenter ():DistToSqr (pos) }
	end
	local areas = {}
	for i, item in ipairs (Debug.NearestFirst (items, Debug.MAX_NAV_AREAS)) do
		areas [i] = { id = item.area:GetID (), corners = Corners (item.area), attributes = {} }
	end
	Send ("nav", { areas = areas }, ply)
end

-- The map's annotator where it has one: the layer draws what is there and makes none
-- (nav_notes.Annotator would).
local function MapAnnotator ()
	local annotator = ents.FindByClass ("info_annotator") [1]
	if IsValid (annotator) then return annotator end
	return nil
end

local function AreaCenter (id)
	local area = navmesh.GetNavAreaByID (id)
	if IsValid (area) then return area:GetCenter () end
	return nil
end

-- The selected actor's NOTES: what the model decides of the annotations near it (nothing with no
-- annotator), its briefed areas sent with their corners to outline.
function Controller:SendNotes (ply, sub)
	local ent = sub.selected
	local drawn = Debug.Annotations (MapAnnotator (), ent, ent:GetPos (), Debug.NOTES_RADIUS, AreaCenter, CurTime ())
	local notes, areas = {}, {}
	if drawn then
		for i, note in ipairs (drawn.notes) do
			-- a note's pos may be a plain { x, y, z }; the view draws at a Vector
			note.pos = Vector (note.pos.x, note.pos.y or 0, note.pos.z or 0)
			notes [i] = note
		end
		for _, area in ipairs (drawn.areas) do
			areas [#areas + 1] =
			{
				id = area.id,
				brief = area.brief,
				briefs = area.briefs,
				factor = area.factor,
				corners = Corners (navmesh.GetNavAreaByID (area.id))
			}
		end
	end
	Send ("notes", { index = ent:EntIndex (), notes = notes, areas = areas }, ply)
end

-------------------------------------------------------------------------------
-- The tick and the hooks

-- Each claimed slot's drawer on the server, called each tick with the players who show it (an
-- empty list while nobody does), so its holder sends them what to draw.
function Controller:DrawSlots (now)
	for _, claim in ipairs (Debug.Claims ()) do
		local viewers = {}
		for ply, sub in pairs (self.subscriptions) do
			if IsValid (ply) and sub:Shows (claim.slot) then viewers [#viewers + 1] = ply end
		end
		claim.draw (viewers, now)
	end
end

function Controller:Tick (now)
	if now < self.nextTick then return end
	self.nextTick = now + TICK_INTERVAL
	self:DrawSlots (now)
	local subs = self:Subscriptions ()
	local anyActive = false
	for _, sub in ipairs (subs) do anyActive = anyActive or sub:IsActive () end
	if not anyActive and next (self.pathWatches) == nil and next (self.logs) == nil then return end
	self:Collect ()
	self:ApplyWatches (subs)
	local sendNav = now >= self.nextNav
	if sendNav then self.nextNav = now + NAV_INTERVAL end
	for ply, sub in pairs (self.subscriptions) do
		if sub:Shows (Debug.BEHAVIOR) then self:SendBehavior (ply, sub, now) end
		if sub:Shows (Debug.VISION) then self:SendVision (ply, sub, now) end
		if sub:Shows (Debug.LOOK_AT) then self:SendLookAt (ply, sub) end
		if sendNav and sub:Shows (Debug.NAV) and IsValid (sub.selected) then self:SendNav (ply, sub) end
		if sendNav and sub:Shows (Debug.NOTES) and IsValid (sub.selected) then self:SendNotes (ply, sub) end
	end
end

-- A watched actor's search is done (base_nextbot2's sv_locomotion).
function Controller:OnPathComputed (ent, report)
	local bot = self.bots [ent]
	if not bot then return end
	self.reports [ent] = report
	self:SendPath (Recipients (self, bot, Debug.PATH), bot, report)
	self:SendCost (Recipients (self, bot, Debug.COST), bot, report)
end

function Controller:OnRemoved (ent)
	if not self.bots [ent] then return end
	local index = ent:EntIndex ()
	self:Forget (ent)
	local viewers = {}
	for ply, sub in pairs (self.subscriptions) do
		if IsValid (ply) and sub:IsActive () then viewers [#viewers + 1] = ply end
	end
	if #viewers > 0 then Send ("npc_removed", { index = index }, viewers) end
end

-- Something stepped in on an actor's movement (a Debug.MARK_* kind): to whoever
-- shows MARKS for it, drawn where it happened and worded in their console.
-- Raised as hook.Run("NextBot2DebugMark", ent, kind, detail, from, to).
function Controller:OnMark (ent, kind, detail, from, to)
	local bot = self.bots [ent]
	if not bot then return end
	local recipients = Recipients (self, bot, Debug.MARKS)
	if #recipients == 0 then return end
	local mark = { index = bot.index, kind = kind, detail = detail, from = from, to = to }
	Send ("mark", mark, recipients)
	local line = string.format ("[MARKS %.1f] %s", CurTime (), Debug.MarkLine (mark))
	for _, ply in ipairs (recipients) do ply:PrintMessage (HUD_PRINTCONSOLE, line) end
end

hook.Add ("Think", "nextbot2.debug", function ()
	Controller:Tick (CurTime ())
end)

hook.Add ("OnPathComputed", "nextbot2.debug", function (ent, report)
	Controller:OnPathComputed (ent, report)
end)

hook.Add ("EntityRemoved", "nextbot2.debug", function (ent)
	Controller:OnRemoved (ent)
end)

hook.Add ("NextBot2DebugMark", "nextbot2.debug", function (ent, kind, detail, from, to)
	Controller:OnMark (ent, kind, detail, from, to)
end)

-------------------------------------------------------------------------------
-- Commands

-- After a change to what a player sees: watch accordingly, tell their view,
-- and send what is already known.
function Controller:Changed (ply, sub)
	self:Collect ()
	self:ApplyWatches (self:Subscriptions ())
	self:SendState (ply, sub)
	self:Resend (ply)
end

-- The actor under the crosshair, or nil.
function Controller:Aimed (ply)
	local candidates = {}
	for ent, bot in pairs (self.bots) do
		candidates [#candidates + 1] = { bot = bot, center = ent:WorldSpaceCenter (), alive = ent:Health () > 0 }
	end
	local pick = Debug.Pick (ply:EyePos (), ply:GetAimVector (), candidates)
	return pick and pick.bot
end

-- The actor a command's entity index names (the context menu's) or, where
-- its arguments are no index, the bot player they name (the console's
-- completion), else the fallback's; ok is false, after telling the player
-- why, when they name no actor. NO_SELECTION names none.
function Controller:Target (ply, command, args, Fallback)
	self:Collect ()
	local index, invalid = Debug.ParseIndex (args)
	if invalid then
		local name = table.concat (args, " ")
		local named = Debug.BotNamed (self.bots, name)
		if named == nil then Tell (ply, string.format ("%s: '%s' is no entity index and no bot's name", command, name)) end
		return named, named ~= nil
	end
	if index == nil then return Fallback (), true end
	if index == NO_SELECTION then return nil, true end
	local bot = Debug.BotAt (self.bots, index)
	if bot == nil then Tell (ply, string.format ("%s: #%d is no NextSoldier bot", command, index)) end
	return bot, bot ~= nil
end

local COMMANDS = {}

--- Selects the actor of that entity index, or the bot player of that name (which a client's console
--- completes), for the caller's overlays, else the actor under the caller's crosshair; `0`, or no actor
--- there, clears the selection.
COMMANDS.nb2_debug_select = function (self, ply, sub, args)
	local bot, ok = self:Target (ply, "nb2_debug_select", args, function () return self:Aimed (ply) end)
	if not ok then return end
	sub:Select (bot and bot.key)
	Tell (ply, bot and string.format ("nb2_debug_select: %s #%d", bot.class, bot.index) or "nb2_debug_select: selection cleared")
	self:Changed (ply, sub)
end

--- Toggles the caller's overlay layers, each named by the start of its name in any case, which
--- names the first layer in order to begin with it; no argument turns all off. `HELP` lists each
--- claimed custom slot with its label and toggles nothing.
COMMANDS.nb2_debug = function (self, ply, sub, args)
	local unknown, help = sub:SetLayers (args)
	for _, token in ipairs (unknown) do
		Tell (ply, string.format ("nb2_debug: invalid layer '%s' (%s)", token, Debug.Help ()))
	end
	if help then Tell (ply, "nb2_debug: " .. Debug.Help ()) end
	Tell (ply, "nb2_debug: " .. Debug.DescribeLayers (sub.layers))
	if (sub:Shows (Debug.COST) or sub:Shows (Debug.NAV) or sub:Shows (Debug.NOTES)) and sub.selected == nil then
		Tell (ply, "nb2_debug: COST, NAV and NOTES draw the selected bot only; aim at one and run nb2_debug_select")
	end
	self:Changed (ply, sub)
end

--- Limits the caller's overlays to the actors of those entity indexes or classes; no argument clears
--- the filter.
COMMANDS.nb2_debug_filter = function (self, ply, sub, args)
	sub:SetFilter (args)
	Tell (ply, "nb2_debug_filter: " .. Debug.DescribeFilter (sub.filter))
	self:Changed (ply, sub)
end

--- Writes the selected actor's last path search as JSON under `garrysmod/data/nb2/`.
COMMANDS.nb2_dump = function (self, ply, sub)
	local ent = sub.selected
	if not IsValid (ent) then
		Tell (ply, "nb2_dump: select a bot first (nb2_debug_select)")
		return
	end
	local report, bot = self.reports [ent], self.bots [ent]
	if not report then
		Tell (ply, string.format ("nb2_dump: #%d has not searched for a path since it was selected", ent:EntIndex ()))
		return
	end
	local map = game.GetMap ()
	local doc = Debug.DumpDocument ({ map = map, index = bot.index, class = bot.class, variant = bot.variant }, report)
	local path = Debug.DumpPath (map, bot.index, os.time ())
	file.CreateDir (Debug.DUMP_DIR)
	file.Write (path, util.TableToJSON (doc, true))
	Tell (ply, "nb2_dump: wrote garrysmod/data/" .. path)
end

--- Prints the behaviour of the actor of that entity index, else of the selected actor, to the caller's
--- console: its stack in both notations, and its recent changes where its `BEHAVIOR` layer is
--- watched.
COMMANDS.nb2_behavior_print = function (self, ply, sub, args)
	local bot, ok = self:Target (ply, "nb2_behavior_print", args, function () return self.bots [sub.selected] end)
	if not ok then return end
	if bot == nil then
		Tell (ply, "nb2_behavior_print: select a bot first (nb2_debug_select), or give its entity index")
		return
	end
	local ent = bot.key
	local log = self.logs [ent]
	local name, frames = bot.subject:Stack ()
	local title = string.format ("%s #%d", bot.class, bot.index)
	for _, line in ipairs (Debug.BehaviorReport (title, name, frames, log and log:Entries (), CurTime ())) do
		ply:PrintMessage (HUD_PRINTCONSOLE, line)
	end
	Tell (ply, "nb2_behavior_print: printed #" .. bot.index .. "'s behavior to your console")
end

-- The commands, registered once with their help and completions from sh_commands.lua's catalog: the
-- engine keeps a command's help from its first registration, so nb2_debug's names no claim and points
-- to nb2_debug HELP, which prints them as they are now.
for name, run in pairs (COMMANDS) do
	Commands.Add (name, function (ply, args)
		if not Wire.Allowed (ply) then return end
		run (Controller, ply, Controller:SubscriptionOf (ply), args)
	end)
end
