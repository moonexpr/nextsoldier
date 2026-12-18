-- How fast a member's legs move it, STOP, WALK or RUN, from what it is exposed to and how its
-- group moves, as L4D2's survivors pace themselves (SurvivorBot::GetPace): told to hurry it runs;
-- moving against its view it walks; a leader exposed to more than EXPOSURE_WALK square units of
-- ground it has not looked at (nextbot2.body.area_exposure) walks, to look it over; a buddy
-- strayed past SEPARATION_DANGER makes it run after it; a buddy within SEPARATION_RANGE running
-- for longer than its reaction makes it run too, one sneaking makes it walk. L4D2's STOP (a
-- leader exposed to much more) is in the enum, chosen by no rule yet.
local Enum = core.enum
local GIB = nextsoldier.behavior.gib_behaviors
module ("nextsoldier.behavior.pace")

--- The paces, a `core.enum` from 0: `STOP`, `WALK` and `RUN`. No rule chooses `STOP` yet.
---@type table
PACE = Enum.New ("LegsPace", 0, { "STOP", "WALK", "RUN" })

--- A leader exposed to more than this much ground it has not looked at, in square units, walks to look
--- it over.
-- L4D2's sb_threat_exposure_walk, sb_separation_range and sb_separation_danger_min_range.
EXPOSURE_WALK = 50000
--- A buddy within `SEPARATION_RANGE` units sets a member's pace by its own, and one strayed past
--- `SEPARATION_DANGER` units makes the member run after it.
SEPARATION_RANGE, SEPARATION_DANGER = 200, 200

local GAITS = { [PACE.STOP] = GIB.GAIT.REST, [PACE.WALK] = GIB.GAIT.WALK, [PACE.RUN] = GIB.GAIT.RUN }

--- The legs' gait for a pace: `STOP` is a rest, `WALK` a walk and `RUN` a run.
---@param pace number The pace, one of `PACE`.
---@return number gait Its gait, one of `gib_behaviors.GAIT`.
function GaitOf (pace) return GAITS [pace] end

--- The pace for a member's situation. Told to hurry, it runs. Moving against its view, it walks, as
--- does a leader exposed to more than `EXPOSURE_WALK`. A buddy strayed past `SEPARATION_DANGER` makes
--- it run; a buddy within `SEPARATION_RANGE` running for longer than its reaction makes it run too,
--- and one sneaking makes it walk.
---@param situation table `{ hurry, movingBackward, leading, exposedArea, buddyRange, buddyRunningFor,
--- buddySneaking, reaction }`: whether its mode says to hurry (`ShouldHurry` answered yes); whether its
--- ground motion runs against its view; whether it leads its group; the ground it is exposed to and has
--- not looked at, in square units; how far its buddy is (the leader, or the one ahead), or nil for none;
--- the seconds its buddy has been running, or nil; whether its buddy walks crouched or slowly; and its
--- reaction time, in seconds.
---@return number pace The pace, one of `PACE`.
function Choose (situation)
	if situation.hurry then return PACE.RUN end
	local pace = PACE.RUN
	if situation.movingBackward then pace = PACE.WALK end
	if situation.leading and situation.exposedArea > EXPOSURE_WALK then pace = PACE.WALK end
	local range = situation.buddyRange
	if range then
		if range > SEPARATION_DANGER then return PACE.RUN end
		if range < SEPARATION_RANGE then
			if (situation.buddyRunningFor or 0) > situation.reaction then return PACE.RUN end
			if situation.buddySneaking then pace = PACE.WALK end
		end
	end
	return pace
end
