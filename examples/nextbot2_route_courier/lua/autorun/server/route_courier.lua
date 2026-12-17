-- The annotations npc_route_courier is steered by: what is happening on the map, for a while.
--   courier_goto                          every courier walks to where you aim
--   courier_note KIND [RADIUS [LIFE [FACTOR]]]
--                                         drops an annotation where you aim, binding couriers
--   courier_clear                         removes the ones courier_note dropped
--   courier_notes                         what binds each courier now, and where it stands
-- And every bot keeps away from a frag grenade once it lands, until it goes off.
-- Superadmins and the server's console only.

local CLASS = "npc_route_courier"

-- How far round a grenade bots keep away, and how long a grenade is watched before it is
-- taken to have landed wherever it is.
local GRENADE_RADIUS = 300
local GRENADE_SETTLE_SPEED = 50
local GRENADE_POLL = 0.2
local GRENADE_POLLS = 25

-- The notes courier_note dropped, so courier_clear can remove them.
local dropped = {}

local function Allowed (ply)
	return not IsValid (ply) or ply:IsSuperAdmin ()
end

local function Couriers ()
	return ents.FindByClass (CLASS)
end

-- Says text to whoever ran a command: a player in chat, the console in its log.
local function Tell (ply, text)
	if IsValid (ply) then ply:ChatPrint (text) else print (text) end
end

local function AimOf (ply)
	return IsValid (ply) and ply:GetEyeTrace ().HitPos or nil
end

-------------------------------------------------------------------------------
-- Errands

concommand.Add ("courier_goto", function (ply)
	local aim = AimOf (ply)
	if not Allowed (ply) or not aim then return end
	for _, courier in ipairs (Couriers ()) do courier:SendTo (aim) end
end)

-------------------------------------------------------------------------------
-- Annotations: dropped where a player aims, binding couriers alone

concommand.Add ("courier_note", function (ply, _, args)
	local aim = AimOf (ply)
	if not Allowed (ply) or not aim then return end
	local spec =
	{
		kind = args [1],
		pos = aim,
		radius = tonumber (args [2]) or 128,
		life = tonumber (args [3]),
		factor = tonumber (args [4]),
		filter = { classes = { CLASS } },
		reason = "courier_note"
	}
	-- a spec that breaks a rule is refused with an error naming what is wrong
	local annotator = nav_notes.Annotator ()
	local ok, note = pcall (annotator.Drop, annotator, spec)
	if not ok then
		Tell (ply, tostring (note))
		return
	end
	dropped [#dropped + 1] = note
	-- a path already planned is not planned again for it: send them on their way afresh
	for _, courier in ipairs (Couriers ()) do courier:Repath () end
end)

concommand.Add ("courier_clear", function (ply)
	if not Allowed (ply) then return end
	for _, note in ipairs (dropped) do note:Remove () end
	dropped = {}
	for _, courier in ipairs (Couriers ()) do courier:Repath () end
end)

-- What binds each courier now: closed areas, areas with a factor, and waypoints; then the
-- annotations binding it where it stands, nearest first.
concommand.Add ("courier_notes", function (ply)
	if not Allowed (ply) then return end
	local annotator = nav_notes.Annotator ()
	for _, courier in ipairs (Couriers ()) do
		local told = annotator:BriefBot (courier)
		local closed, factored = table.Count (told.closed), table.Count (told.factors)
		local line = "%s: %d closed, %d with a factor, %d to pass"
		Tell (ply, string.format (line, tostring (courier), closed, factored, #told.must))
		for note in nav_notes.FindAt (courier:GetPos ()):Filter (courier) do
			Tell (ply, string.format ("  where it stands: %s (%s)", note.kind, note.reason or "no reason"))
		end
	end
end)

-------------------------------------------------------------------------------
-- Grenades: every bot keeps away from one once it lands, until it goes off

-- The note over each grenade's landing place: grenade -> note.
local grenades = {}

-- A note's areas are found once, as it is dropped: a grenade still flying is not dropped on
-- until it slows down, or until it has been watched for long enough.
local function DropOnLanding (grenade)
	local id = "route_courier.grenade." .. grenade:EntIndex ()
	timer.Create (id, GRENADE_POLL, GRENADE_POLLS, function ()
		if not IsValid (grenade) then return timer.Remove (id) end
		local settled = grenade:GetVelocity ():Length () < GRENADE_SETTLE_SPEED
		if not settled and timer.RepsLeft (id) > 0 then return end
		timer.Remove (id)
		grenades [grenade] = nav_notes.Annotator ():Drop (
			{
				kind = "no_pass",
				pos = grenade:GetPos (),
				radius = GRENADE_RADIUS,
				reason = "frag grenade"
			}
		)
		-- the couriers' paths are planned again for it; other bots see it on their next plan
		for _, courier in ipairs (Couriers ()) do courier:Repath () end
	end)
end

hook.Add ("OnEntityCreated", "route_courier.grenades", function (ent)
	if ent:GetClass () == "npc_grenade_frag" then DropOnLanding (ent) end
end)

hook.Add ("EntityRemoved", "route_courier.grenades", function (ent)
	local note = grenades [ent]
	if not note then return end
	note:Remove ()
	grenades [ent] = nil
end)
