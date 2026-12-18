-- Where a soldier's head looks, apart from where it aims: the player
-- model's head_yaw and head_pitch, over the aim_yaw and aim_pitch its gun
-- follows. The clients turn the head (base_nextsoldier's client Think); the
-- server only says where to look a while (a repath's new way).
--
-- Positions are { x, y, z }; angles are degrees, Source's: yaw to the left
-- positive, pitch below the eye positive. Turn is C_HL2MP_Player::UpdateLookAt's.
local atan2, deg, sqrt, huge, ipairs = math.atan2, math.deg, math.sqrt, math.huge, ipairs
module ("nextbot2.body.gaze")

--- How far a head turns to either side (`YAW_LIMIT`) and up or down (`PITCH_LIMIT`), in degrees.
YAW_LIMIT, PITCH_LIMIT = 75, 45
-- The head turns TURN_RATE degrees a second, as an HL2MP player's.
--- People within `LOOK_RANGE` units are looked at as they pass, a hint holds the head `HINT_SECONDS`
--- seconds, and the head turns `TURN_RATE` degrees a second.
LOOK_RANGE, HINT_SECONDS, TURN_RATE = 300, 3, 130

local function Wrap (angle)
	return (angle + 180) % 360 - 180
end

--- The angles of a target from the way the body faces, its pitch held to `PITCH_LIMIT`.
---@param eye table Where the eyes are, as `{ x, y, z }`.
---@param facing number The yaw the body faces, in degrees.
---@param target table The target, as `{ x, y, z }`.
---@return number? yaw The target's yaw from the facing, in degrees; nil where it is past `YAW_LIMIT`,
--- which a head does not turn to.
---@return number? pitch Its pitch, in degrees.
function Toward (eye, facing, target)
	local dx, dy, dz = target.x - eye.x, target.y - eye.y, (target.z or 0) - (eye.z or 0)
	local yaw = Wrap (deg (atan2 (dy, dx)) - facing)
	if yaw > YAW_LIMIT or yaw < -YAW_LIMIT then return nil end
	local pitch = -deg (atan2 (dz, sqrt (dx * dx + dy * dy)))
	if pitch > PITCH_LIMIT then pitch = PITCH_LIMIT elseif pitch < -PITCH_LIMIT then pitch = -PITCH_LIMIT end
	return yaw, pitch
end

local function DistanceSquared (a, b)
	local dx, dy, dz = b.x - a.x, b.y - a.y, (b.z or 0) - (a.z or 0)
	return dx * dx + dy * dy + dz * dz
end

--- The angles the head turns to. In a fight it is the enemy where the head turns to it, else along the
--- aim; else the hint where the head turns to it; else the nearest of the people within `LOOK_RANGE`
--- it turns to; else ahead.
---@param view table `{ fighting, enemy, eye, facing, hint, people }`: whether it fights, the enemy (a
--- point where it really is, or nil), the eyes, the yaw the body faces, the hint (a point, or nil),
--- and the people (a list of points).
---@return number yaw The yaw, in degrees from the facing.
---@return number pitch The pitch, in degrees.
function Goal (view)
	local eye, facing = view.eye, view.facing
	if view.fighting then
		if not view.enemy then return 0, 0 end
		local yaw, pitch = Toward (eye, facing, view.enemy)
		if yaw then return yaw, pitch end
		return 0, 0
	end
	if view.hint then
		local yaw, pitch = Toward (eye, facing, view.hint)
		if yaw then return yaw, pitch end
	end
	local bestYaw, bestPitch, nearest = 0, 0, LOOK_RANGE * LOOK_RANGE
	for _, person in ipairs (view.people) do
		local d = DistanceSquared (eye, person)
		if d <= nearest then
			local yaw, pitch = Toward (eye, facing, person)
			if yaw then bestYaw, bestPitch, nearest = yaw, pitch, d end
		end
	end
	return bestYaw, bestPitch
end

--- How far the head turns in a time: `TURN_RATE`'s worth, or as far as it must where it is urgent (a
--- fight begun, a hit), which is a snap.
---@param seconds number The time, in seconds.
---@param urgent boolean Whether the turn is urgent.
---@return number step The most it turns, in degrees; `math.huge` where it is urgent.
function Step (seconds, urgent)
	if urgent then return huge end
	return TURN_RATE * seconds
end

--- An angle turned toward another by at most a step.
---@param current number The angle, in degrees.
---@param goal number The angle it turns toward, in degrees.
---@param step number The most it turns, in degrees.
---@return number angle The angle turned.
function Approach (current, goal, step)
	if goal > current then
		current = current + step
		return current > goal and goal or current
	end
	current = current - step
	return current < goal and goal or current
end

--- The head's new yaw: turned toward its goal by `Approach`, then back by what the body turned since,
--- so a turning body does not drag the head past its goal, and held to `YAW_LIMIT`.
---@param current number The head's yaw, in degrees.
---@param goal number The yaw it turns toward, in degrees.
---@param step number The most it turns, in degrees.
---@param bodyTurned number How far the body turned since, in degrees, left positive.
---@return number yaw The head's yaw.
function Turn (current, goal, step, bodyTurned)
	local yaw = Approach (current, goal, step) - bodyTurned
	if yaw > YAW_LIMIT then return YAW_LIMIT end
	if yaw < -YAW_LIMIT then return -YAW_LIMIT end
	return yaw
end
