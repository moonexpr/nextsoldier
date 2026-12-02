-- Vision (IVision) and attention. self.vision is whatever implements nextsoldier.components'
-- vision interface: natively the bot's CLuaNextBotVision, in Rust (engine.NextBotVision:
-- nextsoldier's native/src/nextbot/vision.rs), which looks, remembers, ranks and tells; a
-- stand-in; or a class's own. This file is what that vision asks of a bot and its class, the
-- class's hooks it tells in turn, and the ENT methods through which the rest of the bot asks it
-- (Sees, Recognizes, EstimateOf, Violence, GetEnemy).
--
-- What self.vision answers (a handle, never a table of Lua's):
--   :Look()                  a look now, if it is time (the engine's own updates look too)
--   :Events()                what changed since it was asked: { kind, entity }, in order
--   :Enemy()                 the enemy it settled on, or nil
--   :Visible(ent)            ent is in sight as of its last look
--   :Recognized(ent, now)    ent has been in sight for its reaction time, or was
--   :Estimate(ent, at)       where it believes ent is at, and how fast it goes: { x, y, z } x 2
--   :Violence(now)           how violent it is about it, from 0 to 1
--   :Hurt(ent)  :Hear(ent, pos)  :Forget(ent)  :Reset()
--
-- What it asks of the world and the class, called with its table and the bot, then its own
-- arguments: nextsoldier.senses.sight's World (the bodies it may look at, once a game tick for
-- every bot) and NativeOpinion (who it is hostile to, which threat is the worse, how urgent its
-- looks are). The line traced and the PVS tested are the engine's own, from Rust.
--
-- Attention is its vision's (vision:Attend, Unattend, Focus: one with its body's, natively):
-- requests to look at an entity or a place, each with a priority (a whole number) and a
-- lifetime, the focus held for its lifetime unless something more pressing asks. Its vision
-- tells when the focus changes (OnFocus, OnFocusLost, last among its events), and only then are
-- the clients told, who turn the head. A request to look at an entity is a run
-- (nextsoldier.body.watching): a coroutine that follows the entity's eyes for its lifetime,
-- resumed once a look round. What asks, and how pressing each is, is its attention strategy,
-- which a class swaps for its own (AttentionStrategy):
--   interval            seconds between its looks round
--   urgent              the priority from which its head snaps to its focus
--   requests[kind]      { priority, seconds } of the base's own requests, by
--                       kind: "path" (the way ahead of a new path), "hurt"
--                       (whoever hurt it); a kind it lacks is not looked at
--   :Notice(bot, now)   at each look round, attends (Attend, AttendTo) to whatever
--                       else wants its eyes
--   :Watch(bot, now)    or, in its place, a coroutine of its own: it attends, and
--                       yields how long until it wants another say

local Gaze = nextsoldier.body.gaze
local Watching = nextsoldier.body.watching
local Intention = nextsoldier.behavior.intention
local ANSWER_YES = nextsoldier.behavior.action.ANSWER_YES
local Host = nextsoldier.host
local Sight = nextsoldier.senses.sight

-- The events its vision tells, by kind (the binary's names for them).
local SIGHT, LOST_SIGHT, CONTACT, CONTACT_LOST = "OnSight", "OnLostSight", "OnContact", "OnContactLost"
local FOCUS, FOCUS_LOST = "OnFocus", "OnFocusLost"
local LOOKED = "OnLooked"

-- The key attention keeps a place under, apart from every entity's: the
-- world's index.
local PLACE = 0

-- The base's attention strategy: the way ahead of a new path, and whoever
-- hurts it, which its head snaps to. Its enemy is apart: fighting, the
-- clients turn its head to its enemy whatever its focus.
local DefaultAttention = {
	interval = 0.2,
	urgent = 1,
	requests = {
		path = {
			priority = 0,
			seconds = Gaze.HINT_SECONDS,
		},
		hurt = {
			priority = 1,
			seconds = Gaze.HINT_SECONDS,
		},
	},
}
function DefaultAttention:Notice(bot, now) end

-- A look skips tracing what its PVS leaves out (TestPVS, from where it stands, not its eyes),
-- with ways back should that cull what it could see: never what it already knows of (its
-- enemy, who hurt it, what it heard), never on every fifth look, never in a class with
-- ENT.CullByPVS false, and not at all while nextbot2_vision_pvs is 0. Every bot's vision reads
-- it (nextsoldier.senses.sight's World), a bot player's too.
CreateConVar("nextbot2_vision_pvs", "1", FCVAR_ARCHIVE,
	"Whether NextBot2 bots skip tracing for what their PVS leaves out (0: trace for all)", 0, 1)
-- Periodic steps are phased by entity index over this many parts of their interval, so bots
-- made together (a respawn wave) do not all look on one tick (PERFORMANCE §2.2 #1).
local PHASES = 8

local function Hostile(disposition) return disposition == D_HT or disposition == D_FR end

-------------------------------------------------------------------------------
-- What its vision asks of the class (engine.NextBotVision's opinion): who it is hostile to,
-- which threat is the worse, how urgent its looks are. The world it looks at is every bot's
-- (nextsoldier.senses.sight.World).

local NativeOpinion = {}

function NativeOpinion.Disposition(_, bot, other) return (bot:Disposition(other)) end
function NativeOpinion.MoreDangerous(_, bot, a, b) return bot:IsMoreDangerous(a, b) end

-- Its looks' urgency (ScanFactors: its hurry, its mode's violence and its adherence), and
-- whether its battery leaves it the means to look often.
local function Urgency(bot, now)
	local hurry, violence, adherence = bot:ScanFactors(now)
	return { hurry = hurry, violence = violence, adherence = adherence, exhausted = bot:IsExhausted() }
end

function NativeOpinion.Urgency(_, bot, now) return Urgency(bot, now) end

-- A look costs its battery by how fast it looks: a whole ScanCost at the shortest interval
-- (`quickness` 1), less the longer it waits, by ScanCurve.
local function Looked(bot, quickness)
	local curve = bot.BatteryDefaults.ScanCurve or 1
	bot:SpendBattery("ScanCost", quickness ^ curve)
end

function NativeOpinion.Looked(_, bot, interval, quickness) Looked(bot, quickness) end

-- A class's own sight, each in place of the native vision's where set (nextsoldier.senses.
-- sight's Vision): reaction and memory (seconds), range and noticeNear (units), fieldOfView
-- (degrees). A class that notices nothing out of sight sets noticeNear = 0. A key the vision
-- does not know, or a value out of range, refuses the bot at its spawn, naming it.
ENT.Sight = nil

-- Its vision as CLuaNextBotVision, which it needs: an error where the binary has none or
-- refuses it. Whom it is hostile to is its own relations' (the vision's, below), neutral to
-- everyone but as its profile says (DefaultRelationship) and liking whoever shares a faction.
function ENT:SetupVision()
	local host = {
		cullByPVS = self.CullByPVS,
		track = Host.current:Marksmanship().track,
		hostility = "relations",
		-- how often it looks: as it is set each think (VisionPace), each look's cost an event
		pacing = "set",
		defaultDisposition = self.NextBotDefaults.DefaultRelationship or D_NU,
		allyDisposition = D_LI,
	}
	for key, value in pairs(self.Sight or {}) do
		host[key] = value
	end
	self.vision = Sight.Vision(self, NativeOpinion, host)
end

-- The native vision, as nextsoldier.components.Parts takes it: its bot's SetupVision's.
local NATIVE = {
	make = function(bot)
		bot:SetupVision()
		return bot.vision
	end,
}

-------------------------------------------------------------------------------
-- Attention: its runs (what follows something, and its strategy's say), and its strategy

local Attending = {}
Attending.__index = Attending

-- The first time a periodic step of `interval` seconds runs for `bot`: now, phased by its
-- entity index.
local function Phased(bot, interval)
	return CurTime() + interval * (bot:EntIndex() % PHASES) / PHASES
end

-- Its strategy's say, as a run: its own Watch, else its Notice every interval.
local function Say(strategy, bot)
	if strategy.Watch then
		return function(now) strategy:Watch(bot, now) end
	end
	return function(now)
		while true do
			strategy:Notice(bot, now)
			now = coroutine.yield(strategy.interval)
		end
	end
end

-- The key its strategy's say is kept under, apart from every entity's and the place's.
local SAY = "say"

function Attending.New(bot)
	local strategy = bot:AttentionStrategy()
	local attending = setmetatable({
		bot = bot,
		-- what asks, and how pressing each is
		strategy = strategy,
		-- its runs: its strategy's say, and each entity it follows
		runs = Watching.New(),
		-- the enemy its class was told of last (VisionTell)
		enemy = nil,
	}, Attending)
	-- its first say phased, so bots made together do not all look round on one tick
	attending.runs:Start(SAY, function(now)
		coroutine.yield(Phased(bot, strategy.interval) - now)
		Say(strategy, bot)(CurTime())
	end, CurTime())
	return attending
end

-- Each tick: the runs that are due.
function Attending:Update(now)
	self.runs:Resume(now)
end

-- Asks its head to follow ent's eyes, at priority, for seconds: a run, once a look round.
function Attending:Follow(ent, priority, seconds)
	local key, vision, interval = ent:EntIndex(), self.bot.vision, self.strategy.interval
	self.runs:Start(key, function(now)
		local stop = now + seconds
		while now < stop and IsValid(ent) do
			vision:Attend(key, ent:EyePos(), priority, stop - now)
			now = coroutine.yield(interval)
		end
	end, CurTime())
end

-- Its vision's focus told to the clients (the networked look); an entity removed is let go.
function Attending:Focused(event)
	local bot, net = self.bot, self.bot.state.net
	if event.kind == FOCUS_LOST then
		net.looking, net.look, net.urgent = false, NULL, false
		return
	end
	local key = event.key
	local look = key ~= PLACE and Entity(key) or NULL
	if key ~= PLACE and not IsValid(look) then
		bot.vision:Unattend(key)
		self.runs:Stop(key)
		return
	end
	net.looking, net.look, net.lookAt = true, look, event.point
	net.urgent = event.priority >= self.strategy.urgent
end

-------------------------------------------------------------------------------
-- The ENT's vision (TF2's IVision, as NextBot's)

-- Its attention strategy (see the top of this file): the base's, unless the
-- class has its own.
function ENT:AttentionStrategy() return DefaultAttention end

-- Asks its head to look at ent's eyes, following them, at priority, for at least seconds.
function ENT:Attend(ent, priority, seconds)
	self.state.attention:Follow(ent, priority, seconds)
end

-- Asks its head to look at a place, at priority, for at least seconds.
function ENT:AttendTo(pos, priority, seconds)
	self.vision:Attend(PLACE, pos, priority, seconds)
end

-- One of the base's own requests to look at target (an entity or a place),
-- as pressing as its strategy has that kind; none when it has no such kind.
function ENT:AttendAs(kind, target)
	local request = self.state.attention.strategy.requests[kind]
	if not request then return end
	if isentity(target) then
		self:Attend(target, request.priority, request.seconds)
	else
		self:AttendTo(target, request.priority, request.seconds)
	end
end

-- Its runs due at the next tick, not their next look round: something pressing just asked.
function ENT:Refocus() self.state.attention.runs:Wake() end

-- What its vision says of ent, as of its last look: in sight; in sight for its reaction time,
-- or was; where it believes ent is at time at, and how fast it goes ({ x, y, z } x 2), or nil.
-- And how violent it is about it now, from 0 to 1.
function ENT:Sees(ent) return self.vision:Visible(ent) end
function ENT:Recognizes(ent, now) return self.vision:Recognized(ent, now) end
function ENT:EstimateOf(ent, at) return self.vision:Estimate(ent, at) end
function ENT:Violence(now) return self.vision:Violence(now) end

-- The enemy it settled on (its vision's contact), while it is there.
function ENT:GetEnemy()
	local enemy = self.vision:Enemy()
	return IsValid(enemy) and enemy or nil
end

function ENT:HasEnemy() return self:GetEnemy() ~= nil end

-- Its relations, its vision's, which its looks read with no call into Lua (TF2's INextBot
-- IsEnemy and IsFriend; DrGBase's names): toward an entity or a faction (a disposition, or nil
-- to clear it, and a whole-number priority, 0 when none); the factions it is in, joined and
-- left (what every vision reads of it); and how it regards another, and how pressing that is:
-- what its looks and its hearing go by, only the hostile (D_HT, D_FR) seen or heard. Its own
-- relation toward another first, then its factions' (the highest priority), then an ally's
-- where they share one, then its default (SetupVision).
function ENT:AddEntityRelationship(other, disposition, priority)
	self.vision:SetRelation(other, disposition, priority)
end
function ENT:SetFactionRelationship(faction, disposition, priority)
	self.vision:SetFactionRelation(faction, disposition, priority)
end
function ENT:JoinFaction(faction) self.vision:Join(faction) end
function ENT:LeaveFaction(faction) self.vision:Leave(faction) end
function ENT:GetFactions() return self.vision:Factions() end
function ENT:Disposition(other) return self.vision:Disposition(other) end

-- What its looks' interval is of, each from 0 to 1: hurry, its behaviour's ShouldHurry
-- answer; violence, its mode's (ScenarioViolence; its own fighting its vision adds); adherence,
-- full here (a class in a squad has its director's: base_nextsoldier).
function ENT:ScanFactors(now)
	local engine, hurry = nextsoldier.engine, 0
	if self.state.debug and engine and engine.ShouldHurry(self) == ANSWER_YES then hurry = 1 end
	return hurry, self:ScenarioViolence(now), 1
end

-- How violent its mode reckons the fight about it, from 0 to 1: none here.
function ENT:ScenarioViolence(now) return 0 end

function ENT:IsDeaf() return false end
function ENT:GetHearingCoefficient() return self:IsDeaf() and 0 or 1 end

function ENT:GetRangeTo(target)
	if isentity(target) then target = target:GetPos() end
	return self:GetPos():Distance(target)
end

function ENT:SetNoTarget(none)
	if none then self:AddFlags(FL_NOTARGET) else self:RemoveFlags(FL_NOTARGET) end
end

-- A look now, if it is time, and its class told of what it found (its vision looks as the
-- engine updates it too: DrainVision tells those).
function ENT:VisionLook()
	self.vision:Look()
	self:DrainVision()
end

-- Its class told of what its vision found since: VisionTell.
function ENT:DrainVision() self:VisionTell(self.vision:Events()) end

-- The urgency it looks with from now on, set once a think (Think), never asked during a look.
function ENT:VisionPace(now) self.vision:SetUrgency(Urgency(self, now)) end

-- Someone as a step's detail words them: a player by number and name, else class and index;
-- and how far off.
local function Whom(bot, entity)
	if not IsValid(entity) then return "something gone" end
	local who = entity:IsPlayer() and ("player %d (%s)"):format(entity:EntIndex(), entity:Nick())
		or ("%s #%d"):format(entity:GetClass(), entity:EntIndex())
	return ("%s, %.0fu"):format(who, bot:GetPos():Distance(entity:GetPos()))
end

-- Vision's events as the steps a debug session traces (DebugStep).
local STEP_KINDS = {
	[SIGHT] = "sees",
	[LOST_SIGHT] = "loses sight of",
	[CONTACT] = "enemy",
	[CONTACT_LOST] = "enemy lost",
}

-- Vision's events as the class's hooks: sight, and the contact as its enemy.
function ENT:VisionTell(events)
	local attention = self.state.attention
	for _, event in ipairs(events) do
		local entity = event.entity
		if self.DebugTraced and STEP_KINDS[event.kind] then
			self:DebugStep("vision", STEP_KINDS[event.kind], Whom(self, entity))
		end
		if event.kind == LOOKED then
			Looked(self, event.quickness)
		elseif event.kind == SIGHT then
			self:OnSpotted(entity)
		elseif event.kind == LOST_SIGHT then
			self:OnLost(entity)
		elseif event.kind == CONTACT then
			local old = attention.enemy
			attention.enemy = entity
			-- a first enemy is new; another after it is a change (DrGBase's split)
			if IsValid(old) then self:OnEnemyChange(old, entity) else self:OnNewEnemy(entity) end
		elseif event.kind == CONTACT_LOST then
			attention.enemy = nil
			self:OnLastEnemy(entity)
		elseif event.kind == FOCUS or event.kind == FOCUS_LOST then
			attention:Focused(event)
		end
	end
end

-- Which of two threats is the more dangerous: the class's OnFetchEnemy,
-- then the higher priority, then the nearer (nextsoldier.behavior.intention).
function ENT:IsMoreDangerous(a, b)
	return Intention.Better(a, b,
		function(x, y) return self:OnFetchEnemy(x, y) end,
		function(x) local _, priority = self:Disposition(x) return priority end,
		function(x) return self:GetRangeTo(x) end)
end

-- A noise heard (DrGBase's OnSound: sound = { Entity, Pos, SoundLevel,
-- Volume }): a hostile source is known where it was heard, noticed for its
-- next looks wherever it stands, and one with no enemy turns toward it.
function ENT:OnSound(ent, sound)
	if not IsValid(ent) or not Hostile(self:Disposition(ent)) then return end
	if not self:HasEnemy() then self:FaceTowards(sound.Pos) end
	self.vision:Hear(ent, sound.Pos)
end

return {
	Attending = Attending,
	NATIVE = NATIVE,
}
