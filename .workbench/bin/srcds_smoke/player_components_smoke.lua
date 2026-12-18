-- A bot player's components answering the engine from Lua (nextbot2.player.Locomotion, Body,
-- Vision, COMPONENTS), checked on a live server. Installed by run_srcds_smoke_linux.sh SERVER SECONDS
-- player_components_smoke.lua as an addon's lua/autorun/server file, NextBot2 and foundation linked
-- beside it. A nextbot_walker is made by player.CreateNextBot2, and its own locomotion
-- (BOT:GetComponent) is checked to read through to nextbot2.player.Locomotion and to be the one
-- the engine holds (engine.OverriddenComponents). The engine's own PathFollower is then updated on
-- it each tick from a Think hook, with no drive, so each Approach the follower asks reaches the
-- bot's Lua component, which counts it; the bot must walk to its goal by the keys its component's
-- goal makes. Every line starts "[smoke]", kept in data/ns_smoke.txt; a check that fails says "FAIL".

local function Say (...)
	local parts = { "[smoke]" }
	for _, part in ipairs ({ ... }) do parts [#parts + 1] = tostring (part) end
	local line = table.concat (parts, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

local function Fail (...) Say ("FAIL", ...) end

-- How far its goal lies from its start (across the ground), how level and how big an area it
-- stands in the middle of; how long the walk may take; how near the goal counts as there.
local NEAREST, FARTHEST, LEVEL, AREA_SIDE = 300, 900, 24, 96
local WALK_LIMIT, THERE = 20, 64

local function MeasureAcross (a, b) return math.sqrt ((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2) end

-- The goal: the centre of the first large level area within reach of start, in a fixed order.
local function FindGoal (start)
	local candidates = {}
	for _, area in ipairs (navmesh.GetAllNavAreas ()) do
		local centre = area:GetCenter ()
		local across = MeasureAcross (centre, start)
		if across >= NEAREST and across <= FARTHEST and math.abs (centre.z - start.z) <= LEVEL
			and area:GetSizeX () >= AREA_SIDE and area:GetSizeY () >= AREA_SIDE then
			candidates [#candidates + 1] = centre
		end
	end
	table.sort (candidates, function (a, b) return a.x < b.x or a.x == b.x and a.y < b.y end)
	return candidates [1], #candidates
end

local function Has (list, wanted)
	for _, value in ipairs (list or {}) do
		if value == wanted then return true end
	end
	return false
end

-- What is published on the collection, and what is gone.
local function CheckPublished ()
	local Player = nextbot2.player
	Say ("published", "Locomotion", type (Player.Locomotion), "Body", type (Player.Body), "Vision",
		type (Player.Vision),
		"COMPONENTS", type (Player.COMPONENTS), "actors", type (Player.actors))
	if Player.actors ~= nil then Fail ("nextbot2.player.actors is still published") end
	for kind, class in pairs ({ locomotion = Player.Locomotion, body = Player.Body, vision = Player.Vision }) do
		if Player.COMPONENTS [kind] ~= class then Fail ("COMPONENTS", kind, "is not its table") end
	end
end

local walk

local function Finish (status)
	hook.Remove ("Think", "nextsoldier/smoke/player-components")
	local pos = walk.ply:GetPos ()
	local left = MeasureAcross (pos, walk.goal)
	Say ("walk", status, "approaches", walk.approaches, "updates", walk.updates,
		"from", string.format ("%.1f", MeasureAcross (walk.start, walk.goal)), "left", string.format ("%.1f", left),
		"seconds", string.format ("%.2f", CurTime () - walk.began))
	if walk.approaches == 0 then Fail ("the follower's Approach never reached its Lua component") end
	if left > THERE then Fail ("it did not walk to its goal", string.format ("%.1f", left)) end
	walk.ply:Kick ("smoke")
	timer.Simple (1, function ()
		local panics, dropped = nextbot2.engine.DrainPanicPool ()
		Say ("done", "panics", util.TableToJSON (panics or {}), tostring (dropped))
	end)
end

local function Step ()
	if not walk.path:IsValid () then return Finish ("path let go") end
	if CurTime () - walk.began > WALK_LIMIT then return Finish ("timeout") end
	walk.path:Update (walk.ply)
	walk.updates = walk.updates + 1
end

local function StartWalk (ply, inputController)
	local engine = nextbot2.engine
	local own = inputController:GetComponent (ply, "locomotion")
	local class = inputController:GetComponentClass (ply, "locomotion")
	Say ("component", "class is Locomotion", tostring (class == nextbot2.player.Locomotion),
		"reads through", tostring (own ~= nil and getmetatable (own).__index == class),
		"its input controller", tostring (own ~= nil and own.inputController == inputController))
	if not own or getmetatable (own).__index ~= nextbot2.player.Locomotion then
		return Fail ("its locomotion does not read through to nextbot2.player.Locomotion")
	end
	if inputController.Actor ~= nil or inputController.ActorOf ~= nil then Fail ("Actor or ActorOf still answers") end
	local held = engine.OverriddenComponents (ply)
	Say ("held", util.TableToJSON (held))
	if not Has (held.locomotion, "Approach") then return Fail ("the engine holds no Approach of its locomotion") end
	local start = ply:GetPos ()
	local goal, count = FindGoal (start)
	Say ("start", tostring (start), "goal", tostring (goal), "candidates", tostring (count))
	if not goal then return Fail ("no goal on this map's mesh") end
	walk = { ply = ply, start = start, goal = goal, approaches = 0, updates = 0, began = CurTime () }
	-- its own table's Approach, counted, then the collection's: the engine calls it by name
	local Approach = nextbot2.player.Locomotion.Approach
	own.Approach = function (self, who, at)
		walk.approaches = walk.approaches + 1
		return Approach (self, who, at)
	end
	walk.path = Path ("Follow")
	local defaults = inputController.LocomotionDefaults
	local found = engine.ComputePath (
		walk.path,
		ply,
		goal,
		{
			clearance = nextbot2.host.current:PathClearance (ply),
			jumpHeight = defaults.MaxJumpHeight,
			deathDropHeight = defaults.DeathDropHeight,
			fit = inputController:GetBodyMeasures (ply)
		}
	)
	Say ("computed", tostring (found), "segments", tostring (#(walk.path:GetAllSegments () or {})))
	if not found then return Fail ("no path to its goal") end
	hook.Add ("Think", "nextsoldier/smoke/player-components", function ()
		local ok, err = pcall (Step)
		if not ok then
			hook.Remove ("Think", "nextsoldier/smoke/player-components")
			Fail ("step", tostring (err))
		end
	end)
end

local function StartRun ()
	Say ("refused", tostring (nextbot2.player.Refused ()))
	CheckPublished ()
	local ply, why = player.CreateNextBot2 ("ns_components")
	if not IsValid (ply) then return Fail ("no bot player", tostring (why)) end
	local inputController = nextbot2.player.InputController (ply)
	timer.Simple (1, function ()
		local ok, err = pcall (StartWalk, ply, inputController)
		if not ok then Fail ("walk", tostring (err)) end
	end)
end

hook.Add ("InitPostEntity", "nextsoldier/smoke/player-components", function () timer.Simple (3, function ()
	local ok, err = pcall (StartRun)
	if not ok then Fail ("run", tostring (err)) end
end) end)
