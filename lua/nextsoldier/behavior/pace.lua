-- How fast a member's legs move it, STOP, WALK or RUN, from what it is exposed to and how its
-- group moves, as L4D2's survivors pace themselves (SurvivorBot::GetPace): told to hurry it runs;
-- moving against its view it walks; a leader exposed to more than EXPOSURE_WALK square units of
-- ground it has not looked at (nextbot2.body.area_exposure) walks, to look it over; a buddy
-- strayed past SEPARATION_DANGER makes it run after it; a buddy within SEPARATION_RANGE running
-- for longer than its reaction makes it run too, one sneaking makes it walk. L4D2's STOP (a
-- leader exposed to much more) is in the enum, chosen by no rule yet.
--
--   Choose(situation) -> PACE, situation a plain table:
--     hurry           its mode says to hurry (ShouldHurry answered yes)
--     movingBackward  its ground motion runs against its view
--     leading         it leads its group
--     exposedArea     the ground it is exposed to and has not looked at, in square units
--     buddyRange      how far its buddy is (the leader, or the one ahead), or nil for none
--     buddyRunningFor seconds its buddy has been running, or nil
--     buddySneaking   its buddy walks crouched or slowly
--     reaction        its reaction time, seconds
--   GaitOf(pace) -> the legs' GAIT for it (gib_behaviors: RUN, WALK, REST)
local Enum = core.enum
local GIB = nextsoldier.behavior.gib_behaviors
module ("nextsoldier.behavior.pace")

PACE = Enum.New ("LegsPace", 0, { "STOP", "WALK", "RUN" })

-- L4D2's sb_threat_exposure_walk, sb_separation_range and sb_separation_danger_min_range.
EXPOSURE_WALK = 50000
SEPARATION_RANGE, SEPARATION_DANGER = 200, 200

local GAITS = { [PACE.STOP] = GIB.GAIT.REST, [PACE.WALK] = GIB.GAIT.WALK, [PACE.RUN] = GIB.GAIT.RUN }

function GaitOf (pace) return GAITS [pace] end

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
