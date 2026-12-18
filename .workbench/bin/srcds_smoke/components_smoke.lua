-- A bot player's components answered from Rust through NextBot2Components001, as another binary
-- installs one, checked on a live server. Installed by run_srcds_smoke_linux.sh SERVER SECONDS
-- components_smoke.lua as an addon's lua/autorun/server file, NextBot2 and foundation linked beside
-- it. engine.ProbeComponent (the `probe` build) finds the table in the registry and installs a
-- ComponentProbe, answering only Update, as each kind of a plain bot player; an unknown kind and a
-- null table are refused naming them. The engine must then call each probe's Update every tick,
-- until release_components (engine.ProbeComponentsRelease) lets the three go, once each. Every line
-- starts "[smoke]", kept in data/ns_smoke.txt; a check that fails says "FAIL".

local function Say (...)
	local line = table.concat ({ "[smoke]", ... }, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

local function Json (t) return util.TableToJSON (t or {}) or tostring (t) end

local function Fail (...) Say ("FAIL", ...) end

local KINDS = { "locomotion", "body", "vision" }

-- How long the probes are left installed, and how long after their release they are watched.
local HELD, AFTER = 2, 1

local function Released (engine, ply, released)
	local after = engine.ProbeComponentTally ()
	for _, kind in ipairs (KINDS) do
		if after [kind] ~= released [kind] then Fail (kind, "still answered after release_components") end
	end
	ply:Kick ("smoke")
	local panics, dropped = engine.DrainPanicPool ()
	Say ("done", "released", tostring (after.released), "panics", Json (panics), tostring (dropped))
end

local function Held (engine, ply)
	local tally = engine.ProbeComponentTally ()
	Say ("tally", Json (tally))
	for _, kind in ipairs (KINDS) do
		if (tally [kind] or 0) == 0 then Fail (kind, "its Update was never answered") end
	end
	-- the probe refused as an unknown kind was released as it was refused
	if tally.released ~= 1 then Fail ("released before release_components", tostring (tally.released)) end
	Say ("held", Json (engine.OverriddenComponents (ply)))
	engine.ProbeComponentsRelease ()
	local released = engine.ProbeComponentTally ()
	Say ("held after release", Json (engine.OverriddenComponents (ply)), "released", tostring (released.released))
	if released.released ~= 4 then Fail ("release_components released", tostring (released.released)) end
	if next (engine.OverriddenComponents (ply)) then Fail ("still held after release_components") end
	timer.Simple (AFTER, function ()
		local ok, err = pcall (Released, engine, ply, released)
		if not ok then Fail ("released", err) end
	end)
end

local function Refused (engine, ply, what, ...)
	local ok, why = pcall (engine.ProbeComponent, ply, ...)
	Say (what, "refused", tostring (not ok), tostring (why))
	if ok then Fail (what, "was installed") end
	return tostring (why)
end

local function Run ()
	local engine = nextbot2 and nextbot2.engine
	if not engine or engine.refused then
		Fail ("no nextbot2.engine", tostring (engine and engine.refused))
		return
	end
	if not engine.ProbeComponent then
		Fail ("no engine.ProbeComponent: not the probe build")
		return
	end
	local ply = player.CreateNextBot ("ns_smoke_components")
	if not IsValid (ply) then
		Fail ("no bot player (maxplayers?)")
		return
	end
	for _, kind in ipairs (KINDS) do
		local ok, names = pcall (engine.ProbeComponent, ply, kind)
		Say ("installed", kind, tostring (ok), ok and Json (names) or tostring (names))
		if not ok then Fail ("installed", kind, tostring (names)) end
	end
	local why = Refused (engine, ply, "unknown kind", "intention")
	if not why:find ("\"intention\"", 1, true) then Fail ("unknown kind not named", why) end
	why = Refused (engine, ply, "null table", "body", true)
	if not why:find ("body", 1, true) or not why:find ("null", 1, true) then Fail ("null table not named", why) end
	timer.Simple (HELD, function ()
		local ok, err = pcall (Held, engine, ply)
		if not ok then Fail ("held", err) end
	end)
end

file.Write ("ns_smoke.txt", "")
Say ("autorun")
hook.Add ("InitPostEntity", "ns_components_smoke", function () timer.Simple (3, function ()
	local ok, err = pcall (Run)
	if not ok then Fail ("run", err) end
end) end)
