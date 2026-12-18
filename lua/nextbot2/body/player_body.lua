-- A soldier in a player's body (the AI war's actor soldiers), driven as TF2's
-- actors drive theirs (PlayerBody, PlayerLocomotion): each tick, where it is
-- sent, where it looks and what it shoots become the command a player's
-- keys would make. Its moves and its aim are apart, as a player's are: it
-- walks one way (the command's move angles) and looks another (its eyes),
-- turning no faster than TURN_RATE.
--
-- Its aim at an enemy pans as a hand does (Pan): a spring and damper
-- pulling it onto where it believes the enemy is (its vision's estimate),
-- matching the enemy's own sweep across its view by its pursuit gain. A
-- quick hand (damping under 1) overshoots and settles; pursuit under 1
-- trails a crossing enemy; a slow one (low frequency) is late onto it. Its
-- gun fires where it points: every miss is its aim's, not the gun's.
--
-- Angles are Source's, in degrees: yaw 0 along +x, 90 along +y; pitch
-- positive looking down.
local abs, atan2, deg, pi, sqrt = math.abs, math.atan2, math.deg, math.pi, math.sqrt
local setmetatable = setmetatable
local Distance2D = math.geometry.Distance2D
module ("nextbot2.body.player_body")

-- CTFBot's head turning, about a human's flick.
--- How fast it turns its eyes, in degrees a second.
TURN_RATE = 720
--- How near its target it stops, in units.
ARRIVE = 16
--- Trying to move but slower than `STUCK_SPEED` units a second for `STUCK_TIME` seconds on the ground,
--- it is stuck and jumps.
STUCK_SPEED, STUCK_TIME = 30, 0.8
--- How long it ducks in the air when it jumps because it is stuck, in seconds: a crouch jump clears what
--- a plain one does not.
CROUCH_JUMP_TIME = 0.5
-- Trying to move, held still in the air (neither across the ground nor up
-- or down faster than STUCK_SPEED) for STUCK_TIME: wedged between slopes too
-- steep to stand on, with no ground to jump from; it backs away from where
-- it is sent for BACKOFF_TIME, then goes on.
--- How long it backs away when it is wedged in the air with no ground to jump from, in seconds.
BACKOFF_TIME = 0.6
--- A gun fires once its aim is off the enemy's centre by no more than the angle its radius takes up at
--- its distance, or within `FIRE_CONE` degrees of its centre, whichever is wider; a melee weapon strikes
--- within `MELEE_CONE` degrees.
FIRE_CONE, MELEE_CONE = 2, 30
--- How long it waits before it uses a door again that still stands in the way, in seconds.
USE_INTERVAL = 2

--- An actor's body in a player's body: what it keeps between ticks to make each tick's command.
---@class nextbot2.body.player_body.Body
local Body = {}
Body.__index = Body

--- Makes a body at rest.
---@return nextbot2.body.player_body.Body body
function New ()
	return setmetatable (
		{
			stuckSince = nil, -- when it began to make no headway, on the ground
			wedgedSince = nil, -- when it began to hang still in the air
			backingUntil = nil, -- backing away, wedged, until then
			jumpedAt = nil, -- its last jump's time, for the crouch in the air
			jumped = false, -- it pressed jump last tick: the key is let go before another
			attacked = false, -- it pressed attack last tick
			usedAt = nil, -- when it last used a door
			hand = Hand (), -- its aim's pan (Pan)
			inJumpArea = false
		}, Body)
end

-- An angle in (-180, 180].
local function Normal (a)
	a = a % 360
	if a > 180 then a = a - 360 end
	return a
end

local function YawTo (from, to)
	return deg (atan2 (to.y - from.y, to.x - from.x))
end

-- The eye angles toward p from the eye at eyePos.
local function AnglesTo (eyePos, p)
	local flat = Distance2D (eyePos, p)
	return -deg (atan2 (p.z - eyePos.z, flat)), YawTo (eyePos, p)
end

--- One tick's turn of the eye toward a point that does not sweep: both axes scaled together so the
--- larger moves at most `step`.
---@param pitch number The eye's pitch, in degrees.
---@param yaw number The eye's yaw, in degrees.
---@param toPitch number The pitch it turns toward, in degrees.
---@param toYaw number The yaw it turns toward, in degrees.
---@param step number The most either axis moves, in degrees: `TURN_RATE` times the tick.
---@return number pitch The eye's new pitch.
---@return number yaw The eye's new yaw.
function Turn (pitch, yaw, toPitch, toYaw, step)
	local dp, dy = toPitch - pitch, Normal (toYaw - yaw)
	local largest = abs (dp) > abs (dy) and abs (dp) or abs (dy)
	if largest <= step then return toPitch, Normal (toYaw) end
	local scale = step / largest
	return pitch + dp * scale, Normal (yaw + dy * scale)
end

--- A hand at rest: the state `Pan` keeps between ticks, its pan's rates.
---@return table hand `{ pitch, yaw }`, each rate 0, in degrees a second.
function Hand ()
	return { pitch = 0, yaw = 0 }
end

--- How fast the eye's angles toward a moving point sweep. Straight above or below the eye, there is no
--- yaw to follow, and both rates are 0.
---@param eyePos table Where the eye is, as `{ x, y, z }`.
---@param at table The point, as `{ x, y, z }`.
---@param velocity table How the point moves relative to the eye, as `{ x, y, z }`, in units a second.
---@return number pitchRate The pitch's rate, in degrees a second.
---@return number yawRate The yaw's rate, in degrees a second.
function AngularRate (eyePos, at, velocity)
	local dx, dy, dz = at.x - eyePos.x, at.y - eyePos.y, at.z - eyePos.z
	local flatSquared = dx * dx + dy * dy
	if flatSquared == 0 then return 0, 0 end
	local flat = sqrt (flatSquared)
	local yawRate = (dx * velocity.y - dy * velocity.x) / flatSquared
	local flatRate = (dx * velocity.x + dy * velocity.y) / flat
	local pitchRate = -(flat * velocity.z - dz * flatRate) / (flatSquared + dz * dz)
	return deg (pitchRate), deg (yawRate)
end

--- One tick's pan of the eye toward a target that sweeps across its view, as a hand pans: a spring
--- and damper pulling its rates toward a share of the target's sweep, held to `TURN_RATE`. The hand
--- keeps its rates for the next tick.
---@param hand table The hand, as `Hand` makes it; its rates are updated.
---@param pitch number The eye's pitch, in degrees.
---@param yaw number The eye's yaw, in degrees.
---@param toPitch number The target's pitch, in degrees.
---@param toYaw number The target's yaw, in degrees.
---@param pitchRate number How fast the target's pitch sweeps, in degrees a second.
---@param yawRate number How fast its yaw sweeps, in degrees a second.
---@param dt number The tick, in seconds.
---@param pan table `{ frequency, damping, pursuit }`: the spring's frequency in hertz, its damping (1 is
--- critical, below 1 overshoots), and the share of the sweep it matches (below 1 trails).
---@return number pitch The eye's new pitch.
---@return number yaw The eye's new yaw.
function Pan (hand, pitch, yaw, toPitch, toYaw, pitchRate, yawRate, dt, pan)
	local omega = 2 * pi * pan.frequency
	local stiffness, damping = omega * omega, 2 * pan.damping * omega
	local pitchSpeed = hand.pitch + (stiffness * (toPitch - pitch) - damping * (hand.pitch - pan.pursuit * pitchRate)) * dt
	local yawSpeed = hand.yaw + (stiffness * Normal (toYaw - yaw) - damping * (hand.yaw - pan.pursuit * yawRate)) * dt
	local largest = abs (pitchSpeed) > abs (yawSpeed) and abs (pitchSpeed) or abs (yawSpeed)
	if largest > TURN_RATE then
		local scale = TURN_RATE / largest
		pitchSpeed, yawSpeed = pitchSpeed * scale, yawSpeed * scale
	end
	hand.pitch, hand.yaw = pitchSpeed, yawSpeed
	return pitch + pitchSpeed * dt, Normal (yaw + yawSpeed * dt)
end

-- How far the eye at (pitch, yaw) is off the line from eyePos to at, on its
-- worse axis, degrees.
local function Off (eyePos, at, pitch, yaw)
	local toPitch, toYaw = AnglesTo (eyePos, at)
	local off = abs (toPitch - pitch)
	local offYaw = abs (Normal (toYaw - yaw))
	return offYaw > off and offYaw or off
end

--- Whether a gun at these eye angles is on an enemy: off its centre by no more than the angle its radius
--- takes up at its distance, or within `FIRE_CONE`, whichever is wider.
---@param eyePos table Where the eye is, as `{ x, y, z }`.
---@param at table Where the enemy's centre is, as `{ x, y, z }`.
---@param radius number How far the enemy reaches from its centre, in units: half its width.
---@param pitch number The eye's pitch, in degrees.
---@param yaw number The eye's yaw, in degrees.
---@return boolean aimed True where it is on the enemy.
function Aimed (eyePos, at, radius, pitch, yaw)
	local cone = deg (atan2 (radius, Distance2D (eyePos, at)))
	if cone < FIRE_CONE then cone = FIRE_CONE end
	return Off (eyePos, at, pitch, yaw) <= cone
end

-- Whether its weapon at the eye's (pitch, yaw) would hit the enemy at aim
-- (a melee weapon: within its reach and MELEE_CONE).
local function OnTarget (sense, pitch, yaw)
	local weapon = sense.weapon
	if weapon.melee then
		local distance = Distance2D (sense.eyePos, sense.aim)
		local dz = sense.aim.z - sense.eyePos.z
		return sqrt (distance * distance + dz * dz) <= weapon.reach and Off (sense.eyePos, sense.aim, pitch, yaw) <= MELEE_CONE
	end
	return Aimed (sense.eyePos, sense.aim, sense.aimRadius or 0, pitch, yaw)
end

local function LookingAt (sense, pitch, yaw, target)
	local toPitch, toYaw = AnglesTo (sense.eyePos, target)
	return abs (toPitch - pitch) <= FIRE_CONE and abs (Normal (toYaw - yaw)) <= FIRE_CONE
end

-- The jump key this tick: pressed for one tick, let go the next.
local function Jump (self, now, want)
	if want and not self.jumped then
		self.jumped = true
		self.jumpedAt = now
		self.stuckSince = nil
		return true
	end
	self.jumped = false
	return false
end

-- Sent nowhere, the way it moves for its enemy at aim, as an NPC's own AI
-- fights (DrGBase's chase and avoid ranges for the weapon held): toward it
-- past chase, away from it inside avoid, nowhere between; nil without
-- ranges or an enemy in sight.
local function Engage (sense)
	local aim, chase, avoid = sense.aim, sense.chase, sense.avoid
	if not (aim and chase) then return nil end
	local distance = Distance2D (sense.pos, aim)
	if distance > chase then return YawTo (sense.pos, aim) end
	if avoid and distance < avoid then return Normal (YawTo (sense.pos, aim) + 180) end
	return nil
end

--- The command for this tick: where it moves, the keys it presses and where it looks, made from what
--- it senses.
---@param now number The time, in seconds.
---@param dt number The tick, in seconds.
---@param sense table What it senses: `pos`, `eyePos`, `eye` (`{ pitch, yaw }`), `speed` across the
--- ground, `climb` (negative falling), `onGround`, `target` (where it is sent, or nil), `walk`,
--- `crouchArea` and `jumpArea` (the nav mesh's where it stands), `hop` (its orders ask a jump),
--- `lowBlocked` and `headBlocked` (something ahead at its knees and at its head), `doorAhead`, `look`
--- (where to face, or nil), `lookPriority` (that look held over an enemy's aim), `aim` (where it
--- believes its enemy's centre is, or nil), `aimVelocity`, `pan` (as `Pan` takes it), `aimRadius`,
--- `chase` and `avoid` (its weapon's ranges, or nil), `fire` (it may shoot), and `weapon`
--- (`{ automatic, melee, reach, clip, reserve }`, a clip of -1 for none, or nil).
---@return table command `{ moveYaw, walk, duck, jump, use, attack, reload, pitch, yaw }`, `moveYaw` nil
--- to stand.
function Body:Command (now, dt, sense)
	local pos, target = sense.pos, sense.target
	local moveYaw = nil
	if target then
		if Distance2D (pos, target) > ARRIVE then moveYaw = YawTo (pos, target) end
	else
		moveYaw = Engage (sense)
	end

	-- wedged: hanging still in the air, trying to move; it backs away
	if moveYaw and not sense.onGround and sense.speed < STUCK_SPEED and abs (sense.climb) < STUCK_SPEED then
		self.wedgedSince = self.wedgedSince or now
		if now - self.wedgedSince >= STUCK_TIME then
			self.backingUntil, self.wedgedSince = now + BACKOFF_TIME, nil
		end
	else
		self.wedgedSince = nil
	end
	if moveYaw and self.backingUntil and now < self.backingUntil then moveYaw = Normal (moveYaw + 180) end

	-- stuck: counted only on the ground, trying to move
	if moveYaw and sense.onGround and sense.speed < STUCK_SPEED then
		self.stuckSince = self.stuckSince or now
	else
		self.stuckSince = nil
	end
	local stuck = self.stuckSince ~= nil and now - self.stuckSince >= STUCK_TIME
	local enteredJumpArea = sense.jumpArea and not self.inJumpArea
	self.inJumpArea = sense.jumpArea or false
	-- an obstacle at its knees with room above is jumped; one at its head
	-- with room below ducked under; a wall is neither
	local moving = moveYaw ~= nil
	local hurdle = moving and sense.lowBlocked and not sense.headBlocked or false
	local lintel = moving and sense.headBlocked and not sense.lowBlocked or false
	local wantJump = sense.onGround and (stuck or enteredJumpArea or sense.hop or hurdle or false)
	local jump = Jump (self, now, wantJump)
	local crouchJump = not sense.onGround and self.jumpedAt ~= nil and now - self.jumpedAt <= CROUCH_JUMP_TIME
	local eye = sense.eye
	local usingDoor = sense.doorAhead and sense.lookPriority and sense.look and LookingAt (sense, eye.pitch, eye.yaw, sense.look)
	local use = moving and usingDoor and (self.usedAt == nil or now - self.usedAt >= USE_INTERVAL) or false
	if use then self.usedAt = now end

	-- A priority look wins over combat aim while the actor uses a door.
	local toPitch, toYaw = eye.pitch, eye.yaw
	local aiming = false
	if sense.lookPriority and sense.look then
		toPitch, toYaw = AnglesTo (sense.eyePos, sense.look)
	elseif sense.aim then
		toPitch, toYaw = AnglesTo (sense.eyePos, sense.aim)
		aiming = true
	elseif sense.look then
		toPitch, toYaw = AnglesTo (sense.eyePos, sense.look)
	elseif moveYaw then
		toPitch, toYaw = 0, moveYaw
	end
	local pitch, yaw
	local hand = self.hand
	if aiming then
		local pitchRate, yawRate = AngularRate (sense.eyePos, sense.aim, sense.aimVelocity)
		pitch, yaw = Pan (hand, eye.pitch, eye.yaw, toPitch, toYaw, pitchRate, yawRate, dt, sense.pan)
	else
		hand.pitch, hand.yaw = 0, 0
		pitch, yaw = Turn (eye.pitch, eye.yaw, toPitch, toYaw, TURN_RATE * dt)
	end

	local attack, reload = false, false
	local weapon = sense.weapon
	if weapon then
		local loaded = weapon.melee or weapon.clip ~= 0
		if not loaded then
			reload = weapon.reserve > 0
		elseif sense.aim and sense.fire and OnTarget (sense, pitch, yaw) then
			attack = weapon.automatic or not self.attacked
		end
	end
	self.attacked = attack

	return
	{
		moveYaw = moveYaw,
		walk = sense.walk and moveYaw ~= nil or false,
		duck = sense.crouchArea or crouchJump or lintel or false,
		jump = jump,
		use = use,
		attack = attack,
		reload = reload,
		pitch = pitch,
		yaw = yaw
	}
end
