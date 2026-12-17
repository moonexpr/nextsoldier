-- npc_haunted_doll on the server: what its actions (behavior.lua) ask of it, and the players'
-- reports that they see it.
AddCSLuaFile ("shared.lua")
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("haunted_doll/rules.lua")
include ("shared.lua")
include ("behavior.lua")

local Rules = ENT.Rules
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
		-- where it was, by the server's time, for the last HISTORY_SPAN seconds
		history = Rules.NewHistory (Rules.HISTORY_SPAN),
		-- the players who say they see it: player -> the time each began to
		watchers = {},
		-- how many reports each player has sent of late, and how many claims were refused
		reports = {},
		refused = 0,
		hideRetryAt = 0
	}
end

function ENT:InitialAction ()
	return Action ("HauntedDollStalking"):New ()
end

-- Each tick: where it is goes into its history.
function ENT:Think ()
	local doll = self.state and self.state.doll
	if doll then doll.history:Record (CurTime (), self:GetPos ()) end
	return Base.Think (self)
end

function ENT:OnRemove ()
	self:StopStalkSound ()
	Base.OnRemove (self)
end

-------------------------------------------------------------------------------
-- Who looks at it

-- The half angle of the cone round a player's view, as near as the server knows it.
local function ViewHalfAngle (ply)
	local fov = Rules.WidescreenFov (ply:GetFOV (), Rules.SERVER_ASPECT)
	return Rules.ViewHalfAngle (fov, Rules.SERVER_ASPECT, Rules.VIEW_MARGIN)
end

-- Whether nothing that blocks sight lies between an eye and a point.
function ENT:ClearLine (eye, point, ply)
	local trace = util.TraceLine ({ start = eye, endpos = point, filter = { ply, self }, mask = MASK_VISIBLE })
	return not trace.Hit
end

-- The server's own test: whether ply looks at the doll, its view widened by margin degrees.
function ENT:SeenBy (ply, margin)
	local eye, centre = ply:EyePos (), self:WorldSpaceCenter ()
	if not Rules.InView (eye, ply:GetAimVector (), centre, ViewHalfAngle (ply) + margin) then return false end
	return self:ClearLine (eye, centre, ply)
end

-- Whether anyone looks at it: a player the server's own test finds looking, or one who says it
-- sees the doll and whom the server's test, widened by CLAIM_MARGIN, still supports.
function ENT:IsWatched ()
	local watchers = self.state.doll.watchers
	for _, ply in player.Iterator () do
		if ply:Alive () then
			if self:SeenBy (ply, 0) then return true end
			if watchers [ply] then
				if self:SeenBy (ply, Rules.CLAIM_MARGIN) then return true end
				watchers [ply] = nil
			end
		end
	end
	return false
end

-- A player's report, heard at `now`. It says only whether that player sees the doll: when it
-- began to, and where the doll was then, are the server's to work out.
function ENT:HearReport (ply, seeing, now)
	local doll = self.state.doll
	doll.reports [ply] = doll.reports [ply] or Rules.NewReportCount (now)
	if not doll.reports [ply]:Admit (now) then return end
	if not seeing or not ply:Alive () then
		doll.watchers [ply] = nil
		return
	end
	local since = Rules.SeenSince (now, ply:Ping () / 1000, Rules.DRAW_DELAY)
	local positions = doll.history:Between (since, now)
	local centre = self:OBBCenter ()
	for i, position in ipairs (positions) do
		positions [i] = { x = position.x + centre.x, y = position.y + centre.y, z = position.z + centre.z }
	end
	local eye, forward, half = ply:EyePos (), ply:GetAimVector (), ViewHalfAngle (ply)
	local function Clear (position)
		return self:ClearLine (eye, Vector (position.x, position.y, position.z), ply)
	end
	if not Rules.ClaimHolds (eye, forward, half, Rules.CLAIM_MARGIN, positions, Clear) then
		doll.refused = doll.refused + 1
		return
	end
	-- said again, it still began when it first did
	doll.watchers [ply] = Rules.Earliest ({ since, doll.watchers [ply] })
	self:Rewind ()
end

-- Seen from before the server knew: the doll goes back to where it was when the watcher
-- seeing it longest began to, if it has moved more than REWIND_TOLERANCE since; and it stops.
function ENT:Rewind ()
	local doll = self.state.doll
	local sinces = {}
	for _, since in pairs (doll.watchers) do sinces [#sinces + 1] = since end
	local earliest = Rules.Earliest (sinces)
	if not earliest then return end
	local held = Rules.Rewind (doll.history, earliest, self:GetPos (), Rules.REWIND_TOLERANCE)
	if held then
		self:SetPos (Vector (held.x, held.y, held.z))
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

-- The player it haunts: the nearest one alive, or nil.
function ENT:Prey ()
	local nearest, range
	for _, ply in player.Iterator () do
		if ply:Alive () then
			local distance = self:GetRangeTo (ply)
			if not range or distance < range then nearest, range = ply, distance end
		end
	end
	return nearest
end

-- It stops dead: no momentum, and its path waits.
function ENT:Halt ()
	self.loco:SetVelocity (vector_origin)
	self:HoldStill (0.1)
end

-- A hiding place: a spot of the nav mesh (an area's hiding spots, else its centre) in the
-- stalking band round prey, with something between it and prey's eyes. nil for none found.
function ENT:HidingPlace (prey)
	local from, eye = prey:GetPos (), prey:EyePos ()
	local spots = {}
	for _, area in ipairs (navmesh.Find (from, Rules.STALK_MAX, HIDE_STEP, HIDE_STEP)) do
		local places = area:GetHidingSpots ()
		if #places == 0 then places = { area:GetCenter () } end
		for _, spot in ipairs (places) do
			if Rules.InStalkBand (spot:Distance (from)) then spots [#spots + 1] = spot end
		end
	end
	for _ = 1, math.min (HIDE_TRIES, #spots) do
		local spot = table.remove (spots, math.random (#spots))
		if not self:ClearLine (eye, spot + HIDE_HEIGHT, prey) then return spot end
	end
	return nil
end

-- Teleports to a hiding place out of prey's sight. Whether it found one: after a search
-- finds none, the next waits HIDE_RETRY. Done while watched, the clients are told it vanished,
-- or one holding it frozen would go on drawing it where it was.
function ENT:Hide (prey, watched)
	local doll, now = self.state.doll, CurTime ()
	if now < doll.hideRetryAt then return false end
	local spot = self:HidingPlace (prey)
	if not spot then
		doll.hideRetryAt = now + HIDE_RETRY
		return false
	end
	self:SetPos (spot)
	self:Halt ()
	if watched then self:SetNW2Int (self.VanishedKey, self:GetNW2Int (self.VanishedKey, 0) + 1) end
	-- a new track: nothing joins where it was to where it is
	doll.history = Rules.NewHistory (Rules.HISTORY_SPAN)
	doll.history:Record (now, spot)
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

-- Its blow: a share of the health prey has, and the sounds of it.
function ENT:Strike (prey)
	local damage = DamageInfo ()
	damage:SetDamage (Rules.AttackDamage (prey:Health ()))
	damage:SetAttacker (self)
	damage:SetInflictor (self)
	damage:SetDamageType (DMG_SLASH)
	prey:TakeDamageInfo (damage)
	self:EmitSound (DEATH_SOUND)
	prey:EmitSound (ATTACK_SOUNDS [math.random (#ATTACK_SOUNDS)])
end
