-- Which keys put a bot player standing at the top of gm_construct's ladder (the vent, area 2269)
-- on the ladder, and which take it down it: each try places the bot crouched at the vent's lip,
-- presses its keys through StartCommand for 3 s and keeps its position and move type every
-- 0.05 s. Every line starts "[smoke]", kept in data/ns_smoke.txt.

local function Say (...)
	local parts = { "[smoke]" }
	for _, part in ipairs ({ ... }) do parts [#parts + 1] = tostring (part) end
	local line = table.concat (parts, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

-- The vent's lip, 16 in from the ladder's face (y -1058, its face to the south).
local START = Vector (-2920, -1042, -16)
local FACE_Y = -1058
local SOUTH, NORTH = -90, 90

-- Each try: a phase a tick, from what the bot is now. A phase answers yaw, pitch, forward (-1..1)
-- and whether it crouches or jumps.
local TRIES =
{
	{
		label = "south_then_back",
		keys = function (ply, onLadder)
			if onLadder then return SOUTH, 60, 1, true end
			if ply:GetPos ().z < -17 then return SOUTH, 60, -1, true end
			return SOUTH, 0, 1, true
		end
	},
	{
		label = "north_back_then_forward",
		keys = function (ply, onLadder)
			if onLadder then return NORTH, 60, -1, true end
			if ply:GetPos ().z < -17 then return NORTH, 60, 1, true end
			return NORTH, 0, -1, true
		end
	},
	{
		label = "south_past_face_then_back",
		keys = function (ply, onLadder)
			if onLadder then return SOUTH, 60, 1, true end
			if ply:GetPos ().y < FACE_Y - 16 then return SOUTH, 60, -1, true end
			return SOUTH, 0, 1, true
		end
	},
	{
		label = "south_looking_down",
		keys = function (ply, onLadder)
			return SOUTH, 60, 1, true
		end
	},
	{
		label = "north_back_standing",
		keys = function (ply, onLadder)
			if onLadder then return NORTH, 60, -1, false end
			if ply:GetPos ().z < -17 then return NORTH, 60, 1, false end
			return NORTH, 0, -1, true
		end
	}
}

local ply, current, try, began

hook.Add ("StartCommand", "nextsoldier/probe/ladder-down", function (who, cmd)
	if who ~= ply or not try or not began then return end
	local onLadder = ply:GetMoveType () == MOVETYPE_LADDER
	local yaw, pitch, forward, crouch, jump = try.keys (ply, onLadder)
	cmd:ClearButtons ()
	cmd:ClearMovement ()
	cmd:SetViewAngles (Angle (pitch, yaw, 0))
	ply:SetEyeAngles (Angle (pitch, yaw, 0))
	cmd:SetForwardMove (forward * 200)
	local buttons = 0
	if forward > 0 then buttons = buttons + IN_FORWARD end
	if forward < 0 then buttons = buttons + IN_BACK end
	if crouch then buttons = buttons + IN_DUCK end
	if jump then buttons = buttons + IN_JUMP end
	cmd:SetButtons (buttons)
end)

-- the same as the move itself, where a bot player's command is not the one moved by
hook.Add ("SetupMove", "nextsoldier/probe/ladder-down", function (who, mv, cmd)
	if who ~= ply or not try or not began then return end
	local onLadder = ply:GetMoveType () == MOVETYPE_LADDER
	local yaw, pitch, forward, crouch, jump = try.keys (ply, onLadder)
	local angles = Angle (pitch, yaw, 0)
	mv:SetAngles (angles)
	mv:SetMoveAngles (angles)
	mv:SetForwardSpeed (forward * 200)
	mv:SetSideSpeed (0)
	local buttons = 0
	if forward > 0 then buttons = buttons + IN_FORWARD end
	if forward < 0 then buttons = buttons + IN_BACK end
	if crouch then buttons = buttons + IN_DUCK end
	if jump then buttons = buttons + IN_JUMP end
	mv:SetButtons (buttons)
	try.setup = (try.setup or 0) + 1
end)

local function Step ()
	local now = CurTime ()
	if not try then
		current = current + 1
		try = TRIES [current]
		if not try then
			hook.Remove ("Think", "nextsoldier/probe/ladder-down")
			Say ("done")
			return
		end
		ply:SetMoveType (MOVETYPE_WALK)
		ply:SetPos (START)
		ply:SetVelocity (-ply:GetVelocity ())
		ply:SetEyeAngles (Angle (0, SOUTH, 0))
		try.placed, try.next = now, now
		began = nil
		return
	end
	if not began then
		if now - try.placed < 1 then return end
		began = now
		try.ladder, try.minZ = 0, math.huge
	end
	if now >= try.next then
		try.next = now + 0.05
		local p = ply:GetPos ()
		try.minZ = math.min (try.minZ, p.z)
		if ply:GetMoveType () == MOVETYPE_LADDER then try.ladder = try.ladder + 0.05 end
		Say ("track", try.label, string.format ("%.2f", now - began), string.format ("%.0f %.0f %.0f", p.x, p.y, p.z),
			"movetype", ply:GetMoveType (), ply:IsOnGround () and "ground" or "air", "vz",
			string.format ("%.0f", ply:GetVelocity ().z), "crouched", tostring (ply:Crouching ()))
	end
	if now - began >= 3 then
		local p = ply:GetPos ()
		Say ("result", try.label, "onLadder", string.format ("%.2fs", try.ladder), "end",
			string.format ("%.0f %.0f %.0f", p.x, p.y, p.z), "minZ", string.format ("%.0f", try.minZ), "hp",
			ply:Health (), "setups", try.setup or 0)
		try = nil
	end
end

hook.Add ("InitPostEntity", "nextsoldier/probe/ladder-down", function () timer.Simple (3, function ()
	local why
	ply, why = player.CreateNextBot2 ("ns_ladder")
	if not IsValid (ply) then
		Say ("FAIL", "no bot player", tostring (why))
		return
	end
	current = 0
	timer.Simple (1, function ()
		hook.Add ("Think", "nextsoldier/probe/ladder-down", function ()
			local ok, err = pcall (Step)
			if not ok then
				Say ("FAIL", "step", tostring (err))
				hook.Remove ("Think", "nextsoldier/probe/ladder-down")
			end
		end)
	end)
end) end)
