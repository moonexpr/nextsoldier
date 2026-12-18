-- Vision (IVision) and attention. self.vision is whatever implements nextbot2.components'
-- vision interface: natively the bot's CLuaNextBotVision, in Rust (engine.SetupVision:
-- nextsoldier's native/src/nb_vision/nextbot_vision.rs), which looks, remembers, ranks and tells; a
-- stand-in; or a class's own. This file is what that vision asks of a bot and its class, the
-- class's hooks it tells in turn, and the ENT methods through which the rest of the bot asks it
-- (CanSeeEntity, CanRecallEntity, PredictEntityMotion, GetStress, GetEnemy).
--
-- What self.vision answers (a handle, never a table of Lua's):
--   :Look()                  a look now, if it is time (the engine's own updates look too)
--   :Events()                what changed since it was asked: { kind, entity }, in order
--   :Enemy()                 the enemy it settled on, or nil
--   :Visible(ent)            ent is in sight as of its last look
--   :Recognized(ent, now)    ent has been in sight for its reaction time, or was
--   :Estimate(ent, at)       where it believes ent is at, and how fast it goes: { x, y, z } x 2
--   :GetStress(now)           how stressed it is, from 0 to 1
--   :Hurt(ent)  :Hear(ent, pos[, chanceDraw, delayDraw])  :Forget(ent)  :Reset()
--
-- The bodies it may look at are the engine's roster, kept by nextbot2.vision once a
-- game tick for every bot; the line traced and the PVS tested are the engine's own, from Rust.
-- It never asks Lua: its class sets its relations, the threat it keeps to and its urgency, and
-- hears its Events.
--
-- Attention is its vision's (vision:Attend, Unattend, Focus: one with its body's, natively):
-- requests to look at an entity or a place, each with a priority (a whole number) and a
-- lifetime, the focus held for its lifetime unless something more pressing asks. Its vision
-- tells when the focus changes (OnFocus, OnFocusLost, last among its events), and only then are
-- the clients told, who turn the head. A request to look at an entity is a run
-- (nextbot2.body.watching): a coroutine that follows the entity's eyes for its lifetime,
-- resumed once a look round. What asks, and how pressing each is, is its attention strategy,
-- which a class swaps for its own (GetAttentionStrategy):
--   interval            seconds between its looks round
--   urgent              the priority from which its head snaps to its focus
--   requests[kind]      { priority, seconds } of the base's own requests, by
--                       kind: "path" (the way ahead of a new path), "hurt"
--                       (whoever hurt it); a kind it lacks is not looked at
--   :Notice(bot, now)   at each look round, attends (Attend, AttendTo) to whatever
--                       else wants its eyes
--   :Watch(bot, now)    or, in its place, a coroutine of its own: it attends, and
--                       yields how long until it wants another say

local Gaze = nextbot2.body.gaze
local AreaExposure = nextbot2.body.area_exposure
local Watching = nextbot2.body.watching
local ANSWER_YES = nextbot2.behavior.action.ANSWER_YES
local Host = nextbot2.host
local Vision = nextbot2.vision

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
-- it, a bot player's too: one setting for the server (engine.SetCullByPVS), told as this loads
-- (each map, as the binary's binding is) and as it changes.
local pvsCull = CreateConVar("nextbot2_vision_pvs", "1", FCVAR_ARCHIVE,
	"Whether NextBot2 bots skip tracing for what their PVS leaves out (0: trace for all)", 0, 1)

local function TellCullByPVS(cull)
	-- with no binary there is no vision to tell
	local engine = nextbot2.engine
	if engine and engine.SetCullByPVS then engine.SetCullByPVS(cull) end
end

TellCullByPVS(pvsCull:GetBool())
cvars.AddChangeCallback("nextbot2_vision_pvs", function(_, _, value) TellCullByPVS(tonumber(value) ~= 0) end,
	"nextbot2.vision")
-- Periodic steps are phased by entity index over this many parts of their interval, so bots
-- made together (a respawn wave) do not all look on one tick (PERFORMANCE §2.2 #1).
local PHASES = 8

local function Hostile(disposition) return disposition == D_HT or disposition == D_FR end

-------------------------------------------------------------------------------
-- What it sets on its vision and hears from it: the vision never calls into Lua. The bodies it
-- looks at are every bot's (nextbot2.vision's roster).

-- Its looks' urgency (ShouldWorry: its hurry, its mode's stress and its adherence), and
-- whether its battery leaves it the means to look often.
local function Urgency(bot, now)
	local hurry, stress, adherence = bot:ShouldWorry(now)
	return { hurry = hurry, stress = stress, adherence = adherence, exhausted = bot:IsExhausted() }
end

-- A look costs its battery by how fast it looks: a whole ScanCost at the shortest interval
-- (`quickness` 1), less the longer it waits, by ScanCurve.
local function Looked(bot, quickness)
	local curve = bot.BatteryDefaults.ScanCurve or 1
	bot:SpendBattery("ScanCost", quickness ^ curve)
end

-- A class's own vision, each key in place of the native vision's where set (nextbot2.vision's
-- Vision): reaction and memory (seconds), range and noticeNear (units), fieldOfView
-- (degrees). A class that notices nothing out of sight sets noticeNear = 0. A key the vision
-- does not know, or a value out of range, refuses the bot at its spawn, naming it.
--- A class's own vision, each key replacing the vision's default where set: `reaction` and `memory`
--- in seconds, `range` and `noticeNear` in units, and `fieldOfView` in degrees. A class that notices
--- nothing out of sight sets `noticeNear` to 0. An unknown key, or a value out of range, refuses the
--- bot at its spawn, naming it. Nil by default.
---@type table?
ENT.Vision = nil

-- Its vision as CLuaNextBotVision, which it needs: an error where the binary has none or
-- refuses it. Whom it is hostile to is its own relations' (the vision's, below), neutral to
-- everyone but as its profile says (DefaultRelationship) and liking whoever shares a faction.
local function Setup(bot)
	local host = {
		cullByPVS = bot.CullByPVS,
		track = Host.current:Marksmanship().track,
		-- how often it looks is as it is set each think (Pace), each look's cost an event;
		-- the worse of two threats is the one its orders keep to (Pin), then its
		-- relations' priority, then the nearer
		hostility = "relations",
		defaultDisposition = bot.NextBotDefaults.DefaultRelationship or D_NU,
		allyDisposition = D_LI,
	}
	for key, value in pairs(bot.Vision or {}) do
		host[key] = value
	end
	bot.vision = Vision.Vision(bot, host)
end

-- The native vision, as nextbot2.components.Parts takes it: Setup's.
local NATIVE = {
	make = function(bot)
		Setup(bot)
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

-- The keys its strategy's say and its exposure are kept under, apart from every entity's and
-- the place's.
local SAY, EXPOSED = "say", "exposure"

-- Exposure (nextbot2.body.area_exposure, L4D2's LookAround): every EXPOSURE_INTERVAL the bot reads
-- the nav area it stands on (within AREA_REACH of its feet); a new one adds the areas completely
-- visible from it, and the areas no longer potentially visible from it are pruned. With no enemy,
-- its idle look goes to the newest exposed area, as a place at EXPOSED_PRIORITY (the lowest, with
-- a path's hint), and an area looked at steadily is cleared. A mesh without visibility data
-- (GetVisibleAreas empty) exposes nothing, so a bot on it looks as before.
local EXPOSURE_INTERVAL, AREA_REACH, EXPOSED_PRIORITY = 0.5, 120, 0
-- The eyes over an area's centre: this share of the hull's height (L4D2's 0.75).
local EYE_SHARE = 0.75

-- The areas completely visible from area, as the exposure holds them.
local function VisibleAreasFrom(area)
	local list = {}
	if not area.GetVisibleAreas then return list end
	for _, other in ipairs(area:GetVisibleAreas()) do
		if other ~= area and IsValid(other) and area:IsCompletelyVisible(other) then
			list[#list + 1] = { id = other:GetID(), center = other:GetCenter(), size = other:GetSizeX() * other:GetSizeY() }
		end
	end
	return list
end

function Attending.New(bot)
	local strategy = bot:GetAttentionStrategy()
	local now = CurTime()
	local attending = setmetatable({
		bot = bot,
		-- what asks, and how pressing each is
		strategy = strategy,
		-- its runs: its strategy's say, and each entity it follows
		runs = Watching.New(),
		-- the enemy its class was told of last (Tell)
		enemy = nil,
		-- the areas it is exposed to and has not looked at, from the area it stands on
		areaExposure = AreaExposure.New(EYE_SHARE * bot:OBBMaxs().z),
		exposedFromArea = nil,
		-- when its focus last changed: how long its head has been steady
		focusChangedAt = now,
	}, Attending)
	-- its first say phased, so bots made together do not all look round on one tick
	attending.runs:Start(SAY, function(now)
		coroutine.yield(Phased(bot, strategy.interval) - now)
		Say(strategy, bot)(CurTime())
	end, now)
	attending.runs:Start(EXPOSED, function(now)
		coroutine.yield(Phased(bot, EXPOSURE_INTERVAL) - now)
		while true do
			attending:ReadExposure(CurTime())
			coroutine.yield(EXPOSURE_INTERVAL)
		end
	end, now)
	return attending
end

-- Where its head looks now: at its focus, else where its body faces.
local function HeadView(bot)
	local net = bot.state.net
	if net.looking and net.lookAt then
		local view = net.lookAt - bot:GetEyePoint()
		if view:LengthSqr() > 0 then return view:GetNormalized() end
	end
	return bot:GetForward()
end

-- One reading of its exposure (see EXPOSURE_INTERVAL above).
function Attending:ReadExposure(now)
	local bot, exposure = self.bot, self.areaExposure
	local area = navmesh.GetNearestNavArea(bot:GetPos(), false, AREA_REACH, false, true)
	if not IsValid(area) then return end
	if area ~= self.exposedFrom then
		self.exposedFrom = area
		exposure:EnterArea(VisibleAreasFrom(area))
	end
	exposure:PruneHidden(now, function(id)
		local other = navmesh.GetNavAreaByID(id)
		return IsValid(other) and area:IsPotentiallyVisible(other)
	end)
	if exposure:Size() == 0 or bot:HasEnemy() then return end
	local spot = exposure:LookAround(now, bot:GetEyePoint(), HeadView(bot), now - self.focusChangedAt)
	if spot then bot:AttendTo(Vector(spot.x, spot.y, spot.z), EXPOSED_PRIORITY, 2 * EXPOSURE_INTERVAL) end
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
	-- its head turns anew: steady from now
	if not net.looking or net.look ~= look or net.lookAt ~= event.point then self.focusChangedAt = CurTime() end
	net.looking, net.look, net.lookAt = true, look, event.point
	net.urgent = event.priority >= self.strategy.urgent
end

-------------------------------------------------------------------------------
-- The ENT's vision (TF2's IVision, as NextBot's)

--- Its attention strategy, what asks its head to look and how pressing each is: the base's, unless
--- the class returns its own. A strategy has `interval`, the seconds between its looks round;
--- `urgent`, the priority from which its head snaps to its focus; `requests`, the base's own requests
--- by kind (`"path"`, `"hurt"`), each `{ priority, seconds }`; and either `Notice (bot, now)`, called
--- at each look round, or `Watch (bot, now)`, a coroutine of its own that yields how long until it
--- wants another say.
---@return table strategy The strategy.
function ENT:GetAttentionStrategy() return DefaultAttention end

--- Asks its head to look at an entity's eyes, following them, for a while.
---@param ent Entity What it looks at.
---@param priority integer How pressing the request is; the most pressing holds its head.
---@param seconds number How long, at least.
---@return nil
function ENT:Attend(ent, priority, seconds)
	self.state.attention:Follow(ent, priority, seconds)
end

--- Asks its head to look at a place for a while.
---@param pos Vector The place.
---@param priority integer How pressing the request is; the most pressing holds its head.
---@param seconds number How long, at least.
---@return nil
function ENT:AttendTo(pos, priority, seconds)
	self.vision:Attend(PLACE, pos, priority, seconds)
end

--- Makes one of the base's own named requests to look at an entity or a place, as pressing and as
--- long as its strategy has that kind. A kind its strategy lacks is not looked at.
---@param kind string The request's kind, such as `"hurt"` or `"path"`.
---@param target Entity|Vector What it looks at.
---@return nil
function ENT:AttendAs(kind, target)
	local request = self.state.attention.strategy.requests[kind]
	if not request then return end
	if isentity(target) then
		self:Attend(target, request.priority, request.seconds)
	else
		self:AttendTo(target, request.priority, request.seconds)
	end
end

--- Has its attention reconsider at the next tick, in place of its next look round: something
--- pressing just asked.
---@return nil
function ENT:Refocus() self.state.attention.runs:Wake() end

--- How much ground it is exposed to and has not looked at yet: the areas completely visible from
--- where it stands. A squad's leader exposed to much walks.
---@return number area In square units.
function ENT:GetExposedArea() return self.state.attention.areaExposure:ExposedArea() end
--- The areas it is exposed to and has not looked at yet.
---@return table areas A list of the areas, the newest last.
function ENT:GetExposedAreas() return self.state.attention.areaExposure.areas end

--- Whether an entity is in sight, as of its vision's last look.
---@param ent Entity The entity asked of.
---@return boolean visible
function ENT:CanSeeEntity(ent) return self.vision:Visible(ent) end
--- Whether an entity has been in sight for its vision's reaction time, or was.
---@param ent Entity The entity asked of.
---@param now number The time, in seconds.
---@return boolean recognized
function ENT:CanRecallEntity(ent, now) return self.vision:Recognized(ent, now) end
--- Where its vision believes an entity is at a time, and how fast it goes.
---@param ent Entity The entity asked of.
---@param at number The time, in seconds.
---@return table? position Where it believes it is, `{ x, y, z }`, or nil for an entity it does not
--- know.
---@return table? velocity How fast it goes, `{ x, y, z }`.
function ENT:PredictEntityMotion(ent, at) return self.vision:Estimate(ent, at) end
--- How stressed it is now: the most of what an enemy fought in sight, being hurt lately and a
--- hostile heard lately each give, never their sum.
---@param now number The time, in seconds.
---@return number stress From 0 to 1.
function ENT:GetStress(now) return self.vision:Stress(now) end

--- The enemy its vision has settled on, while that entity is valid.
---@return Entity? enemy The enemy, or nil for none.
function ENT:GetEnemy()
	local enemy = self.vision:Enemy()
	return IsValid(enemy) and enemy or nil
end

--- Whether it has an enemy.
---@return boolean has True while `GetEnemy` answers one.
function ENT:HasEnemy() return self:GetEnemy() ~= nil end

-- Its relations, its vision's, which its looks read with no call into Lua (TF2's INextBot
-- IsEnemy and IsFriend; DrGBase's names): toward an entity or a faction (a disposition, or nil
-- to clear it, and a whole-number priority, 0 when none); the factions it is in, joined and
-- left (what every vision reads of it); and how it regards another, and how pressing that is:
-- what its looks and its hearing go by, only the hostile (D_HT, D_FR) seen or heard. Its own
-- relation toward another first, then its factions' (the highest priority), then an ally's
-- where they share one, then its default (Setup).
--- Sets how it regards one entity. Only what it hates or fears is seen or heard as a threat.
---@param other Entity The entity.
---@param disposition? number GMod's `D_HT` (hate), `D_FR` (fear), `D_LI` (like) or `D_NU` (neutral),
--- or nil to clear it.
---@param priority integer How much it matters, 0 where none.
---@return nil
function ENT:AddEntityRelationship(other, disposition, priority)
	self.vision:SetRelation(other, disposition, priority)
end
--- Sets how it regards everyone in a faction.
---@param faction string The faction's name.
---@param disposition? number GMod's `D_*`, or nil to clear it.
---@param priority integer How much it matters, 0 where none.
---@return nil
function ENT:SetFactionRelationship(faction, disposition, priority)
	self.vision:SetFactionRelation(faction, disposition, priority)
end
--- Puts it in a faction. Bots sharing a faction like each other.
---@param faction string The faction's name.
---@return nil
function ENT:JoinFaction(faction) self.vision:Join(faction) end
--- Takes it out of a faction.
---@param faction string The faction's name.
---@return nil
function ENT:LeaveFaction(faction) self.vision:Leave(faction) end
--- The factions it is in.
---@return table factions A list of faction names.
function ENT:GetFactions() return self.vision:Factions() end
--- How it regards another: its own relation toward it first, then its factions', then liking an
--- ally that shares a faction, then its default (`NextBotDefaults.DefaultRelationship`, `D_NU` where
--- none).
---@param other Entity The body regarded.
---@return number disposition GMod's `D_*`.
---@return number priority How much it matters.
function ENT:GetDisposition(other) return self.vision:Disposition(other) end

--- What sets how often it looks, each from 0 to 1. A class in a squad gives its director's
--- adherence, as `base_nextsoldier` does.
---@param now number The time, in seconds.
---@return number hurry 1 where its behaviour answers yes to `ShouldHurry`, else 0.
---@return number stress Its mode's, `GetAmbientStress`'s; its vision adds its own fighting.
---@return number adherence 1 here.
function ENT:ShouldWorry(now)
	local engine, hurry = nextbot2.engine, 0
	if self.state.debug and engine and engine.ShouldHurry(self) == ANSWER_YES then hurry = 1 end
	return hurry, self:GetAmbientStress(now), 1
end

--- A hook for the stress the gamemode reckons about it, apart from its own (`GetStress`). 0 by
--- default.
---@param now number The time, in seconds.
---@return number stress From 0 to 1.
function ENT:GetAmbientStress(now) return 0 end

--- A hook for whether it is deaf: false by default.
---@return boolean deaf
function ENT:IsDeaf() return false end
--- How well it hears: 0 when deaf, else 1.
---@return number coefficient
function ENT:GetHearingCoefficient() return self:IsDeaf() and 0 or 1 end

--- Its distance to a point, or to a body where it stands.
---@param target Vector|Entity The point or the body.
---@return number distance In units.
function ENT:DistanceTo(target)
	if isentity(target) then target = target:GetPos() end
	return self:GetPos():Distance(target)
end

--- Sets or clears `FL_NOTARGET` on it.
---@param none boolean True to set it, false to clear it.
---@return nil
function ENT:SetNoTarget(none)
	if none then self:AddFlags(FL_NOTARGET) else self:RemoveFlags(FL_NOTARGET) end
end

local Tell

-- Its class told of what its vision found since its last look (the engine updates it too).
local function Drain(bot) Tell(bot, bot.vision:Events()) end

--- Takes a look now, if one is due, and tells the class what it found. The engine's vision looks
--- each update and the base's think tells the class what it found, so a class calls this only to look
--- at its own time, as base_nextsoldier's intention does each update.
---@return boolean true
function ENT:PerformLook()
	self.vision:Look()
	Drain(self)
	return true
end

-- The urgency it looks with from now on, set once a think (Think), never asked during a look.
local function Pace(bot, now) bot.vision:SetUrgency(Urgency(bot, now)) end

-- The threat its orders keep to (their ThreatToKeep: a chase's target, a squad leader's enemy),
-- pinned on its vision once a think (Think), which ranks it first; none, and it is let go.
local function Pin(bot)
	local keep = nextbot2.engine.Query(bot, "ThreatToKeep")
	bot.vision:Pin(isentity(keep) and IsValid(keep) and keep or nil)
end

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
function Tell(bot, events)
	local attention = bot.state.attention
	for _, event in ipairs(events) do
		local entity = event.entity
		if bot.DebugTraced and STEP_KINDS[event.kind] then
			bot:DebugStep("vision", STEP_KINDS[event.kind], Whom(bot, entity))
		end
		if event.kind == LOOKED then
			Looked(bot, event.quickness)
		elseif event.kind == SIGHT then
			bot:OnSpotted(entity)
		elseif event.kind == LOST_SIGHT then
			bot:OnLost(entity)
		elseif event.kind == CONTACT then
			local old = attention.enemy
			attention.enemy = entity
			-- a first enemy is new; another after it is a change (DrGBase's split)
			if IsValid(old) then bot:OnEnemyChange(old, entity) else bot:OnNewEnemy(entity) end
		elseif event.kind == CONTACT_LOST then
			attention.enemy = nil
			bot:OnLastEnemy(entity)
		elseif event.kind == FOCUS or event.kind == FOCUS_LOST then
			attention:Focused(event)
		end
	end
end

--- A hook: it heard a noise. The default makes a hostile source known where it was heard, noticed by
--- its next looks wherever it stands, and turns a bot with no enemy toward it.
---@param ent Entity The noise's source.
---@param soundData table `{ Entity, Pos, SoundLevel, Volume }`.
---@return nil
-- DrGBase's OnSound. Whether it is heard at its range, and how long it takes to be recognized, are
-- the vision's rules (L4D2's) over two draws made here, the one place chance enters.
function ENT:OnSoundHeard(ent, soundData)
	if not IsValid(ent) or not Hostile(self:GetDisposition(ent)) then return end
	if not self:HasEnemy() then self:FaceTowards(soundData.Pos) end
	self.vision:Hear(ent, soundData.Pos, math.random(), math.random())
end

return {
	Attending = Attending,
	Setup = Setup,
	Drain = Drain,
	Pace = Pace,
	Pin = Pin,
	Tell = Tell,
	NATIVE = NATIVE,
}
