-- npc_haunted_doll on the server: what its actions (behavior.lua) ask of it, and the players'
-- reports that they see it.
AddCSLuaFile ("shared.lua")
AddCSLuaFile ("cl_init.lua")
include ("shared.lua")
include ("behavior.lua")

local Base = baseclass.Get ("base_nextbot2")

local CLASS = "npc_haunted_doll"
local MESSAGE = ENT.SeenMessage
util.AddNetworkString (MESSAGE)

-- How far over its feet a hiding place is judged from, and how many places one search tries.
local HIDE_HEIGHT = Vector (0, 0, 16)
local HIDE_TRIES = 40
-- How long after a search found nowhere to hide the next one waits.
local HIDE_RETRY = 1
-- How far up and down the nav mesh is searched for hiding places.
local HIDE_STEP = 512
-- How long a stalk's sound takes to fade once the doll is looked at.
local STALK_FADE = 1.5

local STALK_SOUNDS = {}
for _, name in ipairs (file.Find ("sound/ambient/chatter/*.wav", "GAME")) do
	STALK_SOUNDS [#STALK_SOUNDS + 1] = "ambient/chatter/" .. name
end
local WALK_SOUND = "npc/roach/rch_walk.wav"
local ATTACK_SOUNDS =
{
	"physics/body/body_medium_break2.wav",
	"physics/body/body_medium_break3.wav",
	"physics/body/body_medium_break4.wav"
}
local DEATH_SOUND = "npc/roach/rch_die.wav"

-------------------------------------------------------------------------------
-- Setup

function ENT:Initialize ()
	Base.Initialize (self)
	-- refused (no binary module): the base has said why and is removing it
	if not (self.state and self.state.debug) then return end
	self.state.doll =
	{
		-- where it was for the last HISTORY_SPAN seconds, oldest first: { time, pos }s
		places = {},
		-- the players who say they see it: player -> the time each began to
		watchers = {},
		-- the reports each player has sent this second: { from, heard }; and how many claims were refused
		reports = {},
		refused = 0,
		hideRetryAt = 0
	}
end

function ENT:GetInitialAction ()
	return Action ("HauntedDollStalking"):New ()
end

-- Each tick: where it is goes into its history.
function ENT:Think ()
	if self.state and self.state.doll then self:RecordPlace (CurTime ()) end
	return Base.Think (self)
end

function ENT:OnRemove ()
	self:StopStalkSound ()
	Base.OnRemove (self)
end

-------------------------------------------------------------------------------
-- Where it was, by the server's own time

function ENT:RecordPlace (now)
	local places = self.state.doll.places
	places [#places + 1] = { time = now, pos = self:GetPos () }
	while places [1].time < now - self.HISTORY_SPAN do table.remove (places, 1) end
end

-- Where it was at a time: on the line between the two places round it, or the oldest one held
-- for a time before that. nil while none is held.
function ENT:PlaceAt (time)
	local places = self.state.doll.places
	for i = #places, 1, -1 do
		local place, after = places [i], places [i + 1]
		if place.time <= time then
			if not after then return place.pos end
			return LerpVector ((time - place.time) / (after.time - place.time), place.pos, after.pos)
		end
	end
	return places [1] and places [1].pos
end

-------------------------------------------------------------------------------
-- Who looks at it

-- The server's own test: whether ply has a point of the doll in sight, its view widened by
-- margin degrees. GetFOV is for a 4:3 screen, so it is widened to the screen the server assumes.
function ENT:SeenBy (ply, margin, point)
	local aspect = self.SERVER_ASPECT
	local fov = math.deg (2 * math.atan (math.tan (math.rad (ply:GetFOV ()) / 2) * aspect / (4 / 3)))
	return self:InSight (ply:EyePos (), ply:GetAimVector (), self:ViewHalfAngle (fov, aspect) + margin, point, ply)
end

-- Whether anyone looks at it: a player the server's own test finds looking, or one who says it
-- sees the doll and whom the server's test, widened by CLAIM_MARGIN, still supports.
function ENT:IsWatched ()
	local watchers, centre = self.state.doll.watchers, self:WorldSpaceCenter ()
	for _, ply in player.Iterator () do
		if ply:Alive () then
			if self:SeenBy (ply, 0, centre) then return true end
			if watchers [ply] then
				if self:SeenBy (ply, self.CLAIM_MARGIN, centre) then return true end
				watchers [ply] = nil
			end
		end
	end
	return false
end

-- Whether a player's report is one of the first REPORTS_A_SECOND it sent this second: more than
-- an honest client sends, and the rest go unheard.
function ENT:AdmitReport (ply, now)
	local reports = self.state.doll.reports
	local count = reports [ply]
	if not count or now - count.from >= 1 then
		count = { from = now, heard = 0 }
		reports [ply] = count
	end
	count.heard = count.heard + 1
	return count.heard <= self.REPORTS_A_SECOND
end

-- Whether the server's own test supports a player's claim to have seen the doll since a time: it
-- was in that player's sight, widened by CLAIM_MARGIN, at one of the places it has been since.
function ENT:ClaimHolds (ply, since)
	local centre, first = self:OBBCenter (), self:PlaceAt (since)
	if not first then return false end
	if self:SeenBy (ply, self.CLAIM_MARGIN, first + centre) then return true end
	for _, place in ipairs (self.state.doll.places) do
		if place.time > since and self:SeenBy (ply, self.CLAIM_MARGIN, place.pos + centre) then return true end
	end
	return false
end

-- A player's report, heard at `now`. It says only whether that player sees the doll: when it
-- began to, and where the doll was then, are the server's to work out.
function ENT:HearReport (ply, seeing, now)
	if not self:AdmitReport (ply, now) then return end
	local doll = self.state.doll
	if not seeing or not ply:Alive () then
		doll.watchers [ply] = nil
		return
	end
	-- it began to a trip over the network ago, and its client draws the doll DRAW_DELAY behind
	local since = now - ply:Ping () / 1000 - self.DRAW_DELAY
	if not self:ClaimHolds (ply, since) then
		doll.refused = doll.refused + 1
		return
	end
	-- said again, it still began when it first did
	doll.watchers [ply] = math.min (since, doll.watchers [ply] or since)
	self:Rewind ()
end

-- Seen from before the server knew: the doll goes back to where it was when the watcher
-- seeing it longest began to, if it has moved more than REWIND_TOLERANCE since; and it stops.
function ENT:Rewind ()
	local earliest = math.huge
	for _, since in pairs (self.state.doll.watchers) do earliest = math.min (earliest, since) end
	local held = self:PlaceAt (earliest)
	if held and held:Distance (self:GetPos ()) > self.REWIND_TOLERANCE then
		self:SetPos (held)
		self:Repath ()
	end
	self:Halt ()
end

net.Receive (MESSAGE, function (_, ply)
	local doll = net.ReadEntity ()
	local seeing = net.ReadBool ()
	if not (IsValid (doll) and doll:GetClass () == CLASS and doll.state and doll.state.doll) then return end
	doll:HearReport (ply, seeing, CurTime ())
end)

-------------------------------------------------------------------------------
-- What its actions ask of it

-- The player it haunts: the nearest one alive, or nil. The base's own answer is the enemy its
-- vision settled on, and the doll's vision is off.
function ENT:GetEnemy ()
	local nearest, range
	for _, ply in player.Iterator () do
		if ply:Alive () then
			local distance = self:DistanceTo (ply)
			if not range or distance < range then nearest, range = ply, distance end
		end
	end
	return nearest
end

-- It stops dead: no momentum, and its path waits.
function ENT:Halt ()
	self:StopMoving ()
	self.loco:SetVelocity (vector_origin)
	self:HoldStill (0.1)
end

-- A hiding place: a spot of the nav mesh (an area's hiding spots, else its centre) in the
-- stalking band round the enemy, with something between it and the enemy's eyes. nil for none found.
function ENT:HidingPlace (enemy)
	local from, eye = enemy:GetPos (), enemy:EyePos ()
	local spots = {}
	for _, area in ipairs (navmesh.Find (from, self.STALK_MAX, HIDE_STEP, HIDE_STEP)) do
		local places = area:GetHidingSpots ()
		if #places == 0 then places = { area:GetCenter () } end
		for _, spot in ipairs (places) do
			local distance = spot:Distance (from)
			if distance >= self.STALK_MIN and distance <= self.STALK_MAX then spots [#spots + 1] = spot end
		end
	end
	for _ = 1, math.min (HIDE_TRIES, #spots) do
		local spot = table.remove (spots, math.random (#spots))
		if not self:ClearLine (eye, spot + HIDE_HEIGHT, enemy) then return spot end
	end
	return nil
end

-- Teleports to a hiding place out of the enemy's sight. Whether it found one: after a search
-- finds none, the next waits HIDE_RETRY. Done while watched, the clients are told it vanished,
-- or one holding it frozen would go on drawing it where it was.
function ENT:Hide (enemy, watched)
	local doll, now = self.state.doll, CurTime ()
	if now < doll.hideRetryAt then return false end
	local spot = self:HidingPlace (enemy)
	if not spot then
		doll.hideRetryAt = now + HIDE_RETRY
		return false
	end
	self:SetPos (spot)
	self:Halt ()
	if watched then self:SetNW2Int (self.VanishedKey, self:GetNW2Int (self.VanishedKey, 0) + 1) end
	-- a new track: nothing joins where it was to where it is
	doll.places = {}
	self:RecordPlace (now)
	doll.watchers = {}
	return true
end

function ENT:StartStalkSound ()
	self:StopStalkSound ()
	if #STALK_SOUNDS == 0 then return end
	local sound = CreateSound (self, STALK_SOUNDS [math.random (#STALK_SOUNDS)])
	sound:Play ()
	self.state.doll.stalkSound = sound
end

function ENT:FadeStalkSound ()
	local doll = self.state.doll
	if not doll.stalkSound then return end
	doll.stalkSound:FadeOut (STALK_FADE)
	doll.stalkSound = nil
end

function ENT:StopStalkSound ()
	local doll = self.state and self.state.doll
	if not (doll and doll.stalkSound) then return end
	doll.stalkSound:Stop ()
	doll.stalkSound = nil
end

function ENT:StepSound () self:EmitSound (WALK_SOUND) end

-- Its blow: a share of the health the enemy has, and the sounds of it.
function ENT:Strike (enemy)
	local damage = DamageInfo ()
	damage:SetDamage (math.max (1, enemy:Health () * self.ATTACK_SHARE))
	damage:SetAttacker (self)
	damage:SetInflictor (self)
	damage:SetDamageType (DMG_SLASH)
	enemy:TakeDamageInfo (damage)
	self:EmitSound (DEATH_SOUND)
	enemy:EmitSound (ATTACK_SOUNDS [math.random (#ATTACK_SOUNDS)])
end
