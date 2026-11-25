-- nextsoldier.components under plain LuaJIT: which of a bot's components its base builds,
-- from what its class cuts (ENT.Cut) and what its class needs. Run from the repository root:
--   luajit tests/lua/components_test.lua
local function Load(path, name)
	assert(loadfile(path))(name)
	return package.loaded[name]
end

local Components = Load("lua/nextsoldier/components.lua", "nextsoldier.components")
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

local function Kept(cut, needed)
	local parts, why = Components.Parts(cut, needed or {})
	assert(parts, "refused: " .. tostring(why))
	return parts
end

local function Refused(cut, needed, mentions)
	local parts, why = Components.Parts(cut, needed or {})
	assert(parts == nil, "expected a refusal")
	assert(type(why) == "string" and why:find(mentions, 1, true),
		"refusal " .. tostring(why) .. " does not mention " .. mentions)
end

local function KeepsOnly(parts, kept)
	for _, name in ipairs(Components.NAMES) do
		assert(parts[name] == (kept[name] == true), name .. " kept is " .. tostring(parts[name]))
	end
end

Test("test_parts_no_cut_keeps_all", function()
	KeepsOnly(Kept(nil), {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
		[VISION] = true,
	})
end)

Test("test_parts_empty_cut_keeps_all", function()
	KeepsOnly(Kept({}), {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
		[VISION] = true,
	})
end)

Test("test_parts_cut_vision_keeps_the_rest", function()
	KeepsOnly(Kept({ [VISION] = true }), {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
	})
end)

Test("test_parts_cut_false_keeps_it", function()
	KeepsOnly(Kept({ [VISION] = false }), {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
		[VISION] = true,
	})
end)

Test("test_parts_cut_behavior_alone", function()
	KeepsOnly(Kept({ [BEHAVIOR] = true }), {
		[LOCOMOTION] = true,
		[BODY] = true,
		[VISION] = true,
	})
end)

Test("test_parts_cut_body_and_locomotion_together", function()
	KeepsOnly(Kept({ [BODY] = true, [LOCOMOTION] = true }), {
		[BEHAVIOR] = true,
		[VISION] = true,
	})
end)

Test("test_parts_cut_all_four", function()
	KeepsOnly(Kept({ [BEHAVIOR] = true, [LOCOMOTION] = true, [BODY] = true, [VISION] = true }), {})
end)

Test("test_parts_cut_body_under_locomotion_refused", function()
	Refused({ [BODY] = true }, {}, "locomotion needs body")
end)

Test("test_parts_cut_unknown_name_refused", function()
	Refused({ visoin = true }, {}, "visoin")
end)

Test("test_parts_cut_not_boolean_refused", function()
	Refused({ [VISION] = "yes" }, {}, VISION)
end)

Test("test_parts_cut_list_refused", function()
	-- { "vision" } reads as a list; its key is 1, no component's name
	Refused({ VISION }, {}, "1")
end)

Test("test_parts_cut_not_table_refused", function()
	Refused(VISION, {}, "ENT.Cut")
end)

Test("test_parts_needed_cut_refused", function()
	Refused({ [VISION] = true }, { VISION }, "its class needs vision")
end)

Test("test_parts_needed_kept_accepted", function()
	KeepsOnly(Kept({ [VISION] = true }, { BEHAVIOR, LOCOMOTION, BODY }), {
		[BEHAVIOR] = true,
		[LOCOMOTION] = true,
		[BODY] = true,
	})
end)

Test("test_parts_needed_unknown_refused", function()
	Refused(nil, { "legs" }, "legs")
end)

Test("test_parts_read_only", function()
	local parts = Kept(nil)
	assert(not pcall(function() parts[VISION] = false end), "a kept set was changed")
	assert(parts[VISION] == true, "a kept set changed under a refused write")
end)

Test("test_parts_unknown_read_errors", function()
	local parts = Kept(nil)
	assert(not pcall(function() return parts.visoin end), "reading a name no component has answered")
end)

Test("test_parts_cut_not_changed_by_later_edit", function()
	local cut = { [VISION] = true }
	local parts = Kept(cut)
	cut[VISION] = false
	assert(parts[VISION] == false, "the kept set read through to its class's table")
end)

print(("%d of %d passed"):format(ran - failures, ran))
os.exit(failures == 0 and 0 or 1)
