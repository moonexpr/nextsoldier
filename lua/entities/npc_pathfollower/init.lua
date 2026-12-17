-- npc_pathfollower, server side (shared.lua says what it is). A tool's follower
-- (ns_pathfollower: ToolManaged, ToolModel and ToolBounds set before it spawns) is
-- told SetGoal and Stop and answers as the stool's boxes say (Respond); a console's
-- is given a task (GiveTask) and reports how it went (NSPathFollowerDone); nb2_probe's
-- (ProbeManaged set before it spawns) is given points to walk (GiveProbe), tells each point
-- reached and each finding as a debug step, and reports them (NSPathFollowerProbed).
--
-- ns_pathfollower_send fromX fromY fromZ toX toY toZ [seconds]
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("shared.lua")
AddCSLuaFile ("vision/cl_vision.lua")
include ("shared.lua")
local PathFollower = include ("behavior/sv_behavior.lua")
local Task = include ("behavior/sv_task.lua")
local Probe = include ("behavior/sv_probe.lua")

local BaseClass = baseclass.Get ("base_nextbot2")
local Behavior = nextbot2.behavior

-- Its reports, under the server's data/ (one JSON file a task).
local REPORTS = "nextsoldier/pathfollower/"
local PROBE_REPORTS = "nextsoldier/probes/"
-- How far below it a nav area may be for a probe's follower to stand on the mesh.
local ON_MESH_BELOW = 72
-- How often the way it heads is told its clients.
local HEADING_EVERY = 0.1
-- Models whose run is TF2's multiplayer act, which a player model's acts do not find.
local RUN_ACTIVITY_MODELS =
{
	["models/player/scout.mdl"] = true,
	["models/bots/headless_hatman.mdl"] = true
}

util.AddNetworkString (ENT.PathMessage)

-- A tool's model and hull, the stool's choice, in place of its profile's.
function ENT:OnProfile ()
	if self.ToolModel then self.BodyDefaults.Model = self.ToolModel end
	if self.ToolBounds then self.BodyDefaults.CollisionBounds = self.ToolBounds end
end

function ENT:Initialize ()
	BaseClass.Initialize (self)
	-- refused (base_nextbot2 says why, and removes it)
	if not (self.state and self.state.debug) then return end
	-- no one's target
	self:AddFlags (FL_NOTARGET)
	self.state.follower =
	{
		-- what it does, and where it travels to (a tool's)
		behavior = "Idle",
		goal = nil,
		-- what it answers the yes-or-no queries
		responder = Behavior.Responder (),
		-- its task (a console's), its path as last sent its clients, and when it next tells
		-- them the way it heads
		task = nil,
		probe = nil,
		shownPath = nil,
		nextHeading = 0
	}
	self.state.net.overlay = self.ToolManaged == true
end

-- Its first action: a tool's waits idle, a probe's walks its points, a console's runs its task.
function ENT:GetInitialAction ()
	local purpose = self.ToolManaged and "tool" or self.ProbeManaged and "probe" or "task"
	return PathFollower.InitialAction (purpose)
end

-- Whether its actions may steer it: alive, and no climb under way.
function ENT:MayAct () return self:IsAlive () and not self:IsClimbing () end

function ENT:WantedBehavior () return self.state.follower.behavior end

-- It runs: a tool's only while it answers ShouldHurry yes.
function ENT:GetDesiredSpeed ()
	local locomotion = self.LocomotionDefaults
	local hurries = not self.ToolManaged or self.state.follower.responder:Answers ("ShouldHurry")
	return hurries and locomotion.RunSpeed or locomotion.WalkSpeed
end

function ENT:GetAnimation ()
	if not RUN_ACTIVITY_MODELS [self:GetModel ()] then return nil end
	if self.loco:GetVelocity ():Length2D () > 1 then return ACT_MP_RUN_PRIMARY, 1 end
	return ACT_MP_STAND_PRIMARY, 1
end

-------------------------------------------------------------------------------
-- A tool's follower

-- What it answers a query (a stool's box), and shows it answers.
function ENT:Respond (name, yes)
	self.state.follower.responder:Set (name, yes)
	self.state.net ["query" .. name] = yes
end

local function Behave (self, name)
	local follower = self.state.follower
	self:DebugBehaviorChanged (follower.behavior, name)
	follower.behavior = name
	self.state.net.behavior = name
end

-- Sent to goal: it travels there, its path planned afresh.
function ENT:SetGoal (goal)
	Behave (self, "Travel")
	self.state.follower.goal = goal
	local nw = self.state.net
	nw.goal, nw.heading = goal, vector_origin
	self:Repath ()
end

-- It stops where it is and waits, its momentum across the ground stopped.
function ENT:Stop ()
	Behave (self, "Idle")
	self.state.follower.goal = nil
	local nw = self.state.net
	nw.goal, nw.heading = vector_origin, vector_origin
	self:Repath ()
	local velocity = self.loco:GetVelocity ()
	self.loco:SetVelocity (Vector (0, 0, velocity.z))
end

-- Its path's points told its clients (none for no path), for its overlay.
function ENT:SendPath (path)
	local points = {}
	if path and path:IsValid () then
		for i, segment in ipairs (path:GetAllSegments () or {}) do
			if i > self.MaxPathPoints then break end
			points [i] = segment.pos
		end
	end
	net.Start (self.PathMessage)
	net.WriteEntity (self)
	net.WriteUInt (#points, 11)
	for _, point in ipairs (points) do net.WriteVector (point) end
	net.Broadcast ()
end

-- Its overlay kept up: its path sent as each is planned, and the way it heads every
-- HEADING_EVERY (toward its path's next waypoint, else its goal).
function ENT:ShowPath (now)
	local follower = self.state.follower
	local path = self:GetPath ()
	if path ~= follower.shownPath then
		follower.shownPath = path
		self:SendPath (path)
	end
	if now < follower.nextHeading then return end
	follower.nextHeading = now + HEADING_EVERY
	local waypoint = path and path:IsValid () and path:GetCurrentGoal ()
	local toward = waypoint and waypoint.pos or follower.goal
	local heading = toward and toward - self:GetPos () or Vector ()
	heading.z = 0
	if heading:Length2DSqr () > 0 then heading:Normalize () end
	self.state.net.heading = heading
end

-- Each update of a tool's follower (PathIdle, PathTravel): idle, held still; travelling,
-- along its path to its goal, stopping once there.
function ENT:UpdateToolBehavior ()
	local follower = self.state.follower
	if follower.behavior == "Idle" then
		local velocity = self.loco:GetVelocity ()
		if velocity.x ~= 0 or velocity.y ~= 0 then self.loco:SetVelocity (Vector (0, 0, velocity.z)) end
		if follower.shownPath then
			follower.shownPath = nil
			self:SendPath (nil)
		end
		return
	end
	self.state.loco:Follow (follower.goal, nil, CurTime ())
	self:ShowPath (CurTime ())
	if self:HasArrivedAt (follower.goal, Task.ARRIVE) then self:Stop () end
end

-------------------------------------------------------------------------------
-- A console's follower: its task

function ENT:GiveTask (goal, seconds)
	self.state.follower.task = Task.New (goal, self:GetPos (), CurTime (), seconds)
end

-- Each update of its task (PathTask): a nudge asked for taken, a step along its path, and
-- what that shows the task's rules (sv_task); done, its report.
function ENT:UpdateTask ()
	local task = self.state.follower.task
	if not task or task.done then return end
	-- a hop it asked for is taken as it next moves, its move answering "hopped" or "vaulted"
	local result = self.state.loco:Follow (task.goal, nil, CurTime ())
	local hop = (result == "hopped" or result == "vaulted") and result or nil
	local path = self:GetPath ()
	local valid = path and path:IsValid ()
	local waypoint = valid and path:GetCurrentGoal ()
	local status, asks = Task.Step (task,
		{
			pos = self:GetPos (),
			arrived = self:HasArrivedAt (task.goal, Task.ARRIVE),
			path = valid and path or nil,
			segments = function () return path:GetAllSegments () or {} end,
			result = result,
			hop = hop,
			waypoint = waypoint and waypoint.pos or nil
		}, CurTime ())
	if status then return self:FinishTask (status) end
	if asks.repath then self:Repath () end
	if asks.hop then self:Hop (asks.hop) end
end

-- Arrived or out of time: its report printed, saved and told; then it goes.
function ENT:FinishTask (status)
	local follower = self.state.follower
	local report = Task.Report (follower.task, status, self:GetPos (), CurTime (), game.GetMap ())
	local json = util.TableToJSON (report, true)
	MsgN ("[npc_pathfollower] " .. status .. ":\n" .. json)
	file.CreateDir (REPORTS)
	file.Write (string.format ("%s%s_%d_%d.json", REPORTS, report.map, self:EntIndex (), os.time ()), json)
	follower.report = report
	hook.Run ("NSPathFollowerDone", self, report)
	SafeRemoveEntityDelayed (self, 0)
end

-------------------------------------------------------------------------------
-- A probe's follower (nb2_probe)

function ENT:GiveProbe (points)
	self.state.follower.probe = Probe.New (points, CurTime ())
end

-- Each update of its probe (PathProbe): what it sees shown the probe's rules (sv_probe), the
-- order they give carried out, and each point reached and finding told as a debug step.
function ENT:UpdateProbe ()
	local probe = self.state.follower.probe
	if not probe or probe.done then return end
	local pos = self:GetPos ()
	local onMesh = IsValid (navmesh.GetNavArea (pos, ON_MESH_BELOW))
	local order = Probe.Step (probe, { pos = pos, onMesh = onMesh }, CurTime ())
	for _, event in ipairs (Probe.Untold (probe)) do
		self:DebugStep ("locomotion", "probe", Probe.Describe (event, #probe.points))
	end
	local kind = order.kind
	if kind == Probe.DONE then return self:FinishProbe () end
	if kind == Probe.RECOVER then
		self:SetPos (order.to)
		self:Repath ()
	elseif kind == Probe.HOP then
		self:Hop (order.to)
	else
		if kind == Probe.REPATH then self:Repath () end
		self.state.loco:Follow (order.to, nil, CurTime ())
	end
end

-- Done: its report printed, saved and told; then it goes.
function ENT:FinishProbe ()
	local follower = self.state.follower
	local report = Probe.Report (follower.probe, self:GetPos (), CurTime (), game.GetMap ())
	MsgN (string.format ("[nb2_probe] #%d reached %d of %d points in %.1f s, %d findings", self:EntIndex (),
		report.reached, report.points, report.seconds, #report.findings))
	for _, finding in ipairs (report.findings) do
		MsgN ("    " .. finding.t .. " s  " .. Probe.Describe (finding, report.points))
	end
	file.CreateDir (PROBE_REPORTS)
	file.Write (string.format ("%s%s_%d_%d.json", PROBE_REPORTS, report.map, self:EntIndex (), os.time ()),
		util.TableToJSON (report, true))
	follower.report = report
	hook.Run ("NSPathFollowerProbed", self, report)
	SafeRemoveEntityDelayed (self, 0)
end

concommand.Add ("ns_pathfollower_send", function (ply, _, args)
	if IsValid (ply) and not ply:IsSuperAdmin () then return end
	local n = {}
	for i = 1, 7 do n [i] = tonumber (args [i]) end
	if not (n [1] and n [2] and n [3] and n [4] and n [5] and n [6]) then
		print ("ns_pathfollower_send fromX fromY fromZ toX toY toZ [seconds]")
		return
	end
	local follower = ents.Create ("npc_pathfollower")
	follower:SetPos (Vector (n [1], n [2], n [3]))
	follower:Spawn ()
	-- refused (no NextSoldier binary): it said why, and goes
	if not (follower.state and follower.state.follower) then return end
	follower:GiveTask (Vector (n [4], n [5], n [6]), n [7])
	if IsValid (ply) then ply:AddCleanup ("npcs", follower) end
	print (string.format ("ns_pathfollower_send: #%d sent", follower:EntIndex ()))
end, nil, "Send a path follower (NextBot2, no fighting) from one point to another; it reports how it went "
	.. "when it arrives or its time runs out")
