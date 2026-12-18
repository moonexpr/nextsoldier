-- The noises a walker's body makes (the AI war's soldiers:
-- ws/sh_war_soldier.lua), by Source's player rules with HL2's 600 gravity
-- (GMod's): footsteps by its speed (CBasePlayer::UpdateStepSound,
-- GetStepSoundVelocities, SetStepSoundTime), a landing's volume by how fast
-- it fell (CGameMovement::CheckFalling, shareddefs.h's HL2 fall speeds),
-- and how far a noise carries to a listener (DrGBase's hearing of a
-- player's sounds).
module ("nextbot2.body.noise")

--- A step slower than `WALK_SPEED` is silent, and from `RUN_SPEED` on it is a run, in units a second.
WALK_SPEED, RUN_SPEED = 90, 220
--- `WALK_SPEED` and `RUN_SPEED` for a walker crouched.
CROUCH_WALK_SPEED, CROUCH_RUN_SPEED = 60, 80
local WALK_INTERVAL, RUN_INTERVAL = 0.4, 0.3
-- concrete's (the default surface's) volumes, and a crouched step's share
local WALK_VOLUME, RUN_VOLUME, CROUCH_VOLUME = 0.2, 0.5, 0.65

-- How loud a step or landing of volume plays to players: twice Source's,
-- to be heard over the fighting, at most full (ws/sh_footsteps.lua, and the
-- soldiers').
local PLAYED_GAIN = 2

--- The volume a step or a landing is played at: twice its own, to be heard over the fighting, and at
--- most full.
---@param volume number The volume, from 0 to 1.
---@return number played The volume played, from 0 to 1.
function Played (volume)
	local played = volume * PLAYED_GAIN
	if played > 1 then return 1 end
	return played
end

--- The next step of a walker on the ground.
---@param speed number How fast it moves, in units a second.
---@param crouched boolean Whether it is crouched.
---@return table? step `{ interval, volume, running }`: the seconds to the step after, its volume and
--- whether it is a run; nil while the walker is too slow to make one.
function Step (speed, crouched)
	local walk, run = WALK_SPEED, RUN_SPEED
	if crouched then walk, run = CROUCH_WALK_SPEED, CROUCH_RUN_SPEED end
	if speed < walk then return nil end
	local running = speed >= run
	local volume = running and RUN_VOLUME or WALK_VOLUME
	if crouched then volume = volume * CROUCH_VOLUME end
	return { interval = running and RUN_INTERVAL or WALK_INTERVAL, volume = volume, running = running }
end

-- PLAYER_MIN_BOUNCE_SPEED, PLAYER_MAX_SAFE_FALL_SPEED, PLAYER_FATAL_FALL_SPEED
-- and PLAYER_FALL_PUNCH_THRESHOLD (HL2's), in units a second.
--- HL2's fall speeds, in units a second: the least that makes a landing heard (`MIN_BOUNCE_SPEED`),
--- the most a fall is safe at (`MAX_SAFE_FALL_SPEED`), the one that kills (`FATAL_FALL_SPEED`), and
--- the least that staggers the walker (`HARD_LANDING_SPEED`).
MIN_BOUNCE_SPEED = 173
MAX_SAFE_FALL_SPEED = 526.5
FATAL_FALL_SPEED = 922.5
HARD_LANDING_SPEED = 303
-- CheckFalling's volumes: a landing, one past half a safe fall, one past it.
local LANDING_VOLUME, HARDER_VOLUME, UNSAFE_VOLUME = 0.5, 0.85, 1.0
-- A jump onto a ledge (base_nextbot2's sv_leap) lands as a jump does.
--- The volume of landing a jump onto a ledge.
---@type number
JUMP_LANDING_VOLUME = LANDING_VOLUME

-- A rappel's sounds, HL2's Combine zipline: the clip catching the rope, the rope
-- running through it (again every RAPPEL_RUN_EVERY seconds), boots on the floor.
--- A rappel's sound files, HL2's Combine zipline: `clip`, the clip catching the rope, `run`, the rope
--- running through it, and `land`, boots on the floor, each a list to pick from.
---@type table<string, string[]>
RAPPEL_SOUNDS =
{
	clip = { "npc/combine_soldier/zipline_clip1.wav", "npc/combine_soldier/zipline_clip2.wav" },
	run = { "npc/combine_soldier/zipline1.wav", "npc/combine_soldier/zipline2.wav" },
	land = { "npc/combine_soldier/zipline_hitground1.wav", "npc/combine_soldier/zipline_hitground2.wav" }
}
--- The seconds between the sounds of the rope running.
RAPPEL_RUN_EVERY = 1.3

--- The volume of the step a landing makes.
---@param fallSpeed number How fast the walker fell, in units a second.
---@return number volume The volume, from 0 to 1; 0 for no step.
function Landing (fallSpeed)
	if fallSpeed > MAX_SAFE_FALL_SPEED then return UNSAFE_VOLUME end
	if fallSpeed > MAX_SAFE_FALL_SPEED / 2 then return HARDER_VOLUME end
	if fallSpeed < MIN_BOUNCE_SPEED then return 0 end
	return LANDING_VOLUME
end

--- Whether a landing staggers the walker, as a player's view is punched.
---@param fallSpeed number How fast the walker fell, in units a second.
---@return boolean hard True where it staggers.
function HardLanding (fallSpeed)
	return fallSpeed >= HARD_LANDING_SPEED
end

-- DrGBase's hearing: a sound of soundLevel and volume carries this far; a
-- listener that cannot see where it was made hears it HIDDEN_HEARING as far.
--- The share of a sound's range at which a listener that cannot see where it was made hears it.
HIDDEN_HEARING = 0.5

--- How far a sound carries, `(soundLevel / 2) ^ 2 * volume`.
---@param soundLevel number The sound's level, in decibels.
---@param volume number Its volume, from 0 to 1.
---@return number range The range, in units.
function HearingRange (soundLevel, volume)
	return (soundLevel / 2) ^ 2 * volume
end

--- Whether a listener hears a sound.
---@param soundLevel number The sound's level, in decibels.
---@param volume number Its volume, from 0 to 1.
---@param distance number How far the listener is from where it was made, in units.
---@param seen boolean Whether the listener sees where it was made.
---@param coefficient number The listener's hearing, a factor on the range; 0 is deaf.
---@return boolean hears True where it hears it.
function Hears (soundLevel, volume, distance, seen, coefficient)
	local reach = HearingRange (soundLevel, volume) * coefficient
	if not seen then reach = reach * HIDDEN_HEARING end
	return coefficient > 0 and distance <= reach
end
