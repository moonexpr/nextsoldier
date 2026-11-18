-- What a soldier knows of the enemies it sees, as TF2's bots know it
-- (IVision, CKnownEntity): an enemy in sight is seen at once and
-- recognized only after the soldier's reaction time (tf_bot_difficulty's,
-- features.aiwar.marksmanship); once recognized it stays so, remembered
-- where it was last seen, until it has been out of sight for the memory.
-- The most dangerous recognized enemy in sight is the soldier's contact,
-- kept while remembered when none is in sight; a soldier that pursues
-- (TF2's GetPrimaryKnownThreat with onlyVisibleThreats false) takes the most
-- dangerous it remembers when none is in sight.
--
-- Each look also reads where an enemy in sight is going, as an eye does: an
-- alpha-beta-gamma filter (a steady-state Kalman filter of position,
-- velocity and acceleration) over its looks, its gains the soldier's
-- (tuning.track: alpha, beta, gamma; lower, slower to read a change of
-- course; gamma 0, blind to acceleration). An enemy first seen, back in
-- sight or heard is read afresh, standing still. Estimate(handle, at) is
-- where the soldier believes it is at a time, and how fast it goes.
--
-- Its events are the orders' (features.aiwar.ns_behaviors): the caller tells the
-- soldier's behaviour each one, with the enemy's handle.
--
-- How often it looks is its urgency's (ScanInterval): from SCAN_MAX seconds at ease to
-- SCAN_MIN at the most urgent, each factor from 0 to 1: hurry (its behaviour's ShouldHurry),
-- violence (the fighting about it), and adherence (how well its commander meets the
-- director's commands: a squad whose commander fails them looks the harder).
local ipairs, pairs = ipairs, pairs
local max, min = math.max, math.min
local setmetatable = setmetatable
module ("nextsoldier.senses.vision")

SIGHT, LOST_SIGHT = "OnSight", "OnLostSight"
CONTACT, CONTACT_LOST = "OnContact", "OnContactLost"

-- Seconds between looks: at ease, and at the most urgent (CTFBot rescans every 0.9 to 1.1 s).
SCAN_MAX, SCAN_MIN = 1, 0.2

local function Unit (x) return max (0, min (1, x or 0)) end

-- Its urgency, from 0 to 1, of its factors: any one raises it, and together they raise it
-- more, as independent chances do; full adherence leaves it to the others.
function Urgency (hurry, violence, adherence)
	return 1 - (1 - Unit (hurry)) * (1 - Unit (violence)) * Unit (adherence == nil and 1 or adherence)
end

-- Seconds until its next look, of its factors (Urgency).
function ScanInterval (hurry, violence, adherence)
	return SCAN_MAX - (SCAN_MAX - SCAN_MIN) * Urgency (hurry, violence, adherence)
end

local Vision = {}
Vision.__index = Vision

-- tuning: { reaction, memory (in seconds), unseen (pursues the remembered),
-- track = { alpha, beta, gamma } }.
function New (tuning)
	local track = tuning.track
	return setmetatable (
		{
			reaction = tuning.reaction,
			memory = tuning.memory,
			unseen = tuning.unseen == true,
			alpha = track.alpha,
			beta = track.beta,
			gamma = track.gamma,
			-- handle -> { pos, seenAt, since (in sight from, nil out of it), recognized,
			-- at, velocity, acceleration (its motion as read, at seenAt) }
			known = {},
			contact = nil
		}, Vision)
end

local function Add (events, kind, handle)
	events [#events + 1] =
	{
		kind = kind,
		handle = handle
	}
end

function Vision:Visible (handle)
	local entry = self.known [handle]
	return entry ~= nil and entry.since ~= nil
end

function Vision:Recognized (handle, now)
	local entry = self.known [handle]
	if not entry then return false end
	return entry.recognized or (entry.since ~= nil and now - entry.since >= self.reaction)
end

-- Where it was last seen, and when; nil once forgotten.
function Vision:LastKnown (handle)
	local entry = self.known [handle]
	if not entry then return nil end
	return entry.pos, entry.seenAt
end

-- Where the soldier believes handle is at, and its velocity then: its
-- motion as last read, carried on from its last look.
function Vision:Estimate (handle, at)
	local entry = self.known [handle]
	local t = at - entry.seenAt
	local half = 0.5 * t * t
	local p, v, a = entry.at, entry.velocity, entry.acceleration
	return
	{ x = p.x + v.x * t + a.x * half, y = p.y + v.y * t + a.y * half, z = p.z + v.z * t + a.z * half },
	{ x = v.x + a.x * t, y = v.y + a.y * t, z = v.z + a.z * t }
end

function Vision:Contact ()
	return self.contact
end

-- The most dangerous (better(a, b): a is) of the recognized enemies, in
-- sight or (inSight false) any remembered.
local function Best (self, better, inSight)
	local best
	for handle, entry in pairs (self.known) do
		if entry.recognized and (entry.since or not inSight) and (best == nil or better (handle, best)) then best = handle end
	end
	return best
end

-- The contact after this look: the most dangerous in sight; with none in
-- sight, the most dangerous remembered when pursuing, else the contact as
-- it was while it is remembered.
local function PickContact (self, better)
	local best = Best (self, better, true)
	if best then return best end
	if self.unseen then return Best (self, better, false) end
	if self.contact and self.known [self.contact] then return self.contact end
	return nil
end

local function SetContact (self, contact, events)
	if contact == self.contact then return end
	local old = self.contact
	self.contact = contact
	if contact then
		Add (events, CONTACT, contact)
	else
		Add (events, CONTACT_LOST, old)
	end
end

-- Read afresh at pos: there, standing still.
local function Fresh (entry, pos)
	entry.at = { x = pos.x, y = pos.y, z = pos.z }
	entry.velocity = { x = 0, y = 0, z = 0 }
	entry.acceleration = { x = 0, y = 0, z = 0 }
end

local AXES = { "x", "y", "z" }

-- One look's reading of entry's motion, dt after the last, seen at pos:
-- the motion as read carried on to now, then corrected by the gains'
-- shares of the surprise.
local function Track (self, entry, pos, dt)
	local at, velocity, acceleration = entry.at, entry.velocity, entry.acceleration
	local half = 0.5 * dt * dt
	for _, k in ipairs (AXES) do
		local predicted = at [k] + velocity [k] * dt + acceleration [k] * half
		local surprise = pos [k] - predicted
		at [k] = predicted + self.alpha * surprise
		velocity [k] = velocity [k] + acceleration [k] * dt + self.beta * surprise / dt
		acceleration [k] = acceleration [k] + self.gamma * surprise / half
	end
end

-- A look at now: seen = handle -> its position, for every enemy in sight.
-- Returns the events, in the order they happened.
function Vision:Update (now, seen, better)
	local events = {}
	for handle, pos in pairs (seen) do
		local entry = self.known [handle]
		if not entry then
			entry = {}
			self.known [handle] = entry
		end
		if not entry.since then
			entry.since = now
			Add (events, SIGHT, handle)
			Fresh (entry, pos)
		elseif now > entry.seenAt then
			-- two looks at once tell nothing of its motion
			Track (self, entry, pos, now - entry.seenAt)
		end
		entry.pos, entry.seenAt = pos, now
		if not entry.recognized and now - entry.since >= self.reaction then entry.recognized = true end
	end
	for handle, entry in pairs (self.known) do
		if not seen [handle] then
			if entry.since then
				Add (events, LOST_SIGHT, handle)
				entry.since = nil
			end
			-- a glimpse not recognized is not remembered: seen again, it waits the reaction time again
			if not entry.recognized or now - entry.seenAt >= self.memory then self.known [handle] = nil end
		end
	end
	SetContact (self, PickContact (self, better), events)
	return events
end

-- An enemy heard at now, at pos (TF2's OnSound adding a known entity):
-- known to be an enemy, remembered from now where it was heard, not in
-- sight; the events, as Update's.
function Vision:Hear (now, handle, pos, better)
	local events = {}
	local entry = self.known [handle]
	if not entry then
		entry = {}
		self.known [handle] = entry
	end
	entry.pos, entry.seenAt, entry.recognized = pos, now, true
	Fresh (entry, pos)
	SetContact (self, PickContact (self, better), events)
	return events
end

-- Forgets every known enemy alive(handle) says is no more (removed, dead),
-- the contact picked again at once; the events, as Update's.
function Vision:Prune (alive, better)
	local events, lost = {}, false
	for handle in pairs (self.known) do
		if not alive (handle) then
			self.known [handle] = nil
			lost = lost or handle == self.contact
		end
	end
	if lost then SetContact (self, PickContact (self, better), events) end
	return events
end

-- Forgets an enemy at once (it died or left); the events, as Update's.
-- Given better, the contact it was is picked again at once, else at the
-- next look (none until then).
function Vision:Forget (handle, better)
	local events = {}
	if not self.known [handle] then return events end
	self.known [handle] = nil
	if self.contact == handle then
		SetContact (self, better and PickContact (self, better) or nil, events)
	end
	return events
end
