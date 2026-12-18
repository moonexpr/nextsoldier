-- NextSoldier's debug operations, server side: select, track, watch and report a bot's steps
-- (base_nextbot2's ENT:DebugStep, and its actions' starts, ends, suspensions and resumptions,
-- with the reason each result gave, which the binary's engine.SetActionObserver tells). The rules are
-- nextbot2.debug.trace's; this file keeps one session per superadmin and one for the server
-- console (rcon's), marks the bots any session traces (DebugTraced) so no other bot pays for
-- it, and writes reports.
--
--   nb2_select [INDEX | CLASS | all]          the bot under your crosshair, else those named
--   nb2_track start [COMPONENT...] | stop | clear
--   nb2_watch add COMPONENT KIND [PATTERN] | state PATH | list | clear [ID]
--   nb2_report [print | file] [SECONDS] [json]
--   nb2_probe X Y Z X Y Z [X Y Z...] | path    a follower walks the points, or each selected
--                                             bot's path, its findings as steps (npc_pathfollower)
--   nb2_routes record | stop | dump           the selected bots' path searches recorded
--                                             (nextbot2.debug.route_record) and written to
--                                             data/, for .workbench/bin/route_replay
local Trace = nextbot2.debug.trace
local Debug = nextbot2.debug.model
local RouteRecord = nextbot2.debug.route_record

-- The session rcon and the server console share.
local CONSOLE = "console"
-- Reports under the server's data/.
local REPORTS = "nextbot2/reports/"
local ROUTES = "nextbot2/routes/"
-- The most searches one record keeps; past them it stops recording.
local ROUTE_CAP = 1000
-- How often which bots are traced is brought up to date (a bot spawned since).
local MARK_EVERY = 0.5

local sessions = {}
-- key -> { record, recording }: what nb2_routes records for each session
local routes = {}
local nextMark = 0
-- bot -> its action stack last seen, where the binary has no engine.SetActionObserver
local stacks = setmetatable ({}, { __mode = "k" })

local function Engine () return nextbot2.engine end

local function KeyOf (ply) return IsValid (ply) and ply or CONSOLE end

local function SessionOf (key)
	local session = sessions [key]
	if not session then
		session = Trace.NewSession ()
		sessions [key] = session
	end
	return session
end

local function Tell (key, text)
	if key == CONSOLE then
		print (text)
	else
		key:PrintMessage (HUD_PRINTCONSOLE, text)
		key:ChatPrint (text)
	end
end

-- Many lines to a console: the server's, or a player's.
local function PrintLines (key, lines)
	for _, line in ipairs (lines) do
		if key == CONSOLE then print (line) else key:PrintMessage (HUD_PRINTCONSOLE, line) end
	end
end

local function BotOf (ent) return { index = ent:EntIndex (), class = ent:GetClass () } end

local function LiveBots ()
	local bots = {}
	for _, ent in nextbot2.npc.Iterator () do
		if IsValid (ent) then bots [#bots + 1] = ent end
	end
	return bots
end

-------------------------------------------------------------------------------
-- Steps in

local function Alert (key, alert)
	local line = string.format ("[nb2_watch] ALERT %.2f watch #%d %s, [%d]", alert.t, alert.id, alert.text, alert.bot)
	MsgN (line)
	for _, step in ipairs (alert.recent) do
		local detail = step.detail and " " .. step.detail or ""
		MsgN (string.format ("    %.2f %-10s %s%s", step.t, step.component, step.kind, detail))
	end
	if key ~= CONSOLE and IsValid (key) then key:ChatPrint (line) end
end

local function Raise (key, alerts)
	for _, alert in ipairs (alerts) do Alert (key, alert) end
end

local function Record (ent, component, kind, detail)
	local bot, step = BotOf (ent), { t = CurTime (), component = component, kind = kind, detail = detail }
	for key, session in pairs (sessions) do Raise (key, session:Record (bot, step)) end
end

hook.Add ("NextBot2DebugStep", "nextbot2.trace", function (ent, component, kind, detail)
	Record (ent, component, kind, detail)
end)

-- What engine.SetActionObserver tells of a traced bot's actions, as its behaviour steps.
local function Observed (me, event, name, reason, other)
	local ent = type (me) == "table" and me.ent or me
	if not (IsValid (ent) and ent.DebugTraced) then return end
	local step = Trace.ObservedStep (event, name, reason, other)
	if step then Record (ent, "behavior", step.kind, step.detail) end
end

-- Without engine.SetActionObserver (an older binary): its action stack compared with the last tick's,
-- which gives what changed but not why.
local function PollStack (ent)
	local engine = Engine ()
	if not (engine and engine.Stack) then return end
	local ok, frames = pcall (engine.Stack, ent)
	if not ok then return end
	for _, step in ipairs (Trace.StackSteps (stacks [ent], frames)) do Record (ent, "behavior", step.kind, step.detail) end
	stacks [ent] = frames
end

-------------------------------------------------------------------------------
-- Which bots are traced

-- What records a bot's searches (base_nextbot2's RouteRecorder): every recording session that
-- selects it, or nil for none.
local function RouteRecorderFor (bot)
	local into
	for key, route in pairs (routes) do
		local session = sessions [key]
		if route.recording and session and session:Selects (bot) then
			into = into or {}
			into [#into + 1] = route
		end
	end
	if not into then return nil end
	return function (search)
		for _, route in ipairs (into) do
			RouteRecord.Add (route.record, search)
			if #route.record.searches >= ROUTE_CAP then route.recording = false end
		end
	end
end

local function Traced (bot)
	for _, session in pairs (sessions) do
		if session:Traces (bot) then return true end
	end
	return false
end

-- Each bot marked as some session traces it, the observer set while any is, and sessions of
-- players gone dropped.
local function Mark ()
	for key in pairs (sessions) do
		if key ~= CONSOLE and not IsValid (key) then sessions [key], routes [key] = nil, nil end
	end
	local any, recording = false, next (routes) ~= nil
	for _, ent in ipairs (LiveBots ()) do
		local bot = BotOf (ent)
		local traced = Traced (bot)
		if not traced then stacks [ent] = nil end
		ent.DebugTraced = traced or nil
		ent.RouteRecorder = recording and RouteRecorderFor (bot) or nil
		any = any or traced
	end
	local engine = Engine ()
	if engine and engine.SetActionObserver then engine.SetActionObserver (any and Observed or nil) end
end

local function WatchesState ()
	for _, session in pairs (sessions) do
		for _, watch in ipairs (session.watches) do
			if watch.state then return true end
		end
	end
	return false
end

hook.Add ("Think", "nextbot2.trace", function ()
	local now = CurTime ()
	if now >= nextMark then
		nextMark = now + MARK_EVERY
		Mark ()
	end
	if next (sessions) == nil then return end
	local observing = Engine () and Engine ().SetActionObserver
	local states = WatchesState ()
	if observing and not states then return end
	for _, ent in ipairs (LiveBots ()) do
		if ent.DebugTraced then
			if not observing then PollStack (ent) end
			if states and ent.state then
				local bot = BotOf (ent)
				for key, session in pairs (sessions) do Raise (key, session:CheckState (bot, ent.state, now)) end
			end
		end
	end
end)

-------------------------------------------------------------------------------
-- Commands

-- The bot under a player's crosshair (the debug model's Pick), or nil.
local function Aimed (ply)
	local candidates = {}
	for _, ent in ipairs (LiveBots ()) do
		candidates [#candidates + 1] = { ent = ent, center = ent:WorldSpaceCenter (), alive = ent:Health () > 0 }
	end
	local pick = Debug.Pick (ply:EyePos (), ply:GetAimVector (), candidates)
	return pick and pick.ent
end

local COMMANDS = {}

--- Selects the bots the step tracing records, the bot under the caller's crosshair where nothing is
--- named, else the bot of that entity index, every bot of that class, or every bot. The server's
--- console names one.
function COMMANDS.nb2_select (key, args)
	local selection, why = Trace.ParseSelection (args)
	if not selection then return Tell (key, "nb2_select: " .. why) end
	if selection.kind == "aimed" then
		if key == CONSOLE then return Tell (key, "nb2_select: from the console, name an index, a class or all") end
		local ent = Aimed (key)
		if not ent then return Tell (key, "nb2_select: no NextSoldier bot under your crosshair") end
		selection = Trace.ParseSelection ({ tostring (ent:EntIndex ()) })
	end
	SessionOf (key):Select (selection)
	Tell (key, "nb2_select: " .. Trace.DescribeSelection (selection))
end

local TRACK_USAGE = "nb2_track start [" .. table.concat (Trace.COMPONENTS, " ") .. "] | stop | clear"

--- Starts recording the selected bots' steps, of every component or of those named (`behavior`,
--- `vision`, `locomotion`, `body`, or a prefix of one); stops recording, keeping what was recorded;
--- or forgets it.
function COMMANDS.nb2_track (key, args)
	local session, verb = SessionOf (key), args [1]
	if verb == "start" then
		if not session.selection then return Tell (key, "nb2_track: select bots first (nb2_select)") end
		local components, bad = Trace.ParseComponents ({ unpack (args, 2) })
		if not components then return Tell (key, "nb2_track: no component " .. bad .. "; " .. TRACK_USAGE) end
		session:Track (components, CurTime ())
		Tell (key, "nb2_track: tracking " .. Trace.DescribeSelection (session.selection))
	elseif verb == "stop" then
		session:Stop ()
		Tell (key, "nb2_track: stopped (nb2_report still reads what it recorded)")
	elseif verb == "clear" then
		session:Clear (CurTime ())
		Tell (key, "nb2_track: cleared")
	else
		Tell (key, TRACK_USAGE)
	end
end

local WATCH_USAGE = "nb2_watch add COMPONENT KIND [PATTERN] | state PATH | list | clear [ID]"

--- Watches the selected bots for a kind of step (`*` any), its detail holding the pattern, or for
--- each change of a value in a bot's `self.state`; lists the watches; or removes one by its id, or
--- every one. A watch that fires is an alert in the report.
function COMMANDS.nb2_watch (key, args)
	local session, verb = SessionOf (key), args [1]
	if verb == "add" then
		local watch, why = Trace.ParseWatch ({ unpack (args, 2) })
		if not watch then return Tell (key, "nb2_watch: " .. why) end
		Tell (key, string.format ("nb2_watch: #%d %s", session:AddWatch (watch), watch.text))
	elseif verb == "state" then
		local path = args [2] and Trace.ParseStatePath (args [2])
		if not path then return Tell (key, "nb2_watch: state takes a path of names into self.state, as loco.motion.climb") end
		Tell (key, string.format ("nb2_watch: #%d state %s", session:AddStateWatch (path), path.text))
	elseif verb == "list" then
		local watches = session:Watches ()
		if #watches == 0 then return Tell (key, "nb2_watch: none") end
		for _, watch in ipairs (watches) do Tell (key, string.format ("nb2_watch: #%d %s", watch.id, watch.text)) end
	elseif verb == "clear" then
		local id = args [2] and tonumber (args [2])
		if args [2] and not id then return Tell (key, WATCH_USAGE) end
		Tell (key, session:ClearWatch (id) and "nb2_watch: cleared" or "nb2_watch: no such watch")
	else
		return Tell (key, WATCH_USAGE)
	end
	if not session.selection then Tell (key, "nb2_watch: it watches the bots you select (nb2_select)") end
end

-- Names to give bots in a report: a bot's targetname, where it has one.
local function Names ()
	local names = {}
	for _, ent in ipairs (LiveBots ()) do
		local name = ent:GetName ()
		if name ~= "" then names [ent:EntIndex ()] = name end
	end
	return names
end

--- Reports what was recorded, step by step with its alerts, to the caller's console or to a file
--- under `garrysmod/data/nextbot2/reports/`; only the last so many seconds where given, and one
--- step a line as JSON with `json`.
function COMMANDS.nb2_report (key, args)
	local session = SessionOf (key)
	local toFile, json, seconds = false, false, nil
	for _, token in ipairs (args) do
		if token == "file" then
			toFile = true
		elseif token == "json" then
			json = true
		elseif tonumber (token) then
			seconds = tonumber (token)
		elseif token ~= "print" then
			return Tell (key, "nb2_report [print | file] [SECONDS] [json]")
		end
	end
	if not session.started then return Tell (key, "nb2_report: nothing tracked (nb2_track start)") end
	local options = { map = game.GetMap (), now = CurTime (), seconds = seconds, names = Names () }
	local lines = json and Trace.ReportJson (session, options) or Trace.Report (session, options)
	if not toFile then return PrintLines (key, lines) end
	local path = string.format ("%s%s-%s.txt", REPORTS, game.GetMap (), os.date ("%Y%m%d-%H%M%S"))
	file.CreateDir (REPORTS)
	file.Write (path, table.concat (lines, "\n") .. "\n")
	Tell (key, "nb2_report: wrote garrysmod/data/" .. path)
end

local ROUTES_USAGE = "nb2_routes record | stop | dump"

--- Records the selected bots' path searches, stops recording, or writes what was recorded under
--- `garrysmod/data/nextbot2/routes/`, to replay outside the game (`nextbot2.debug.route_record`).
function COMMANDS.nb2_routes (key, args)
	local verb, route = args [1], routes [key]
	if verb == "record" then
		local session = SessionOf (key)
		if not session.selection then return Tell (key, "nb2_routes: select bots first (nb2_select)") end
		routes [key] = { record = RouteRecord.New (game.GetMap ()), recording = true }
		Tell (key, "nb2_routes: recording the searches of " .. Trace.DescribeSelection (session.selection))
	elseif verb == "stop" then
		if not route then return Tell (key, "nb2_routes: nothing recorded (nb2_routes record)") end
		route.recording = false
		Tell (key, string.format ("nb2_routes: stopped, %d searches kept (nb2_routes dump writes them)",
			#route.record.searches))
	elseif verb == "dump" then
		if not route then return Tell (key, "nb2_routes: nothing recorded (nb2_routes record)") end
		local path = string.format ("%s%s-%s.dat", ROUTES, game.GetMap (), os.date ("%Y%m%d-%H%M%S"))
		file.CreateDir (ROUTES)
		file.Write (path, RouteRecord.Write (route.record))
		Tell (key, string.format ("nb2_routes: wrote %d searches to garrysmod/data/%s", #route.record.searches, path))
	else
		Tell (key, ROUTES_USAGE)
	end
end

-- Who sent each probe's follower, told once it is done.
local probers = setmetatable ({}, { __mode = "k" })

-- Where a probe's follower spawns: the first point, else the first spot round it clear for a
-- body (a selected bot's path starts where that bot stands), PROBE_SPREAD off, within the
-- probe's reach of the point.
local PROBE_SPREAD, PROBE_TRIES = 40, 8
local PROBE_HULL_MIN, PROBE_HULL_MAX = Vector (-16, -16, 0), Vector (16, 16, 72)

local function ProbeSpawn (point)
	for i = 0, PROBE_TRIES do
		local angle = (i - 1) / PROBE_TRIES * math.pi * 2
		local spot = i == 0 and point or point + Vector (math.cos (angle), math.sin (angle), 0) * PROBE_SPREAD
		local hull = util.TraceHull ({ start = spot + Vector (0, 0, 4), endpos = spot + Vector (0, 0, 4),
			mins = PROBE_HULL_MIN, maxs = PROBE_HULL_MAX, mask = MASK_NPCSOLID })
		if not hull.StartSolid then return spot end
	end
	return point
end

-- A probe's follower (npc_pathfollower) set walking points (anything with x, y, z) from the
-- first of them, or nil where it was refused (it says why).
local function SendProbe (points)
	local follower = ents.Create ("npc_pathfollower")
	if not IsValid (follower) then return nil end
	follower.ProbeManaged = true
	-- the follower's path and position take Vectors
	local vectors = {}
	for i, point in ipairs (points) do vectors [i] = Vector (point.x, point.y, point.z) end
	follower:SetPos (ProbeSpawn (vectors [1]))
	follower:Spawn ()
	if not (follower.state and follower.state.follower) then return nil end
	follower:GiveProbe (vectors)
	return follower
end

-- Each selected bot's paths, its locomotion's and its actions' (ENT:GetPaths), from where it
-- stands: the points a probe walks.
local function SelectedPaths (session)
	local walks = {}
	for _, ent in ipairs (LiveBots ()) do
		if session:Selects (BotOf (ent)) then
			for _, held in ipairs (ent:GetPaths ()) do
				local points = { ent:GetPos () }
				for _, segment in ipairs (held.path:GetAllSegments () or {}) do points [#points + 1] = segment.pos end
				walks [#walks + 1] = points
			end
		end
	end
	return walks
end

--- Has an `npc_pathfollower` walk the points, or one walk each selected bot's path, then selects
--- and tracks the followers, so that their findings are steps in the report. It needs the binary
--- module.
function COMMANDS.nb2_probe (key, args)
	local probe, why = Trace.ParseProbe (args)
	if not probe then return Tell (key, "nb2_probe: " .. why) end
	local session, walks = SessionOf (key), { probe.points }
	if probe.kind == "path" then
		if not session.selection then return Tell (key, "nb2_probe: select bots first (nb2_select), or give points") end
		walks = SelectedPaths (session)
		if #walks == 0 then return Tell (key, "nb2_probe: no selected bot has a path") end
	end
	local sent = {}
	for _, points in ipairs (walks) do
		local follower = SendProbe (points)
		if follower then
			probers [follower] = key
			sent [#sent + 1] = follower
		end
	end
	if #sent == 0 then return Tell (key, "nb2_probe: no follower could be made (is the binary loaded?)") end
	-- its steps reach a report only from bots a session traces
	local selection = #sent == 1 and Trace.ParseSelection ({ tostring (sent [1]:EntIndex ()) })
		or Trace.ParseSelection ({ "npc_pathfollower" })
	session:Select (selection)
	if not session.tracking then session:Track (Trace.ParseComponents ({}), CurTime ()) end
	Tell (key, string.format ("nb2_probe: %d follower(s) walking; selected and tracked as %s (nb2_report shows "
		.. "their steps)", #sent, Trace.DescribeSelection (selection)))
end

hook.Add ("NSPathFollowerProbed", "nextbot2.trace", function (follower, report)
	local key = probers [follower]
	if key == nil or key ~= CONSOLE and not IsValid (key) then return end
	Tell (key, string.format ("nb2_probe: #%d reached %d of %d points in %.1f s, %d findings", follower:EntIndex (),
		report.reached, report.points, report.seconds, #report.findings))
end)

-- The server console (rcon's) or a superadmin.
local function Allowed (ply) return not IsValid (ply) or ply:IsSuperAdmin () end

for name, run in pairs (COMMANDS) do
	concommand.Add (name, function (ply, _, args)
		if not Allowed (ply) then return end
		local key = KeyOf (ply)
		run (key, args)
		Mark ()
	end)
end
