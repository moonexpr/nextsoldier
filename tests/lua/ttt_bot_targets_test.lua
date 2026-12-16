-- The TTT example bot's choice of whom to fight (examples/nextbot2_ttt_bot) under plain LuaJIT.
-- Run from the repository root:
--   luajit tests/lua/ttt_bot_targets_test.lua
local Targets = dofile ("examples/nextbot2_ttt_bot/lua/ttt_bot/targets.lua")
local ROLE = Targets.ROLE

local failures, ran = 0, 0

local function Test (name, body)
	ran = ran + 1
	local ok, why = pcall (body)
	if not ok then
		failures = failures + 1
		io.stderr:write ("FAIL " .. name .. ": " .. tostring (why) .. "\n")
	end
end

-- A candidate as the bot's class describes a player to the rules.
local function Candidate (who, distance, fields)
	local candidate = { who = who, alive = true, distance = distance, suspect = false, ally = false, witnesses = 0 }
	for key, value in pairs (fields or {}) do candidate [key] = value end
	return candidate
end

local function Chosen (role, candidates)
	local choice = Targets.Choose (role, candidates)
	return choice and choice.who
end

Test ("test_an_innocent_with_no_suspect_fights_no_one", function ()
	assert (Chosen (ROLE.INNOCENT, { Candidate ("ann", 100), Candidate ("bob", 50) }) == nil)
end)

Test ("test_an_innocent_fights_the_nearest_suspect", function ()
	local candidates =
	{
		Candidate ("ann", 100, { suspect = true }),
		Candidate ("bob", 50),
		Candidate ("cat", 300, { suspect = true })
	}
	assert (Chosen (ROLE.INNOCENT, candidates) == "ann")
	assert (Chosen (ROLE.DETECTIVE, candidates) == "ann")
end)

Test ("test_the_dead_are_never_chosen", function ()
	assert (Chosen (ROLE.INNOCENT, { Candidate ("ann", 100, { suspect = true, alive = false }) }) == nil)
	assert (Chosen (ROLE.TRAITOR, { Candidate ("ann", 100, { alive = false }) }) == nil)
end)

Test ("test_a_traitor_attacks_the_nearest_isolated_player", function ()
	local candidates =
	{
		Candidate ("ann", 100, { witnesses = 2 }),
		Candidate ("bob", 400),
		Candidate ("cat", 250)
	}
	assert (Chosen (ROLE.TRAITOR, candidates) == "cat")
end)

Test ("test_a_traitor_leaves_a_watched_player_alone", function ()
	assert (Chosen (ROLE.TRAITOR, { Candidate ("ann", 100, { witnesses = 1 }) }) == nil)
end)

Test ("test_a_traitor_never_attacks_a_fellow_traitor", function ()
	assert (Chosen (ROLE.TRAITOR, { Candidate ("ann", 100, { ally = true }) }) == nil)
	assert (Chosen (ROLE.TRAITOR, { Candidate ("ann", 100, { ally = true, suspect = true }) }) == nil)
end)

Test ("test_a_traitor_shot_at_fights_back_whoever_watches", function ()
	local candidates = { Candidate ("ann", 300, { suspect = true, witnesses = 3 }), Candidate ("bob", 100) }
	assert (Chosen (ROLE.TRAITOR, candidates) == "ann", "one who attacks it comes before a quiet kill")
end)

Test ("test_an_unknown_role_is_refused", function ()
	assert (not pcall (Targets.Choose, "jester", {}))
end)

Test ("test_memory_holds_who_was_seen_killing_and_who_attacked", function ()
	local memory = Targets.NewMemory ()
	assert (not memory:IsSuspect ("ann"))
	memory:Witnessed ("ann")
	memory:AttackedBy ("bob")
	assert (memory:IsSuspect ("ann") and memory:IsSuspect ("bob"))
	assert (not memory:IsSuspect ("cat"))
end)

Test ("test_memory_cleared_holds_no_one", function ()
	local memory = Targets.NewMemory ()
	memory:Witnessed ("ann")
	memory:Clear ()
	assert (not memory:IsSuspect ("ann"))
end)

Test ("test_a_witness_is_someone_else_near_enough_with_a_clear_line", function ()
	assert (Targets.IsWitness (Targets.WITNESS_RANGE, true))
	assert (not Targets.IsWitness (Targets.WITNESS_RANGE + 1, true))
	assert (not Targets.IsWitness (100, false))
end)

print (("%d of %d passed"):format (ran - failures, ran))
os.exit (failures == 0 and 0 or 1)
