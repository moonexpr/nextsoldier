-- VInputCmd, a global library: the user command a CLuaNextBotPlayer is given (nextbot2.player), a
-- player's keys and mouse as a value, in the shape of what the engine's CUserCmd carries from a
-- client each tick. The binary's VInputs make the same shape each tick they are dispatched
-- (engine.VInputCmd). Calling the library makes one, as Vector makes a vector: VInputCmd (fields)
-- is New (fields), parsed once and refused whole when any field is not one. A command is a value:
-- its methods (With, Press, Release, Hold, Has, Apply) read it or make another, and Apply writes it
-- onto the engine's CUserCmd as the bot player's StartCommand. This file's module,
-- nextbot2.player.vinputcmd, is the same table.
--
-- Its fields: buttons (Source's IN_ bits: a mask, or a list of names of BUTTONS), forward,
-- side and up (its moves, Source's units a second: side positive to the right), pitch, yaw and
-- roll (its eyes, Source's degrees: pitch positive looking down, yaw 0 along +x; none: its
-- eyes are kept as they are), mousedx and mousedy (how far a player's mouse moved this tick, in
-- counts: mousedx positive turning right, mousedy positive looking down; they move no eyes, which
-- pitch and yaw set, and are there for what reads a player's mouse), impulse (0-255), weapon (the
-- class it switches to, or none).
local atan2, deg, rad, cos, sin, sqrt = math.atan2, math.deg, math.rad, math.cos, math.sin, math.sqrt
local floor, max, min = math.floor, math.max, math.min
local bor, band, bnot = bit.bor, bit.band, bit.bnot
local error, ipairs, pairs, setmetatable, tostring, type = error, ipairs, pairs, setmetatable, tostring, type
local G = _G
module ("nextbot2.player.vinputcmd")

--- Degrees one mouse count turns the eyes at a sensitivity of 1: Source's `m_yaw` and `m_pitch`
--- defaults.
---@type number
DEGREES_PER_COUNT = 0.022

--- The sensitivity mouse counts are reckoned at when none is given: an assumption, not a reading of
--- any player's convar.
---@type number
SENSITIVITY = 3

--- Source's button bits (`in_buttons.h`), each by the name of its `+` console command: `attack` 1,
--- `jump` 2, `duck` 4 and so on, to `grenade2` at 16777216.
---@type table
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

--- A mask of the buttons named. A name that is no button is refused with an error naming it.
---@param names table A list of button names, each a key of `BUTTONS`.
---@return number mask The buttons' bits, together.
function Buttons (names)
	local mask = 0
	for _, name in ipairs (names) do
		local button = BUTTONS [name]
		if not button then error ("no button " .. tostring (name), 2) end
		mask = bor (mask, button)
	end
	return mask
end

--- Whether a mask has a button pressed. The name is not checked: one that is no button raises an
--- error from the bit operation, as it does for `Press` and `Release`.
---@param mask number A mask of buttons.
---@param name string A button's name, a key of `BUTTONS`.
---@return boolean pressed True where the button's bit is set.
function Has (mask, name) return band (mask, BUTTONS [name]) ~= 0 end

--- A mask with a button pressed too.
---@param mask number A mask of buttons.
---@param name string A button's name, a key of `BUTTONS`.
---@return number mask The mask with the button's bit set.
function Press (mask, name) return bor (mask, BUTTONS [name]) end
--- A mask with a button let go.
---@param mask number A mask of buttons.
---@param name string A button's name, a key of `BUTTONS`.
---@return number mask The mask with the button's bit cleared.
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

local function Count (field, value)
	Number (field, value)
	if value < -32768 or value > 32767 or value ~= floor (value) then Refuse (field, value, "is not a mouse count") end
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
	mousedx = Count,
	mousedy = Count,
	impulse = Byte,
	weapon  = ClassName
}

local DEFAULTS =
{
	buttons = 0,
	forward = 0,
	side    = 0,
	up      = 0,
	mousedx = 0,
	mousedy = 0,
	impulse = 0
}

local Command =
{
	__newindex = function (_, field) error ("a user command is a value: " .. tostring (field) .. " is not set", 2) end
}

--- A user command: its fields are read as a table's (`cmd.buttons`, `cmd.yaw`) and none can be set.
--- Its methods read it or make another command from it; the library's functions of the same names
--- work on a bare button mask instead.
---@class nextbot2.player.vinputcmd.VInputCmd
local Methods = {}

-- A command of these values: a field reads its value, any other name the command's methods.
local function Freeze (values)
	return setmetatable ({},
	{
		__index = function (_, key)
			local value = values [key]
			if value ~= nil then return value end
			return Methods [key]
		end,
		__newindex = Command.__newindex
	})
end

-- A copy of cmd with these buttons, and this impulse where one is given.
local function Copy (cmd, buttons, impulse)
	local values = {}
	for name in pairs (FIELDS) do values [name] = cmd [name] end
	values.buttons = buttons
	if impulse then values.impulse = impulse end
	return Freeze (values)
end

--- A copy of the command with more buttons pressed, and another impulse where one is given.
---@param mask number The buttons to press as well as its own.
---@param impulse? number Its impulse, or nil to keep its own.
---@return table cmd The new command.
function Methods:With (mask, impulse) return Copy (self, bor (self.buttons, mask), impulse) end

--- A copy of the command with the button named pressed.
---@param name string A button's name, a key of `BUTTONS`.
---@return table cmd The new command.
function Methods:Press (name) return Copy (self, Press (self.buttons, name)) end

--- A copy of the command with the button named let go.
---@param name string A button's name, a key of `BUTTONS`.
---@return table cmd The new command.
function Methods:Release (name) return Copy (self, Release (self.buttons, name)) end

--- A copy of the command after a `+` or `-` console command: `+name` presses the button named and
--- `-name` lets it go, names free of case (`nextbot2.player.commands.Hold`).
---@param word string The console command, such as `"+jump"`.
---@return table|nil cmd The new command, or nil for a word that is no `+` or `-` command.
function Methods:Hold (word)
	local held = G.nextbot2.player.commands.Hold (self.buttons, word)
	return held and Copy (self, held) or nil
end

--- Whether the command has the button named pressed.
---@param name string A button's name, a key of `BUTTONS`.
---@return boolean pressed True while it is.
function Methods:Has (name) return Has (self.buttons, name) end

--- Writes the command onto the engine's `CUserCmd`, as `Apply` does.
---@param target CUserCmd The engine's command, as GMod's `StartCommand` hook hands it.
---@param angle function Makes the engine's Angle of a pitch, a yaw and a roll: GMod's `Angle`.
---@return nil
function Methods:Apply (target, angle) return Apply (self, target, angle) end

--- Makes a user command of the fields given, each parsed. An unknown field, or one that is not
--- what its name says, refuses the whole command with an error naming it: a mask that is negative
--- or not whole, a button name that does not exist, an impulse outside 0 to 255, a weapon that is
--- not a string, a number that is NaN. Its eyes are a pitch and a yaw together, or neither.
---@param fields table Any of the fields (`buttons`, `forward`, `side`, `up`, `pitch`, `yaw`, `roll`,
--- `impulse`, `weapon`); those left out take their defaults.
---@return table cmd The user command, a value whose fields cannot be set.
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

--- A copy of a user command with more buttons pressed, and another impulse where one is given.
---@param cmd table The user command.
---@param mask number The buttons to press as well as its own.
---@param impulse? number Its impulse, or nil to keep the command's own.
---@return table cmd The new user command.
function With (cmd, mask, impulse) return Copy (cmd, bor (cmd.buttons, mask), impulse) end

--- The forward and side moves that carry a player one way while its eyes look along another. A
--- player's moves are relative to where it looks, so walking one way while looking another needs
--- both.
---@param eyeYaw number Where its eyes look, a yaw in degrees.
---@param moveYaw number Where it goes, a yaw in degrees.
---@param speed number How fast it goes, in units a second.
---@return number forward The forward move, in units a second.
---@return number side The side move, in units a second, positive to the right.
function Steer (eyeYaw, moveYaw, speed)
	local off = rad (moveYaw - eyeYaw)
	return speed * cos (off), -speed * sin (off)
end

-- An angle in (-180, 180].
local function Normal (a)
	a = a % 360
	if a > 180 then a = a - 360 end
	return a
end

-- Whole counts for a turn of degrees at perCount degrees a count, with the remainder carried in
-- rest [key]; clamped to a short, as CUserCmd holds them.
local function Counts (degrees, perCount, rest, key)
	local exact = degrees / perCount + rest [key]
	local whole = max (-32768, min (32767, floor (exact + 0.5)))
	rest [key] = exact - whole
	return whole
end

--- A turn of the eyes as a player's mouse would make it: the counts across and up and down, and where
--- the eyes end. With a sensitivity the eyes go a whole count at a time and the rest of the turn is
--- left for the next tick, as a player's are; without one the eyes go where they were sent and the
--- counts follow them, the remainder carried in `rest`. The binary's VInputs reckon theirs the same
--- way.
---@param pitch number The eyes' pitch now, in degrees.
---@param yaw number The eyes' yaw now, in degrees.
---@param toPitch number The pitch the turn sends them to, in degrees.
---@param toYaw number The yaw the turn sends them to, in degrees.
---@param sensitivity number|nil The mouse's sensitivity, or nil to reckon the counts at `SENSITIVITY` and move the eyes as sent.
---@param rest table `{ x = 0, y = 0 }`, the remainders carried from tick to tick; updated.
---@return number mousedx The counts across, positive turning right.
---@return number mousedy The counts up and down, positive looking down.
---@return number pitch The eyes' new pitch, in degrees.
---@return number yaw The eyes' new yaw, in degrees.
function Mouse (pitch, yaw, toPitch, toYaw, sensitivity, rest)
	local perCount = DEGREES_PER_COUNT * (sensitivity or SENSITIVITY)
	if sensitivity then
		rest.x, rest.y = 0, 0
		local dx = Counts (-Normal (toYaw - yaw), perCount, rest, "x")
		local dy = Counts (toPitch - pitch, perCount, rest, "y")
		rest.x, rest.y = 0, 0
		return dx, dy, pitch + dy * perCount, Normal (yaw - dx * perCount)
	end
	local dx = Counts (-Normal (toYaw - yaw), perCount, rest, "x")
	local dy = Counts (toPitch - pitch, perCount, rest, "y")
	return dx, dy, toPitch, toYaw
end

--- The pitch and yaw from one point to another.
---@param eye Vector|table The point looked from: a Vector, or a table of `x`, `y` and `z`.
---@param at Vector|table The point looked at, in either form.
---@return number pitch In degrees, positive looking down.
---@return number yaw In degrees, 0 along +x.
function AnglesTo (eye, at)
	local dx, dy, dz = at.x - eye.x, at.y - eye.y, at.z - eye.z
	return deg (atan2 (-dz, sqrt (dx * dx + dy * dy))), deg (atan2 (dy, dx))
end

--- Writes a user command onto the engine's `CUserCmd`, replacing what it held: its buttons, moves,
--- mouse counts and impulse, and its eyes where the command has them. The command's weapon is not applied here:
--- selecting it is the player's (`ply:SelectWeapon`), which `BOT:StartCommand` does.
---@param cmd table The user command.
---@param target CUserCmd The engine's command, as GMod's `StartCommand` hook hands it.
---@param angle function Makes the engine's Angle of a pitch, a yaw and a roll: GMod's `Angle`.
---@return nil
function Apply (cmd, target, angle)
	target:ClearMovement ()
	target:ClearButtons ()
	target:SetButtons (cmd.buttons)
	target:SetForwardMove (cmd.forward)
	target:SetSideMove (cmd.side)
	target:SetUpMove (cmd.up)
	target:SetImpulse (cmd.impulse)
	target:SetMouseX (cmd.mousedx)
	target:SetMouseY (cmd.mousedy)
	if cmd.yaw then target:SetViewAngles (angle (cmd.pitch, cmd.yaw, cmd.roll or 0)) end
end

-- The library as the global VInputCmd, which makes a command when called: VInputCmd (fields) is
-- New (fields), and VInputCmd () a command of the defaults.
G.VInputCmd = setmetatable (_M, { __call = function (_, fields) return New (fields or {}) end })
