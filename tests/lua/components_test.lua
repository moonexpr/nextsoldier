-- nextbot2.components and its stand-ins under plain LuaJIT: which implementation of each of
-- a bot's components its base builds, from the features its class has (ENT.NextBotFeatures), gives (ENT.NextBotOverrideComponents)
-- and needs. Run from the repository root:
--   luajit tests/lua/components_test.lua
local function Load(path, name)
	assert(loadfile(path))(name)
	return package.loaded[name]
end

local Components = Load("lua/nextbot2/components.lua", "nextbot2.components")
local Standins = Load("lua/nextbot2/components/standins.lua", "nextbot2.components.standins")
local BEHAVIOR, LOCOMOTION, BODY, VISION =
	Components.BEHAVIOR, Components.LOCOMOTION, Components.BODY, Components.VISION

local failures, ran = 0, 0

local function Test(name, body)
	ran = ran + 1
	local ok, why = pcall(body)
	if not ok then
		failures = failures + 1
		io.stderr:write("FAIL " .. name .. ": " .. tostring(why) .. "\n")
	end
end

-- An object with every method of a component's interface, each doing nothing.
local function Conforming(name)
	local object = {}
	for _, method in ipairs(Components.INTERFACES[name]) do object[method] = function() end end
	return object
end

-- The native implementations, faked: each makes a conforming object of its own; the native
-- locomotion needs a body, as the real one does.
local NATIVE_LOCO, NATIVE_BODY, NATIVE_VISION = Conforming(LOCOMOTION), Conforming(BODY), Conforming(VISION)
local NATIVE = {
	[LOCOMOTION] = {
		make = function() return NATIVE_LOCO end,
		needs = { BODY },
	},
	[BODY] = { make = function() return NATIVE_BODY end },
	[VISION] = { make = function() return NATIVE_VISION end },
}

local function Declared(fields)
	return {
		features = fields.features,
		given = fields.given,
		needed = fields.needed or {},
		native = NATIVE,
		standin = Standins.SPECS,
	}
end

local function Kept(fields)
	local parts, why = Components.Parts(Declared(fields or {}))
	assert(parts, "refused: " .. tostring(why))
	return parts
end

local function Refused(fields, mentions)
	local parts, why = Components.Parts(Declared(fields))
	assert(parts == nil, "expected a refusal")
	assert(type(why) == "string" and why:find(mentions, 1, true),
		"refusal " .. tostring(why) .. " does not mention " .. mentions)
end

local function KeepsOnly(parts, kept)
	for _, name in ipairs(Components.NAMES) do
		assert(parts:Kept(name) == (kept[name] == true), name .. " kept is " .. tostring(parts:Kept(name)))
	end
end

local ALL = {
	[BEHAVIOR] = true,
	[LOCOMOTION] = true,
	[BODY] = true,
	[VISION] = true,
}

local NONE = {
	[BEHAVIOR] = false,
	[LOCOMOTION] = false,
	[BODY] = false,
	[VISION] = false,
}

local FAKE_BOT = {}

-------------------------------------------------------------------------------
-- The features

Test("test_parts_no_features_keeps_all", function()
	KeepsOnly(Kept(), ALL)
end)

Test("test_parts_empty_features_keeps_all", function()
	KeepsOnly(Kept({ features = {} }), ALL)
end)

Test("test_parts_no_features_makes_native", function()
	local parts = Kept()
	assert(parts:Make(LOCOMOTION, FAKE_BOT) == NATIVE_LOCO, "locomotion is not the native one")
	assert(parts:Make(BODY, FAKE_BOT) == NATIVE_BODY, "body is not the native one")
	assert(parts:Make(VISION, FAKE_BOT) == NATIVE_VISION, "vision is not the native one")
end)

Test("test_parts_off_vision_makes_its_standin", function()
	local parts = Kept({ features = { [VISION] = false } })
	KeepsOnly(parts, {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
	})
	assert(parts:Make(VISION, FAKE_BOT) == Standins.BLIND, "a vision turned off is not the blind stand-in")
end)

Test("test_parts_on_keeps_it", function()
	KeepsOnly(Kept({ features = { [VISION] = true } }), ALL)
end)

Test("test_parts_off_behavior_alone", function()
	local parts = Kept({ features = { [BEHAVIOR] = false } })
	KeepsOnly(parts, {
		[LOCOMOTION] = true,
		[BODY] = true,
		[VISION] = true,
	})
end)

Test("test_parts_make_behavior_errors", function()
	-- behaviour is its root's adoption, nothing made: asking for one is a bug
	assert(not pcall(function() return Kept():Make(BEHAVIOR, FAKE_BOT) end), "behavior was made")
end)

Test("test_parts_off_body_and_locomotion_together", function()
	KeepsOnly(Kept({ features = { [BODY] = false, [LOCOMOTION] = false } }), {
		[BEHAVIOR] = true,
		[VISION] = true,
	})
end)

Test("test_parts_off_all_four", function()
	KeepsOnly(Kept({ features = NONE }), {})
end)

Test("test_parts_off_body_under_native_locomotion_refused", function()
	Refused({ features = { [BODY] = false } }, "locomotion needs body")
end)

Test("test_parts_features_unknown_name_refused", function()
	Refused({ features = { visoin = false } }, "visoin")
end)

Test("test_parts_features_not_boolean_refused", function()
	Refused({ features = { [VISION] = "yes" } }, VISION)
end)

Test("test_parts_features_list_refused", function()
	-- { "vision" } reads as a list; its key is 1, no component's name
	Refused({ features = { VISION } }, "1")
end)

Test("test_parts_features_not_table_refused", function()
	Refused({ features = VISION }, "ENT.NextBotFeatures")
end)

-------------------------------------------------------------------------------
-- What the class gives (ENT.NextBotOverrideComponents)

Test("test_parts_given_vision_is_made", function()
	local mine = Conforming(VISION)
	local parts = Kept({ given = { [VISION] = { make = function() return mine end } } })
	assert(parts:Make(VISION, FAKE_BOT) == mine, "the given vision was not made")
	assert(parts:Make(BODY, FAKE_BOT) == NATIVE_BODY, "a component not given is not the native one")
end)

Test("test_parts_given_make_gets_the_bot", function()
	local got
	local parts = Kept({
		given = {
			[VISION] = {
				make = function(bot)
					got = bot
					return Conforming(VISION)
				end,
			},
		},
	})
	parts:Make(VISION, FAKE_BOT)
	assert(got == FAKE_BOT, "make was not given its bot")
end)

Test("test_parts_given_locomotion_without_body_accepted", function()
	-- a locomotion that crouches no hull needs no body: its needs are its own, not its name's
	local parts = Kept({
		features = { [BODY] = false },
		given = { [LOCOMOTION] = { make = function() return Conforming(LOCOMOTION) end } },
	})
	KeepsOnly(parts, {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[VISION] = true,
	})
end)

Test("test_parts_given_needs_off_refused", function()
	Refused({
		features = { [VISION] = false },
		given = {
			[LOCOMOTION] = {
				make = function() return Conforming(LOCOMOTION) end,
				needs = { VISION },
			},
		},
	}, "locomotion needs vision")
end)

Test("test_parts_given_behavior_refused", function()
	Refused({ given = { [BEHAVIOR] = { make = function() end } } }, "ENT.Behavior")
end)

Test("test_parts_given_unknown_name_refused", function()
	Refused({ given = { legs = { make = function() end } } }, "legs")
end)

Test("test_parts_given_not_table_refused", function()
	Refused({ given = VISION }, "ENT.NextBotOverrideComponents")
end)

Test("test_parts_given_spec_not_table_refused", function()
	Refused({ given = { [VISION] = function() end } }, "ENT.NextBotOverrideComponents.vision")
end)

Test("test_parts_given_spec_without_make_refused", function()
	Refused({ given = { [VISION] = { needs = {} } } }, "make")
end)

Test("test_parts_given_needs_unknown_refused", function()
	Refused({
		given = {
			[VISION] = {
				make = function() end,
				needs = { "legs" },
			},
		},
	}, "legs")
end)

Test("test_parts_given_needs_not_list_refused", function()
	Refused({
		given = {
			[VISION] = {
				make = function() end,
				needs = BODY,
			},
		},
	}, "needs")
end)

Test("test_parts_given_needs_itself_refused", function()
	Refused({
		given = {
			[VISION] = {
				make = function() end,
				needs = { VISION },
			},
		},
	}, "itself")
end)

Test("test_parts_off_and_given_refused", function()
	Refused({
		features = { [VISION] = false },
		given = { [VISION] = { make = function() return Conforming(VISION) end } },
	}, "both")
end)

Test("test_parts_given_not_conforming_errors_at_make", function()
	local partial = Conforming(VISION)
	partial.Hear = nil
	local parts = Kept({ given = { [VISION] = { make = function() return partial end } } })
	local ok, why = pcall(function() return parts:Make(VISION, FAKE_BOT) end)
	assert(not ok and tostring(why):find("Hear", 1, true), "a vision without Hear was made: " .. tostring(why))
end)

Test("test_parts_given_make_returning_nothing_errors", function()
	local parts = Kept({ given = { [VISION] = { make = function() end } } })
	assert(not pcall(function() return parts:Make(VISION, FAKE_BOT) end), "nothing was taken for a vision")
end)

Test("test_parts_given_not_changed_by_later_edit", function()
	local mine = Conforming(VISION)
	local spec = { make = function() return mine end }
	local parts = Kept({ given = { [VISION] = spec } })
	spec.make = function() return Conforming(VISION) end
	assert(parts:Make(VISION, FAKE_BOT) == mine, "the parts read through to the class's table")
end)

-------------------------------------------------------------------------------
-- What the class needs

Test("test_parts_needed_off_refused", function()
	Refused({
		features = { [VISION] = false },
		needed = { VISION },
	}, "its class needs vision")
end)

Test("test_parts_needed_kept_accepted", function()
	KeepsOnly(Kept({
		features = { [VISION] = false },
		needed = { BEHAVIOR, LOCOMOTION, BODY },
	}), {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
	})
end)

Test("test_parts_needed_given_accepted", function()
	-- a given component is kept: what the class needs is the component, not the native one
	Kept({
		given = { [VISION] = { make = function() return Conforming(VISION) end } },
		needed = { VISION },
	})
end)

Test("test_parts_needed_unknown_refused", function()
	Refused({ needed = { "legs" } }, "legs")
end)

-------------------------------------------------------------------------------
-- The kept set itself

Test("test_parts_read_only", function()
	local parts = Kept()
	assert(not pcall(function() parts.vision = false end), "the parts were changed")
end)

Test("test_parts_kept_unknown_errors", function()
	assert(not pcall(function() return Kept():Kept("visoin") end), "a name no component has answered")
end)

Test("test_parts_features_not_changed_by_later_edit", function()
	local features = { [VISION] = false }
	local parts = Kept({ features = features })
	features[VISION] = true
	assert(parts:Kept(VISION) == false, "the parts read through to the class's table")
end)

-------------------------------------------------------------------------------
-- Conformance, and the stand-ins

Test("test_conforms_missing_method_names_it", function()
	local partial = Conforming(BODY)
	partial.Tick = nil
	local ok, why = Components.Conforms(BODY, partial)
	assert(not ok and why:find("Tick", 1, true), "a body without Tick conforms: " .. tostring(why))
end)

Test("test_conforms_userdata_like_index_error", function()
	-- a native handle answers an unknown key by raising, not with nil
	local strict = setmetatable({}, { __index = function(_, key) error("no method " .. key) end })
	local ok = Components.Conforms(BODY, strict)
	assert(not ok, "an object raising on every key conforms")
end)

Test("test_standins_conform", function()
	for _, name in ipairs({ LOCOMOTION, BODY, VISION }) do
		local made = Standins.SPECS[name].make({ loco = {} })
		local ok, why = Components.Conforms(name, made)
		assert(ok, name .. "'s stand-in: " .. tostring(why))
	end
end)

Test("test_blind_sees_no_one", function()
	local blind = Standins.BLIND
	assert(#blind:Events() == 0, "a blind vision told something")
	assert(blind:Enemy() == nil, "a blind vision has an enemy")
	assert(blind:Visible(FAKE_BOT) == false, "a blind vision sees")
	assert(blind:Recognized(FAKE_BOT, 0) == false, "a blind vision recognizes")
	assert(blind:Estimate(FAKE_BOT, 0) == nil, "a blind vision estimates")
	assert(blind:Stress(0) == 0, "a blind vision is stressed")
	-- asked to look, it has no head to turn: its focus never changes, so it tells nothing
	blind:Attend(1, { x = 0, y = 0, z = 0 }, 1, 1)
	blind:Unattend(1)
	assert(#blind:Events() == 0, "a blind vision told of a focus")
end)

Test("test_blind_events_unwritable", function()
	assert(not pcall(function() Standins.BLIND:Events()[1] = {} end), "the shared empty events took a write")
end)

Test("test_headless_crouch_errors", function()
	local ok, why = pcall(function() Standins.HEADLESS:SetCrouching(true) end)
	assert(not ok and tostring(why):find("body is off", 1, true), "a headless body crouched: " .. tostring(why))
	assert(Standins.HEADLESS:IsCrouching() == false, "a headless body crouches")
end)

Test("test_still_follows_nothing", function()
	local still = Standins.SPECS[LOCOMOTION].make({ loco = {} })
	assert(still:Path() == nil, "a still locomotion has a path")
	assert(still:Climb() == nil, "a still locomotion climbs")
	assert(still:CanClimb() == false, "a still locomotion may climb")
	assert(still:Arrived({ x = 0, y = 0, z = 0 }, 1) == false, "a still locomotion arrived")
	for _, verb in ipairs({ "Chase", "Follow", "Precise", "PlanFollow", "Begin" }) do
		local ok, why = pcall(function() still[verb](still, FAKE_BOT, 0) end)
		assert(not ok and tostring(why):find("locomotion is off", 1, true), verb .. ": " .. tostring(why))
	end
end)

Test("test_still_pace_sets_engine_speed", function()
	local speed
	local still = Standins.SPECS[LOCOMOTION].make({ loco = { SetDesiredSpeed = function(_, s) speed = s end } })
	still:Pace(150, 0)
	assert(speed == 150, "a still bot's engine locomotion was not paced: " .. tostring(speed))
end)

print(("%d of %d passed"):format(ran - failures, ran))
os.exit(failures == 0 and 0 or 1)
