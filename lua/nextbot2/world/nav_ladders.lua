-- Nav ladders as a map's func_simpleladders say they are, which GMod's generator does not build.
-- Valve's CNavMesh::BuildLadders makes a nav ladder of each func_simpleladder; GMod spawns the class
-- (a built-in one, which a Lua entity of the name cannot replace) but its generator builds none, so
-- its meshes come out without ladders and no route climbs one. NextBot2 builds the ladders the marks
-- lack, joins each to the areas at its foot and its top, and saves the mesh once.
--
-- A mark is { mins, maxs, open? }: a ladder's volume, and the side of its thin axis it is climbed
-- from (1 or -1), or nil to take the side with an area at its foot.
-- Spec(mins, maxs, open) -> { top, bottom (on the climbed face, centred across it), width, normal
--   (out toward the climber), axis ("x" or "y") }.
-- Missing(marks, ladders) -> the marks no ladder's foot stands at. A ladder is { bottom }.
-- Build(marks, ladders, ports) -> how many it made; saved once when any. Ports: Create(spec) ->
--   ladder, AreaNear(pos) -> an area or nil, Connect(ladder, area, "bottom" or "top"), Save().
-- GMod() -> those ports on GMod's navmesh; Marks(), Ladders() read the map's; Ensure() builds, or
--   answers nil while no mesh is loaded.
-- Install(hook, timer): on the server, Open read as the map's keyvalues arrive (GMod's func_simpleladder
--   is a built-in class, so a Lua entity of the name never spawns to read it), and the build run once
--   the mesh has loaded, which is after the map's entities are; OpenOf(ent) -> 1, -1 or nil.
local abs, ipairs, print, setmetatable, tonumber = math.abs, ipairs, print, setmetatable, tonumber
local G = _G -- GMod's navmesh, ents and Vector, read when called: the mesh loads after this does
module ("nextbot2.world.nav_ladders")

SAME_FOOT = 32 -- a ladder's foot this near a mark's (across the ground, and in height) is its
STEP_OFF = 24 -- how far off a ladder's face its foot's and top's areas are looked for

local OTHER = { x = "y", y = "x" }

function Spec (mins, maxs, open)
	local axis = maxs.x - mins.x < maxs.y - mins.y and "x" or "y"
	local across = OTHER [axis]
	local face = open > 0 and maxs [axis] or mins [axis]
	local middle = (mins [across] + maxs [across]) * 0.5
	local function At (z)
		local p = { z = z }
		p [axis], p [across] = face, middle
		return p
	end
	local normal = { x = 0, y = 0, z = 0 }
	normal [axis] = open
	return
	{
		axis = axis,
		normal = normal,
		width = maxs [across] - mins [across],
		bottom = At (mins.z),
		top = At (maxs.z)
	}
end

local function Stands (ladder, foot)
	return abs (ladder.bottom.x - foot.x) <= SAME_FOOT and abs (ladder.bottom.y - foot.y) <= SAME_FOOT and
		abs (ladder.bottom.z - foot.z) <= SAME_FOOT
end

-- Its foot without a side: the volume's centre at its base, so either side's ladder stands at it.
local function Foot (mark)
	return { x = (mark.mins.x + mark.maxs.x) * 0.5, y = (mark.mins.y + mark.maxs.y) * 0.5, z = mark.mins.z }
end

function Missing (marks, ladders)
	local missing = {}
	for _, mark in ipairs (marks) do
		local foot, found = Foot (mark), false
		for _, ladder in ipairs (ladders) do
			if Stands (ladder, foot) then
				found = true
				break
			end
		end
		if not found then missing [#missing + 1] = mark end
	end
	return missing
end

local function Off (p, normal, distance)
	return { x = p.x + normal.x * distance, y = p.y + normal.y * distance, z = p.z }
end

-- Its spec and the areas at its foot (off its face) and its top (past it), or nil when one lacks.
local function Place (mark, ports)
	for _, open in ipairs (mark.open and { mark.open } or { -1, 1 }) do
		local spec = Spec (mark.mins, mark.maxs, open)
		local bottom = ports.AreaNear (Off (spec.bottom, spec.normal, STEP_OFF))
		if bottom then
			local top = ports.AreaNear (Off (spec.top, spec.normal, -STEP_OFF))
			if top then return spec, bottom, top end
			return nil
		end
	end
end

function Build (marks, ladders, ports)
	local made = 0
	for _, mark in ipairs (Missing (marks, ladders)) do
		local spec, bottom, top = Place (mark, ports)
		if spec then
			local ladder = ports.Create (spec)
			ports.Connect (ladder, bottom, "bottom")
			ports.Connect (ladder, top,    "top")
			made = made + 1
		end
	end
	if made > 0 then ports.Save () end
	return made
end

-- GMod's side, on the server

local function V (p) return G.Vector (p.x, p.y, p.z) end

function GMod ()
	return
	{
		Create = function (spec)
			return G.navmesh.CreateNavLadder (V (spec.top), V (spec.bottom), spec.width, V (spec.normal), 0)
		end,
		AreaNear = function (pos)
			local area = G.navmesh.GetNearestNavArea (V (pos), false, 128, false, true)
			return area and area:IsValid () and area or nil
		end,
		-- GMod's ConnectTo places the area itself, by where it is (a top area in the slot its side
		-- says: forward, behind, left or right), and clears what a Set*Area put there first
		Connect = function (ladder, area)
			ladder:ConnectTo (area)
			area:ConnectTo (ladder)
		end,
		Save = function () G.navmesh.Save () end
	}
end

function Marks ()
	local marks = {}
	for _, ent in ipairs (G.ents.FindByClass ("func_simpleladder")) do
		local mins, maxs = ent:WorldSpaceAABB ()
		marks [#marks + 1] = { mins = mins, maxs = maxs, open = OpenOf (ent) }
	end
	return marks
end

-- The mesh's ladders, found from its areas (GMod lists no ladders whole).
function Ladders ()
	local ladders, seen = {}, {}
	for _, area in ipairs (G.navmesh.GetAllNavAreas ()) do
		for _, ladder in ipairs (area:GetLadders ()) do
			local id = ladder:GetID ()
			if not seen [id] then
				seen [id] = true
				ladders [#ladders + 1] = { bottom = ladder:GetBottom () }
			end
		end
	end
	return ladders
end

-- How many it made, or nil while no mesh is loaded (it loads after the map's entities do).
function Ensure ()
	if not G.navmesh.IsLoaded () then return nil end
	return Build (Marks (), Ladders (), GMod ())
end

-- The map's word, as it arrives

local opens = setmetatable ({}, { __mode = "k" })

function OpenOf (ent) return opens [ent] end

local RETRY = "nextbot2.world.nav_ladders"

function Install (hook, timer)
	hook.Add ("EntityKeyValue", RETRY, function (ent, key, value)
		if ent:GetClass () ~= "func_simpleladder" or key:lower () ~= "open" then return end
		local open = tonumber (value)
		opens [ent] = (open == 1 or open == -1) and open or nil
	end)
	local function Build ()
		local made = Ensure ()
		if made == nil then return false end
		timer.Remove (RETRY)
		if made > 0 then print ("nextbot2: built " .. made .. " nav ladder(s) from func_simpleladder, saved") end
		return true
	end
	-- the mesh loads after the map's entities: until it has, asked again each second, for a minute
	hook.Add ("InitPostEntity", RETRY, function ()
		if not Build () then timer.Create (RETRY, 1, 60, Build) end
	end)
end
