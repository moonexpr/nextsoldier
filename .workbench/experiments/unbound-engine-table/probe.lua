-- Lists what NextBot2's binary publishes at nextbot2.engine when opened as GMod opens it
-- (gmod13_open), in LuaJIT under jaycemod's harness, with no server library loaded to bind.
-- Run from jaycemod's root: luajit <this file>
local T = dofile ("tests/harness.lua")

local BINARY = "addons/nextsoldier/native/target/release/libnextbot2.so"

nextbot2, player = nil, {}
local ok, err = pcall (assert (package.loadlib (BINARY, "gmod13_open")))
assert (ok, err)
local keys = {}
for key, value in pairs (nextbot2.engine) do
	keys [#keys + 1] = key .. " (" .. type (value) .. ")"
end
table.sort (keys)
print (#keys .. " keys: " .. table.concat (keys, ", "))
print ("refused: " .. tostring (nextbot2.engine.refused))
