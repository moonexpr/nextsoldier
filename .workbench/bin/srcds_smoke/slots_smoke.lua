-- nb2_debug's custom slots on a live server (B14): NextSoldier has claimed the first vacant addon
-- slot as it loaded, nb2_debug's help lists it with its label, and its server drawer runs with no
-- viewer and with a squadless bot. Installed by run_srcds_smoke_linux.sh SERVER SECONDS
-- slots_smoke.lua as an addon's lua/autorun/server file. Every line starts "[smoke]", kept in
-- data/ns_smoke.txt; a check that fails says "FAIL".

local function Say (...)
	local line = table.concat ({ "[smoke]", ... }, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

local function Fail (...) Say ("FAIL", ...) end

timer.Simple (3, function ()
	local Debug = nextbot2 and nextbot2.debug and nextbot2.debug.model
	if not Debug then return Fail ("no nextbot2.debug.model") end
	Say ("layers", table.concat (Debug.LAYERS, " "))
	if rawget (Debug, "AIWAR") ~= nil then Fail ("AIWAR still on the model") end
	local vacant, holder = Debug.IsVacant (Debug.ADDON1)
	Say ("ADDON1", tostring (vacant), tostring (holder))
	if vacant or holder ~= "nextsoldier" then Fail ("NextSoldier holds no ADDON1") end
	Say ("help", Debug.Help ())
	local ok, err = pcall (Debug.Claim, Debug.ADDON1, "smoke", "a smoke's", function () end)
	Say ("second holder", tostring (ok), tostring (err))
	if ok then Fail ("a second holder was let claim ADDON1") end
	for _, claim in ipairs (Debug.Claims ()) do
		local drawn, why = pcall (claim.draw, {}, CurTime ())
		Say ("drawer", claim.slot, tostring (drawn), tostring (why))
		if not drawn then Fail (claim.slot, "drawer failed with no viewer", tostring (why)) end
	end
	Say ("done")
end)
