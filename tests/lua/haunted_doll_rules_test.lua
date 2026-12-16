-- The haunted doll's rules (examples/nextbot2_haunted_doll) under plain LuaJIT: whether it is
-- looked at, its phases' transitions, its distance bands and cooldowns, and what the server
-- works out of a player's report that it sees the doll. Run from the repository root:
--   luajit tests/lua/haunted_doll_rules_test.lua
local Rules = dofile ("examples/nextbot2_haunted_doll/lua/haunted_doll/rules.lua")
local PHASE = Rules.PHASE

local failures, ran = 0, 0

local function Test (name, body)
	ran = ran + 1
	local ok, why = pcall (body)
	if not ok then
		failures = failures + 1
		io.stderr:write ("FAIL " .. name .. ": " .. tostring (why) .. "\n")
	end
end

local function Near (a, b, within) return math.abs (a - b) <= (within or 1e-6) end

local ORIGIN = { x = 0, y = 0, z = 0 }
local AHEAD = { x = 1, y = 0, z = 0 }

-- A point `degrees` off the +x axis in the ground plane, `range` away.
local function Bearing (degrees, range)
	local r = math.rad (degrees)
	return { x = math.cos (r) * range, y = math.sin (r) * range, z = 0 }
end

-------------------------------------------------------------------------------
-- Looked at

Test ("test_in_view_inside_the_cone", function ()
	assert (Rules.InView (ORIGIN, AHEAD, Bearing (30, 500), 45))
	assert (Rules.InView (ORIGIN, AHEAD, Bearing (-44, 500), 45))
end)

Test ("test_in_view_outside_the_cone_and_behind", function ()
	assert (not Rules.InView (ORIGIN, AHEAD, Bearing (46, 500), 45))
	assert (not Rules.InView (ORIGIN, AHEAD, Bearing (180, 500), 45))
end)

Test ("test_in_view_at_the_eye_itself", function ()
	assert (Rules.InView (ORIGIN, AHEAD, ORIGIN, 10), "a point at the eye has no direction: it is in view")
end)

Test ("test_view_half_angle_reaches_the_screens_corners", function ()
	-- a square view 90 degrees across: its corners are atan (sqrt (2)) off its centre
	local half = Rules.ViewHalfAngle (90, 1, 0)
	assert (Near (half, math.deg (math.atan (math.sqrt (2))), 1e-4), tostring (half))
	assert (half > 45, "the cone must cover the corners, which lie farther out than the sides")
end)

Test ("test_view_half_angle_adds_its_margin", function ()
	assert (Near (Rules.ViewHalfAngle (90, 1, 8) - Rules.ViewHalfAngle (90, 1, 0), 8, 1e-6))
end)

Test ("test_widescreen_fov_widens_a_four_by_three_fov", function ()
	assert (Near (Rules.WidescreenFov (90, 4 / 3), 90, 1e-6))
	local wide = Rules.WidescreenFov (90, 16 / 9)
	assert (Near (wide, math.deg (2 * math.atan (4 / 3)), 1e-4), tostring (wide))
end)

-------------------------------------------------------------------------------
-- Bands, cooldowns, damage

Test ("test_stalk_band", function ()
	assert (Rules.InStalkBand (Rules.STALK_MIN))
	assert (Rules.InStalkBand (Rules.STALK_MAX))
	assert (not Rules.InStalkBand (Rules.STALK_MIN - 1))
	assert (not Rules.InStalkBand (Rules.STALK_MAX + 1))
end)

Test ("test_cooldown_is_drawn_between_its_ends", function ()
	assert (Rules.Cooldown (4, 9, 0) == 4)
	assert (Rules.Cooldown (4, 9, 1) == 9)
	assert (Rules.Cooldown (4, 9, 0.5) == 6.5)
end)

Test ("test_attack_takes_half_the_health_it_finds", function ()
	assert (Rules.AttackDamage (100) == 100 * Rules.ATTACK_SHARE)
	assert (Rules.AttackDamage (1) == 1, "a blow always costs at least one")
end)

-------------------------------------------------------------------------------
-- Phases

Test ("test_stalking_goes_on_while_noticed", function ()
	assert (Rules.Next (PHASE.STALKING, { unnoticed = false }) == nil)
end)

Test ("test_stalking_unnoticed_approaches", function ()
	assert (Rules.Next (PHASE.STALKING, { unnoticed = true }) == PHASE.APPROACHING)
end)

Test ("test_approaching_far_keeps_approaching_watched_or_not", function ()
	local far = Rules.CRITICAL_RANGE + 1
	assert (Rules.Next (PHASE.APPROACHING, { watched = true, distance = far }) == nil)
	assert (Rules.Next (PHASE.APPROACHING, { watched = false, distance = far }) == nil)
end)

Test ("test_approaching_watched_in_the_gap_retreats", function ()
	assert (Rules.Next (PHASE.APPROACHING, { watched = true, distance = Rules.CRITICAL_RANGE }) == PHASE.RETREATING)
	assert (Rules.Next (PHASE.APPROACHING, { watched = true, distance = Rules.ATTACK_RANGE - 1 }) == PHASE.RETREATING)
end)

Test ("test_approaching_unwatched_in_the_gap_keeps_coming", function ()
	local inGap = (Rules.CRITICAL_RANGE + Rules.ATTACK_RANGE) / 2
	assert (Rules.Next (PHASE.APPROACHING, { watched = false, distance = inGap }) == nil)
end)

Test ("test_approaching_unwatched_through_the_gap_attacks", function ()
	assert (Rules.Next (PHASE.APPROACHING, { watched = false, distance = Rules.ATTACK_RANGE }) == PHASE.ATTACKING)
end)

Test ("test_attacking_struck_retreats", function ()
	assert (Rules.Next (PHASE.ATTACKING, { struck = false }) == nil)
	assert (Rules.Next (PHASE.ATTACKING, { struck = true }) == PHASE.RETREATING)
end)

Test ("test_retreating_rested_stalks_again", function ()
	assert (Rules.Next (PHASE.RETREATING, { rested = false }) == nil)
	assert (Rules.Next (PHASE.RETREATING, { rested = true }) == PHASE.STALKING)
end)

Test ("test_an_unknown_phase_is_refused", function ()
	assert (not pcall (Rules.Next, "dancing", {}))
end)

Test ("test_it_moves_only_approaching_and_unwatched", function ()
	assert (Rules.MayMove (PHASE.APPROACHING, false))
	assert (not Rules.MayMove (PHASE.APPROACHING, true))
	assert (not Rules.MayMove (PHASE.STALKING, false))
	assert (not Rules.MayMove (PHASE.RETREATING, false))
end)

Test ("test_it_teleports_unwatched_or_once_its_watched_cooldown_is_out", function ()
	assert (Rules.MayTeleport (false, 10, 20))
	assert (not Rules.MayTeleport (true, 10, 20))
	assert (Rules.MayTeleport (true, 20, 20))
end)

-------------------------------------------------------------------------------
-- The server's history of where the doll was

local function Track ()
	local history = Rules.NewHistory (1)
	-- 100 units a second along +x, sampled every tenth of a second from t = 10
	for step = 0, 10 do history:Record (10 + step / 10, { x = step * 10, y = 0, z = 0 }) end
	return history
end

Test ("test_history_at_a_sample_and_between_two", function ()
	local history = Track ()
	assert (Near (history:At (10.5).x, 50))
	assert (Near (history:At (10.55).x, 55), "between two samples it is on the line between them")
end)

Test ("test_history_clamps_to_the_oldest_and_newest_it_holds", function ()
	local history = Track ()
	assert (Near (history:At (2).x, 0),    "before its oldest sample: the oldest")
	assert (Near (history:At (99).x, 100), "after its newest: the newest")
end)

Test ("test_history_lets_go_of_what_is_older_than_its_span", function ()
	local history = Track ()
	history:Record (11.5, { x = 150, y = 0, z = 0 })
	assert (Near (history:At (10).x, 50), "samples older than a second before the newest are gone: " .. history:At (10).x)
end)

Test ("test_history_empty_holds_nothing", function ()
	assert (Rules.NewHistory (1):At (5) == nil)
end)

Test ("test_history_between_gives_the_positions_of_a_window", function ()
	local positions = Track ():Between (10.25, 10.45)
	assert (#positions == 4, "its ends and the samples between: " .. #positions)
	assert (Near (positions [1].x, 25) and Near (positions [#positions].x, 45))
end)

-------------------------------------------------------------------------------
-- A player's report that it sees the doll

Test ("test_seen_since_goes_back_by_latency_and_interpolation", function ()
	assert (Near (Rules.SeenSince (11, 0.08, 0.1), 10.82))
end)

Test ("test_rewind_puts_it_back_where_it_was_when_it_moved_past_the_tolerance", function ()
	local history = Track ()
	local current = { x = 100, y = 0, z = 0 }
	local held = Rules.Rewind (history, 10.5, current, 16)
	assert (held and Near (held.x, 50), "it moved 50 since: back to where it was")
end)

Test ("test_rewind_within_the_tolerance_leaves_it_where_it_is", function ()
	local history = Track ()
	assert (Rules.Rewind (history, 10.9, { x = 100, y = 0, z = 0 }, 16) == nil,  "it moved 10 since: it just stops")
	assert (Rules.Rewind (history, 10.85, { x = 100, y = 0, z = 0 }, 16) == nil, "it moved 15 since: it stops too")
end)

Test ("test_rewind_with_no_history_leaves_it_where_it_is", function ()
	assert (Rules.Rewind (Rules.NewHistory (1), 10, ORIGIN, 16) == nil)
end)

Test ("test_earliest_watcher_wins", function ()
	assert (Rules.Earliest ({ 10.8, 10.4, 10.9 }) == 10.4)
	assert (Rules.Earliest ({}) == nil)
end)

-- A clear line to everywhere.
local function Open () return true end

Test ("test_a_claim_holds_when_any_held_position_was_in_the_widened_view", function ()
	local positions = { Bearing (70, 300), Bearing (52, 300) }
	assert (Rules.ClaimHolds (ORIGIN, AHEAD, 45, 10, positions, Open), "52 degrees off is within 45 and a margin of 10")
end)

Test ("test_a_claim_no_held_position_supports_is_refused", function ()
	local positions = { Bearing (70, 300), Bearing (120, 300) }
	assert (not Rules.ClaimHolds (ORIGIN, AHEAD, 45, 10, positions, Open))
	assert (not Rules.ClaimHolds (ORIGIN, AHEAD, 45, 10, {}, Open), "with nothing held there is nothing to support it")
end)

Test ("test_a_claim_through_a_wall_is_refused", function ()
	local positions = { Bearing (0, 300), Bearing (10, 300) }
	assert (not Rules.ClaimHolds (ORIGIN, AHEAD, 45, 10, positions, function () return false end))
end)

Test ("test_a_claim_needs_one_position_both_in_view_and_in_a_clear_line", function ()
	local hidden, behind = Bearing (0, 300), Bearing (120, 300)
	local function Clear (position) return position ~= hidden end
	assert (not Rules.ClaimHolds (ORIGIN, AHEAD, 45, 10, { hidden, behind }, Clear), "one in view, another clear: neither is seen")
	assert (Rules.ClaimHolds (ORIGIN, AHEAD, 45, 10, { hidden, behind, Bearing (20, 300) }, Clear))
end)

Test ("test_reports_bunched_by_the_network_are_all_heard", function ()
	local count = Rules.NewReportCount (10)
	for i = 1, Rules.REPORTS_A_SECOND do assert (count:Admit (10), "report " .. i .. " of one moment") end
	assert (not count:Admit (10.5), "one more inside the second is a flood")
	assert (count:Admit (11),       "the next second starts afresh")
end)

Test ("test_an_honest_client_stays_within_what_the_server_hears", function ()
	assert (1 / Rules.REPORT_SPACING < Rules.REPORTS_A_SECOND)
end)

-------------------------------------------------------------------------------
-- A vanishing in plain view, as a client that holds the doll frozen hears of it

Test ("test_it_has_vanished_once_both_the_count_and_the_place_have_changed", function ()
	local held, far = { x = 0, y = 0, z = 0 }, { x = 900, y = 0, z = 0 }
	assert (Rules.HasVanished (3, 4, held, far))
	assert (not Rules.HasVanished (3, 4, held, held), "the count came first: its new place is still to come")
	assert (not Rules.HasVanished (3, 3, held, far),  "it moved or hid unseen: the freeze stays")
end)

print (("%d of %d passed"):format (ran - failures, ran))
os.exit (failures == 0 and 0 or 1)
