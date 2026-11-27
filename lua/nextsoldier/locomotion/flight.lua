-- HL2's physics flyer, CAI_BasePhysicsFlyingBot (source-sdk-2013's ai_basenpc_physicsflyer.h and
-- .cpp), as plain functions over { x, y, z } points, with the scanner's own use of it
-- (CNPC_BaseScanner's MoveToTarget and MoveExecute_Alive, npc_basescanner.cpp). Such a flyer is a
-- physics object its motion controller pushes, each physics step, toward a velocity it wants
-- (Thrust: IMotionEvent::Simulate and ClampMotorForces); each think it works that velocity out:
-- Steer toward where it goes (MoveToTarget, MoveInDirection), Avoid what is near
-- (VelocityToAvoidObstacles), Noise so it is never bolted in place (AddNoiseToVelocity), and Limit
-- (LimitSpeed). The traces Avoid reads and the draws NoiseMod takes are the caller's.
local abs, cos, exp, fmod, log, max, min, sin, sqrt = math.abs, math.cos, math.exp, math.fmod, math.log, math.max,
math.min, math.sin, math.sqrt
module ("nextsoldier.locomotion.flight")

-- MoveToTarget's: its acceleration toward a target in front of it (its velocity's dot with the
-- way to it above AHEAD_DOT), and away from it; upward and downward; and how much of its velocity
-- is left after a second (ExponentialDecay's decayTo over a decayTime of 1).
ACCEL_AHEAD, ACCEL_BEHIND, ACCEL_Z, DECAY, AHEAD_DOT = 250, 128, 400, 0.15, 0.25
-- MoveExecute_Alive's noise, and the roll its banking is scaled to.
NOISE_SCALE, BANK_ROLL = 3, 120
-- ClampMotorForces: each axis of its push held to FORCE_LIMIT, then WEIGHTLESS added upward against
-- the physics environment's gravity.
FORCE_LIMIT, WEIGHTLESS = 3000, 800
-- VelocityToAvoidObstacles: a wall ahead bounces it off at BOUNCE of its speed; the ground nearer
-- than its least height lifts it by LIFT over the share of that height left, that share no less
-- than LIFT_FLOOR.
BOUNCE, LIFT, LIFT_FLOOR = 0.5, 50, 0.1
-- How often it works out the velocity it wants: CAI_BaseNPC::NPCThink's next think at normal
-- efficiency, where MoveExecute_Alive runs. Noise and Avoid add to the velocity each time, so a
-- flyer working it out more often bobs harder; its push (Thrust) runs every physics step between.
THINK_INTERVAL = 0.1

local function V (x, y, z) return { x = x, y = y, z = z } end
local function Length (v) return sqrt (v.x * v.x + v.y * v.y + v.z * v.z) end

-- VectorNormalize's: the unit vector and the length; the zero vector stays zero.
local function Normalize (v)
	local length = Length (v)
	if length == 0 then return V (0, 0, 0), 0 end
	return V (v.x / length, v.y / length, v.z / length), length
end

-- mathlib's: what is left of a value after dt, decaying to decayTo over decayTime.
function ExponentialDecay (decayTo, decayTime, dt)
	return exp (log (decayTo) / decayTime * dt)
end

-- mathlib's AngleDiff (UTIL_AngleDiff): dest less src in degrees, the short way round; a half turn
-- is taken back the way it came.
function AngleDiff (dest, src)
	local delta = fmod (dest - src, 360)
	if dest > src then
		if delta >= 180 then delta = delta - 360 end
	elseif delta <= -180 then
		delta = delta + 360
	end
	return delta
end

-- mathlib's SimpleSpline: an ease in and out over 0 to 1.
local function SimpleSpline (value)
	local squared = value * value
	return 3 * squared - 2 * squared * value
end

-- CAI_BasePhysicsFlyingBot::MoveInDirection.
local function MoveInDirection (velocity, dir, interval, accelXY, accelZ, decay)
	decay = ExponentialDecay (decay, 1, interval)
	accelXY, accelZ = accelXY * interval, accelZ * interval
	return V (decay * velocity.x + accelXY * dir.x, decay * velocity.y + accelXY * dir.y,
		decay * velocity.z + accelZ * dir.z)
end

-- CNPC_BaseScanner::MoveToTarget's flight model: the velocity it wants after interval, flying from
-- `from` toward `target` at `velocity`: harder when the target is ahead, never harder than would
-- carry it past the target this think. Its banking toward the way: Banking.
function Steer (velocity, from, target, interval)
	local current = Normalize (velocity)
	local dir, distance = Normalize (V (target.x - from.x, target.y - from.y, target.z - from.z))
	local dot = dir.x * current.x + dir.y * current.y + dir.z * current.z
	local accel = dot > AHEAD_DOT and ACCEL_AHEAD or ACCEL_BEHIND
	local reach = distance / interval
	return MoveInDirection (velocity, dir, interval, min (accel, reach), min (ACCEL_Z, reach), DECAY), dir
end

-- MoveToTarget's banking: pitched by the way's x and rolled by how far it turns right (right, its
-- own right vector), both by how fast it goes of its most (SimpleSplineRemapVal, clamped).
function Banking (dir, right, speed, maxSpeed)
	local share = max (0, min (1, SimpleSpline (speed / maxSpeed)))
	local turn = right.x * dir.x + right.y * dir.y + right.z * dir.z
	return V (dir.x * share, 0, BANK_ROLL * turn * share)
end

-- AddNoiseToVelocity: time-coherent noise on each axis its bob (mod) has.
function Noise (velocity, mod, time, scale)
	local v = V (velocity.x, velocity.y, velocity.z)
	if mod.x ~= 0 then v.x = v.x + scale * sin (mod.x * time + mod.x) end
	if mod.y ~= 0 then v.y = v.y + scale * cos (mod.y * time + mod.y) end
	if mod.z ~= 0 then v.z = v.z - scale * cos (mod.z * time + mod.z) end
	return v
end

-- CNPC_BaseScanner::Spawn's bob: x and y within 2, z between 2 and 4, turned down on a coin flip;
-- draw() is the caller's, from 0 to 1.
function NoiseMod (draw)
	local x, y, z = -2 + 4 * draw (), -2 + 4 * draw (), 2 + 2 * draw ()
	if draw () < 0.5 then z = -z end
	return V (x, y, z)
end

-- VelocityToAvoidObstacles: what to add to its velocity. wall: the normal of what a trace along its
-- velocity this think hit, or nil; ground: the fraction of its least height a trace down met the
-- ground at, or nil (or 1 and over) for none.
function Avoid (velocity, wall, ground)
	if wall then
		local push = BOUNCE * Length (velocity)
		return V (wall.x * push, wall.y * push, wall.z * push)
	end
	if ground and ground < 1 then return V (0, 0, LIFT / max (ground, LIFT_FLOOR)) end
	return V (0, 0, 0)
end

-- LimitSpeed: held to speed, then its fall to fall (none when fall is not above 0).
function Limit (velocity, speed, fall)
	local v = V (velocity.x, velocity.y, velocity.z)
	local length = Length (v)
	if length > speed then
		v.x, v.y, v.z = v.x / length * speed, v.y / length * speed, v.z / length * speed
	end
	if fall > 0 and v.z < -fall then v.z = -fall end
	return v
end

-- What MoveExecute_Alive passes LimitSpeed: its "max speed", doubled with an enemy, goes in as the
-- fall limit (LimitSpeed's first argument is zLimit), so its speed stays its own (m_flSpeed, its
-- GetMaxSpeed at spawn). HL2's as written, followed here.
function Limits (maxSpeed, hasEnemy)
	return { speed = maxSpeed, fall = hasEnemy and maxSpeed * 2 or maxSpeed }
end

-- IMotionEvent::Simulate and ClampMotorForces: the push its controller gives its physics object,
-- linear and angular, as global accelerations. state: want (the velocity it wants), velocity and
-- angularVelocity (its object's now; angular in degrees a second, x roll, y pitch, z yaw), angles
-- ({ p, y, r }, its object's), banking (Banking's) and headYaw (where it faces).
function Thrust (state, dt)
	local want, actual = state.want, state.velocity
	local scale = (0.1 / dt) * 10
	local linear = V ((want.x - actual.x) * scale, (want.y - actual.y) * scale, (want.z - actual.z) * scale)
	local angles, spin, bank = state.angles, state.angularVelocity, state.banking
	local angular = V (
		(AngleDiff (bank.z, angles.r) - spin.x) * (1 / dt),
		(AngleDiff (bank.x, angles.p) - spin.y) * (1 / dt),
		AngleDiff (state.headYaw, angles.y + spin.z * 0.1) * (1 / dt))
	linear.x = max (-FORCE_LIMIT, min (FORCE_LIMIT, linear.x))
	linear.y = max (-FORCE_LIMIT, min (FORCE_LIMIT, linear.y))
	linear.z = max (-FORCE_LIMIT, min (FORCE_LIMIT, linear.z)) + WEIGHTLESS
	return linear, angular
end
