-- Whether engine.ComputePath with an empty spec crashes the server, for a bot player standing on
-- the mesh, for one whose last known area is stale (put in gm_construct's pool) and for one held
-- on gm_construct's ladder, protected and not. Each call is said before it is made, so the last
-- line said before a crash names the one that crashed. Every line starts "[smoke]", kept in
-- data/ns_smoke.txt.

local function Say (...)
	local parts = { "[smoke]" }
	for _, part in ipairs ({ ... }) do parts [#parts + 1] = tostring (part) end
	local line = table.concat (parts, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

local DRY, POOL = Vector (-2700, 6238, -139), Vector (-2283, 6096, -198)
local GOAL = Vector (-2475, 6150, -169)

local function Compute (ply, label, spec)
	Say ("calling", label)
	local ok, found, fitted = pcall (nextbot2.engine.ComputePath, Path ("Follow"), ply, GOAL, spec)
	Say ("returned", label, tostring (ok), tostring (found), tostring (fitted))
end

hook.Add ("InitPostEntity", "nextsoldier/probe/empty-spec", function () timer.Simple (3, function ()
	local ply, why = player.CreateNextBot2 ("ns_spec")
	if not IsValid (ply) then
		Say ("FAIL", "no bot player", tostring (why))
		return
	end
	ply:SetPos (DRY)
	timer.Simple (1, function ()
		Compute (ply, "dry_full",  { jumpHeight = 58, deathDropHeight = 200 })
		Compute (ply, "dry_empty", {})
		ply:SetPos (POOL)
		timer.Simple (1, function ()
			Compute (ply, "pool_full",  { jumpHeight = 58, deathDropHeight = 200 })
			Compute (ply, "pool_empty", {})
			-- held on gm_construct's ladder, halfway up
			ply:SetPos (Vector (-2920, -1076, -60))
			ply:SetMoveType (MOVETYPE_LADDER)
			timer.Simple (0.5, function ()
				Compute (ply, "ladder_empty", {})
				-- unprotected, as the ladder probe called it: the timer's own handler takes the error
				Say ("calling", "ladder_empty_unprotected")
				timer.Simple (0.5, function () Say ("done") end)
				nextbot2.engine.ComputePath (Path ("Follow"), ply, GOAL, {})
			end)
		end)
	end)
end) end)
