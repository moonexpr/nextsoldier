-- A sandbox player's base, blocked out: the first pass of a build, its shape and nothing more.
-- Four walls of upright plates round a square on its site, `size` plates a side and `height`
-- rows high, the way it faces (yaw, degrees) its front, and the front's middle column left
-- open for a doorway. Pure: points and angles are plain { x, y, z } and { p, y, r } tables,
-- the caller's to make the game's of.
--
-- A spec: size (plates a side, at least 1), height (rows, at least 1), block (a plate's edge,
-- units), model (the plate's model). A plate's model lies flat; on its edge (roll 90) it faces
-- along its yaw's left, so a front or back plate is turned a quarter more than the base.
local error, math_cos, math_floor, math_rad, math_sin, type = error, math.cos, math.floor, math.rad, math.sin, type
module ("nextsoldier.player.sandbox.blockout")

local function Check (spec)
	if type (spec) ~= "table" then error ("a blockout spec is a table", 3) end
	if type (spec.size) ~= "number" or spec.size < 1 then error ("a blockout needs a size of at least 1", 3) end
	if type (spec.height) ~= "number" or spec.height < 1 then error ("a blockout needs a height of at least 1", 3) end
	if type (spec.block) ~= "number" or spec.block <= 0 then error ("a blockout needs a block's edge", 3) end
	if type (spec.model) ~= "string" then error ("a blockout needs a plate's model", 3) end
end

-- The way it faces and its left, across the ground, at yaw degrees.
local function Axes (yaw)
	local r = math_rad (yaw)
	local c, s = math_cos (r), math_sin (r)
	return { x = c, y = s }, { x = -s, y = c }
end

-- The column of the front left open.
local function DoorColumn (spec) return math_floor (spec.size / 2) end

-- The width of its square, the open ground a site needs.
function Footprint (spec)
	Check (spec)
	return spec.size * spec.block
end

-- The plates of a base on site facing yaw: a list of { model, pos, ang }, the front's first.
function Plan (site, yaw, spec)
	Check (spec)
	local forward, left = Axes (yaw)
	local half, b = spec.size * spec.block / 2, spec.block
	local blocks = {}
	-- a wall: its middle `out` along `normal`, its plates along `along`, turned to `turn`
	local function Wall (normal, along, turn, door)
		for column = 0, spec.size - 1 do
			if column ~= door then
				local offset = (column - (spec.size - 1) / 2) * b
				for row = 0, spec.height - 1 do
					blocks [#blocks + 1] =
					{
						model = spec.model,
						pos =
						{
							x = site.x + normal.x * half + along.x * offset,
							y = site.y + normal.y * half + along.y * offset,
							z = site.z + b / 2 + row * b
						},
						ang = { p = 0, y = turn, r = 90 }
					}
				end
			end
		end
	end
	local back, right = { x = -forward.x, y = -forward.y }, { x = -left.x, y = -left.y }
	Wall (forward, left, yaw + 90, DoorColumn (spec))
	Wall (back,  left,    yaw + 90)
	Wall (left,  forward, yaw)
	Wall (right, forward, yaw)
	return blocks
end

-- The middle of its doorway, on the ground: where it looks out from inside.
function Door (site, yaw, spec)
	Check (spec)
	local forward = Axes (yaw)
	local half = spec.size * spec.block / 2
	return { x = site.x + forward.x * half, y = site.y + forward.y * half, z = site.z }
end
