-- The user command a CLuaNextBotPlayer is given (nextsoldier.player): a player's keys as a
-- value, what the engine's CUserCmd carries from a client each tick. Parsed once from a table
-- (New), refused whole when any field is not one, and written onto the engine's CUserCmd
-- (Apply) as the bot's StartCommand. A command is a value: With makes another.
--
-- Its fields: buttons (Source's IN_ bits: a mask, or a list of names of BUTTONS), forward,
-- side and up (its moves, Source's units a second: side positive to the right), pitch, yaw and
-- roll (its eyes, Source's degrees: pitch positive looking down, yaw 0 along +x; none: its
-- eyes are kept as they are), impulse (0-255), weapon (the class it switches to, or none).
local atan2, deg, rad, cos, sin, sqrt = math.atan2, math.deg, math.rad, math.cos, math.sin, math.sqrt
local floor = math.floor
local bor, band, bnot = bit.bor, bit.band, bit.bnot
local error, ipairs, pairs, setmetatable, tostring, type = error, ipairs, pairs, setmetatable, tostring, type
module ("nextsoldier.player.usercmd")

-- Source's in_buttons.h, by the name of its + command.
BUTTONS =
{
	attack    = 1,
	jump      = 2,
	duck      = 4,
	forward   = 8,
	back      = 16,
	use       = 32,
	cancel    = 64,
	left      = 128,
	right     = 256,
	moveleft  = 512,
	moveright = 1024,
	attack2   = 2048,
	run       = 4096,
	reload    = 8192,
	alt1      = 16384,
	alt2      = 32768,
	score     = 65536,
	speed     = 131072,
	walk      = 262144,
	zoom      = 524288,
	weapon1   = 1048576,
	weapon2   = 2097152,
	bullrush  = 4194304,
	grenade1  = 8388608,
	grenade2  = 16777216
}

-- What a field is, by its name: each parses a value given for it, or refuses it.
local function Refuse (field, value, why)
	error ("a user command's " .. field .. " " .. why .. " (" .. tostring (value) .. ")", 4)
end

local function Number (field, value)
	if type (value) ~= "number" or value ~= value then Refuse (field, value, "is not a number") end
	return value
end

-- A mask of the buttons named.
function Buttons (names)
	local mask = 0
	for _, name in ipairs (names) do
		local button = BUTTONS [name]
		if not button then error ("no button " .. tostring (name), 2) end
		mask = bor (mask, button)
	end
	return mask
end

-- Whether a mask has the button named pressed.
function Has (mask, name) return band (mask, BUTTONS [name]) ~= 0 end

-- The mask with the button named pressed, and let go.
function Press (mask, name) return bor (mask, BUTTONS [name]) end
function Release (mask, name) return band (mask, bnot (BUTTONS [name])) end

local function Mask (field, value)
	if type (value) == "table" then
		for _, name in ipairs (value) do
			if not BUTTONS [name] then Refuse (field, name, "names no button") end
		end
		return Buttons (value)
	end
	Number (field, value)
	if value < 0 or value ~= floor (value) then Refuse (field, value, "is not a mask") end
	return value
end

local function Byte (field, value)
	Number (field, value)
	if value < 0 or value > 255 or value ~= floor (value) then Refuse (field, value, "is not a byte") end
	return value
end

local function ClassName (field, value)
	if type (value) ~= "string" then Refuse (field, value, "is not a class name") end
	return value
end

local FIELDS =
{
	buttons = Mask,
	forward = Number,
	side    = Number,
	up      = Number,
	pitch   = Number,
	yaw     = Number,
	roll    = Number,
	impulse = Byte,
	weapon  = ClassName
}

local DEFAULTS =
{
	buttons = 0,
	forward = 0,
	side    = 0,
	up      = 0,
	impulse = 0
}

local Command =
{
	__newindex = function (_, field) error ("a user command is a value: " .. tostring (field) .. " is not set", 2) end
}

local function Freeze (values)
	return setmetatable ({}, { __index = values, __newindex = Command.__newindex })
end

-- A user command of the fields given (a table as described above), each parsed; an unknown
-- field, or one that is not what its name says, refuses the whole of it. Its eyes are both
-- pitch and yaw, or neither.
function New (fields)
	local values = {}
	for name, default in pairs (DEFAULTS) do values [name] = default end
	for name, value in pairs (fields) do
		local parse = FIELDS [name]
		if not parse then Refuse (tostring (name), value, "is no field") end
		values [name] = parse (name, value)
	end
	if (values.pitch == nil) ~= (values.yaw == nil) then
		error ("a user command's eyes are a pitch and a yaw, or neither", 2)
	end
	return Freeze (values)
end

-- The command with the buttons in mask pressed too, and the impulse given (nil: its own).
function With (cmd, mask, impulse)
	local values = {}
	for name in pairs (FIELDS) do values [name] = cmd [name] end
	values.buttons = bor (cmd.buttons, mask)
	if impulse then values.impulse = impulse end
	return Freeze (values)
end

-- The forward and side moves that go along moveYaw at speed while the eyes look along eyeYaw.
function Steer (eyeYaw, moveYaw, speed)
	local off = rad (moveYaw - eyeYaw)
	return speed * cos (off), -speed * sin (off)
end

-- The pitch and yaw from an eye to a point.
function AnglesTo (eye, at)
	local dx, dy, dz = at.x - eye.x, at.y - eye.y, at.z - eye.z
	return deg (atan2 (-dz, sqrt (dx * dx + dy * dy))), deg (atan2 (dy, dx))
end

-- Writes the command onto the engine's CUserCmd, replacing what it held: its buttons, moves
-- and impulse, and its eyes when it has them (angle(pitch, yaw, roll) makes the engine's
-- Angle). Its weapon is the player's to select.
function Apply (cmd, target, angle)
	target:ClearMovement ()
	target:ClearButtons ()
	target:SetButtons (cmd.buttons)
	target:SetForwardMove (cmd.forward)
	target:SetSideMove (cmd.side)
	target:SetUpMove (cmd.up)
	target:SetImpulse (cmd.impulse)
	if cmd.yaw then target:SetViewAngles (angle (cmd.pitch, cmd.yaw, cmd.roll or 0)) end
end
