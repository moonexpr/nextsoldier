-- base_nextbot2's components as the source has them, under plain LuaJIT: each native
-- implementation answers its interface (nextbot2.components.INTERFACES), and no component
-- reaches another's object or state: only the bot's composition root (init.lua) and the
-- component's own file touch it, and the rest ask the bot. Run from the repository root:
--   luajit tests/lua/architecture_test.lua
assert(loadfile("lua/nextbot2/components.lua"))("nextbot2.components")
local Components = package.loaded["nextbot2.components"]

local ENTITIES = "lua/entities/"
-- The base, the soldier on it and the classes on them: every Lua file in their folders, found
-- on disk, so a file added to one is held to the rule without a line here.
local CLASSES = { "base_nextbot2", "base_nextsoldier", "npc_pathfollower" }
local FILES = {}
for _, class in ipairs(CLASSES) do
	local list = assert(io.popen("cd " .. ENTITIES .. " && find " .. class .. " -name '*.lua' | sort"))
	for path in list:lines() do FILES[#FILES + 1] = path end
	list:close()
end
assert(#FILES > 20, "found only " .. #FILES .. " files of the bot classes")

local failures, ran = 0, 0

local function Test(name, body)
	ran = ran + 1
	local ok, why = pcall(body)
	if not ok then
		failures = failures + 1
		io.stderr:write("FAIL " .. name .. ": " .. tostring(why) .. "\n")
	end
end

local function Read(path)
	local file = assert(io.open(path, "r"))
	local text = file:read("*a")
	file:close()
	return text
end

-- The Lua methods a native handle's class registers (impl Native for <class> in Rust).
local function NativeMethods(rust, class)
	local block = rust:match("impl Native for " .. class .. " {(.-)%];")
	assert(block, "no impl Native for " .. class)
	local methods = {}
	for name in block:gmatch('%(c"([%w_]+)"') do methods[name] = true end
	return methods
end

local function Covers(methods, name, what)
	for _, method in ipairs(Components.INTERFACES[name]) do
		assert(methods[method], what .. " has no " .. method .. ", which " .. name .. "'s interface asks")
	end
end

Test("test_native_vision_answers_its_interface", function()
	Covers(NativeMethods(Read("native/src/engine/nextbot_bind.rs"), "NextBotVision"), Components.VISION, "CLuaNextBotVision")
end)

Test("test_native_body_answers_its_interface", function()
	Covers(NativeMethods(Read("native/src/engine/nextbot_bind.rs"), "NextBotBody"), Components.BODY, "CLuaNextBotBody")
end)

Test("test_native_locomotion_answers_its_interface", function()
	local methods = {}
	for name in Read(ENTITIES .. "base_nextbot2/locomotion/sv_locomotion.lua"):gmatch("function Loco:([%w_]+)%(") do
		methods[name] = true
	end
	Covers(methods, Components.LOCOMOTION, "sv_locomotion's Loco")
end)

-- Each component's object or state, and the only files that may touch it: its own folder's, or
-- one file of it (an owner is a path or the folder it begins).
local OWNED = {
	{
		what = "the vision (self.vision)",
		pattern = "[%w_]+%.vision%f[^%w_]",
		owners = { "base_nextbot2/vision/" },
	},
	{
		-- not state.body, what a class keeps of its own on its body (base_nextsoldier's weapons),
		-- nor nextbot2.body or nextsoldier.body, the libraries' collections
		what = "the body (self.body)",
		pattern = "[%w_]+%.body%f[^%w_]",
		except = {
			["state.body"] = true,
			["nextbot2.body"] = true,
			["nextsoldier.body"] = true,
		},
		owners = { "base_nextbot2/body/" },
	},
	{
		what = "the locomotion (state.loco)",
		pattern = "state%.loco",
		owners = { "base_nextbot2/locomotion/" },
	},
	{
		what = "the attention (state.attention)",
		pattern = "state%.attention",
		owners = { "base_nextbot2/vision/" },
	},
	{
		what = "the jumps (state.jumps)",
		pattern = "state%.jumps",
		owners = { "base_nextbot2/locomotion/sv_jumps.lua" },
	},
}

-- A file's lines with their comments cut.
local function CodeLines(path)
	local lines = {}
	for line in (Read(path) .. "\n"):gmatch("(.-)\n") do lines[#lines + 1] = (line:gsub("%-%-.*$", "")) end
	return lines
end

Test("test_components_touch_only_their_own", function()
	local found = {}
	for _, file in ipairs(FILES) do
		local lines = CodeLines(ENTITIES .. file)
		for _, owned in ipairs(OWNED) do
			local allowed = file == "base_nextbot2/init.lua"
			for _, owner in ipairs(owned.owners) do allowed = allowed or file:sub(1, #owner) == owner end
			if not allowed then
				for number, line in ipairs(lines) do
					local at = line:match(owned.pattern)
					if at and not (owned.except and owned.except[at]) then
						found[#found + 1] = file .. ":" .. number .. " touches " .. owned.what
					end
				end
			end
		end
	end
	assert(#found == 0, "\n  " .. table.concat(found, "\n  "))
end)

-- How the bot holds each object, and its interface: what it may ask of it, by method only (a
-- field read is the native implementation's, which another would not have).
local HELD = {
	{
		pattern = "state%.loco([:.])([%w_]+)",
		name = Components.LOCOMOTION,
	},
	{
		pattern = "[%w_]+%.vision([:.])([%w_]+)",
		name = Components.VISION,
	},
	{
		pattern = "self%.body([:.])([%w_]+)",
		name = Components.BODY,
	},
}

Test("test_objects_asked_only_through_their_interface", function()
	local found = {}
	for _, held in ipairs(HELD) do
		local methods = {}
		for _, method in ipairs(Components.INTERFACES[held.name]) do methods[method] = true end
		for _, file in ipairs(FILES) do
			for number, line in ipairs(CodeLines(ENTITIES .. file)) do
				for separator, member in line:gmatch(held.pattern) do
					if separator == "." or not methods[member] then
						found[#found + 1] = file .. ":" .. number .. " asks " .. held.name .. " for " .. separator .. member
					end
				end
			end
		end
	end
	assert(#found == 0, "\n  " .. table.concat(found, "\n  "))
end)

print(("%d of %d passed"):format(ran - failures, ran))
os.exit(failures == 0 and 0 or 1)
