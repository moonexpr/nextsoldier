-- Vision (IVision): what it sees and hears, how dangerous each is, the
-- enemy it settles on, and its attention: what its head looks at. Its state
-- is self.state.senses.
--
-- Where the binary has CLuaNextBotVision (engine.NextBotVision), the looks, what it knows and
-- its memory are Rust's, as its IVision: this file keeps what a class has its say over (who
-- it is hostile to, which threat is the worse, how urgent its looks are: NativeOpinion) and
-- what reaches GMod's own Lua functions (NativeWorld), and tells the class's hooks what the
-- vision tells it (Drain). Otherwise the looks below are Lua's.
--
-- Attention (nextsoldier.body.attention: native where the binary is, else
-- its Lua twin) takes requests to look at an entity or a place, each with a
-- priority and a lifetime, and holds its focus for that lifetime unless
-- something more pressing asks; the clients turn the head to that focus.
-- What asks, and how pressing each is, is its attention strategy, which a
-- class swaps for its own (AttentionStrategy):
--   interval          seconds between its looks round
--   urgent            the priority from which its head snaps to its focus
--   requests[kind]    { priority, seconds } of the base's own requests, by
--                     kind: "path" (the way ahead of a new path), "hurt"
--                     (whoever hurt it); a kind it lacks is not looked at
--   :Notice(bot, now) at each look, attends (Attend, AttendTo) to whatever
--                     else wants its eyes

local Attention = nextsoldier.body.attention
local Gaze = nextsoldier.body.gaze
local Vision = nextsoldier.senses.vision
local Intention = nextsoldier.behavior.intention
local ANSWER_YES = nextsoldier.behavior.action.ANSWER_YES
local Host = nextsoldier.host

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

-- Its sight: how far, how wide (the whole cone), and how often it looks
-- (TF2's IVision update), how soon it recognizes what it sees and how long
-- it remembers. Range and cone are near DrGBase's, which the war's orders
-- were tuned against.
local SIGHT_RANGE, FOV_COS = 15000, math.cos(math.rad(150 / 2))
local NOTICE_NEAR = 200
-- Its looks come every Vision.ScanInterval of its ScanFactors, from SCAN_MIN to SCAN_MAX
-- seconds; the first is phased within the shortest.
local LOOK_INTERVAL = Vision.SCAN_MIN
-- How long being hurt keeps it violent about it, falling off over the span; how violent a
-- hostile it heard lately counts, and an enemy fought in sight.
local HURT_SPAN, HEARD_VIOLENCE, FIGHT_VIOLENCE = 5, 0.5, 1
-- A look skips tracing what its PVS leaves out (TestPVS, from where it stands, not its eyes),
-- with ways back should that cull what it could see: never what it already knows of (its
-- enemy, who hurt it, what it heard), never on every FULL_LOOK-th look, never in a class
-- with ENT.CullByPVS false, and not at all while nextbot2_vision_pvs is 0.
local FULL_LOOK = 5
local PVS_CULL = CreateConVar("nextbot2_vision_pvs", "1", FCVAR_ARCHIVE,
	"Whether NextBot2 bots skip tracing for what their PVS leaves out (0: trace for all)", 0, 1)
-- Periodic steps are phased by entity index over this many parts of their interval, so bots
-- made together (a respawn wave) do not all look on one tick (PERFORMANCE §2.2 #1).
local PHASES = 8
-- It pursues an enemy out of sight, the most dangerous it remembers, and
-- remembers one for DrGBase's SpotDuration, which the war's orders were
-- tuned against.
local REACTION, MEMORY = 0.1, 30
-- How long a hostile noise it heard keeps its source noticed.
local HEARD_NOTICE = 2
-- What any of them may look at: the players, NPCs and NextBots, and what
-- else a mode marks as fought (ent.Combatant: a team's sentry), gathered
-- once a COMBATANTS_EVERY seconds for every bot's looks.
local COMBATANTS_EVERY = 1
local combatants, combatantsAt = {}, -math.huge

local function Combatants(now)
	if now - combatantsAt < COMBATANTS_EVERY then return combatants end
	combatants, combatantsAt = {}, now
	for _, ent in ents.Iterator() do
		if ent:IsPlayer() or ent:IsNPC() or ent:IsNextBot() or ent.Combatant then combatants[#combatants + 1] = ent end
	end
	return combatants
end

-- Whether a known enemy is still there to fight.
local function Alive(ent) return IsValid(ent) and ent:Health() > 0 end

-- Whether the line from eye to point reaches other (or nothing).
local function Clear(eye, point, bot, other)
	local tr = util.TraceLine({ start = eye, endpos = point, mask = MASK_SHOT, filter = bot })
	return not tr.Hit or tr.Entity == other
end

-- Another's eyes: a soldier's own, else its EyePos.
local function EyesOf(other)
	if other.GetEyePosition then return other:GetEyePosition() end
	return other:EyePos()
end

local function Hostile(disposition) return disposition == D_HT or disposition == D_FR end

-------------------------------------------------------------------------------
-- What CLuaNextBotVision asks of the world and of a class (engine.NextBotVision's host): each
-- method is called with its table and the bot, then its own arguments.

local NativeWorld = {}

function NativeWorld.Combatants(_, bot) return Combatants(CurTime()) end

function NativeWorld.Targetable(_, bot, other)
	return IsValid(other) and other:Health() > 0 and not other:IsFlagSet(FL_NOTARGET)
end

function NativeWorld.Alive(_, bot, other) return Alive(other) end
function NativeWorld.Center(_, bot, other) return IsValid(other) and other:WorldSpaceCenter() or nil end
function NativeWorld.Eyes(_, bot, other) return IsValid(other) and EyesOf(other) or nil end
function NativeWorld.Facing(_, bot, who) return IsValid(who) and who:GetForward() or nil end

-- The line from `from` to `to` reaches `other` (or nothing, when there is no other).
function NativeWorld.LineClear(_, bot, from, to, other)
	local tr = util.TraceLine({ start = from, endpos = to, mask = MASK_SHOT, filter = bot })
	if IsValid(other) then return not tr.Hit or tr.Entity == other end
	return not tr.Hit
end

function NativeWorld.InPVS(_, bot, other) return bot:TestPVS(other) end
function NativeWorld.CullsByPVS() return PVS_CULL:GetBool() end

local NativeOpinion = {}

function NativeOpinion.Disposition(_, bot, other) return (bot:Disposition(other)) end
function NativeOpinion.MoreDangerous(_, bot, a, b) return bot:IsMoreDangerous(a, b) end

-- Its looks' urgency (ScanFactors: its hurry, its violence and its adherence), and whether its
-- battery leaves it the means to look often.
function NativeOpinion.Urgency(_, bot, now)
	local hurry, violence, adherence = bot:ScanFactors(now)
	return { hurry = hurry, violence = violence, adherence = adherence, exhausted = bot:IsExhausted() }
end

-- A look costs its battery by how fast it looks (Senses:Scan's).
function NativeOpinion.Looked(_, bot, interval)
	local curve = bot.BatteryDefaults.ScanCurve or 1
	bot:SpendBattery("ScanCost", (Vision.SCAN_MIN / interval) ^ curve)
end

-- Its vision's own reading of what it knows, as `senses.sight` has it (nextsoldier.senses.vision's
-- Visible, Recognized and Estimate, whose points are tables).
local function NativeSight(native)
	local function Plain(v) return { x = v.x, y = v.y, z = v.z } end
	return {
		Visible = function(_, ent) return IsValid(ent) and native:Visible(ent) end,
		Recognized = function(_, ent, now) return IsValid(ent) and native:Recognized(ent, now) end,
		Estimate = function(_, ent, at)
			local position, velocity = native:Estimate(ent, at)
			if not position then return nil end
			return Plain(position), Plain(velocity)
		end,
	}
end

-- Its attention, kept by its body (CLuaNextBotBody), as nextsoldier.body.attention is: what
-- the engine's own AimHeadTowards asks reaches it too.
local function NativeAttention(body)
	return {
		Track = function(_, now, key, x, y, z, priority, seconds)
			body:Attend(key, Vector(x, y, z), priority, seconds)
		end,
		Focus = function()
			local key, point = body:Focus()
			if key then return key, point.x, point.y, point.z end
		end,
		Forget = function(_, key) body:Forget(key) end,
	}
end

-- Its vision as the binary's CLuaNextBotVision, or nil where the binary has none (or refuses
-- it, which is said once).
local refusedNative
local function NativeVision(bot)
	local engine = nextsoldier.engine
	if not (engine and engine.NextBotVision) then return nil end
	local ok, native = pcall(engine.NextBotVision, bot, {
		world = NativeWorld,
		opinion = NativeOpinion,
		cullByPVS = bot.CullByPVS,
		track = Host.current:Marksmanship().track,
	})
	if ok then return native end
	if not refusedNative then
		refusedNative = true
		ErrorNoHalt("base_nextbot2: no native vision, its looks are Lua's: " .. tostring(native) .. "\n")
	end
	return nil
end

local Senses = {}
Senses.__index = Senses

-- The first time a periodic step of `interval` seconds runs for `bot`: now, phased by its
-- entity index.
local function Phased(bot, interval)
	return CurTime() + interval * (bot:EntIndex() % PHASES) / PHASES
end

function Senses.New(bot, previous)
	local self = setmetatable({
		bot = bot,
		-- its sight with its host's marksmanship: how its eyes read where an
		-- enemy is going (nextsoldier.senses.vision's track)
		sight = nil,
		-- the next look for enemies (Scan), and how many it has made
		nextLook = Phased(bot, LOOK_INTERVAL),
		looks = 0,
		-- what its head looks at, as its strategy asks, the priority each was
		-- asked at, by key, and the next look round (Update)
		attention = nil,
		strategy = bot:AttentionStrategy(),
		priorities = {},
		nextFocus = Phased(bot, bot:AttentionStrategy().interval),
		-- the hostile it heard, each noticed wherever it stands until its time
		noticed = setmetatable({}, { __mode = "k" }),
		-- who last hurt it, noticed wherever it stands, and when it was hurt
		attacker = nil,
		hurtAt = -math.huge,
		-- the enemy it settled on (vision's contact), or nil
		enemy = nil,
		-- which of two is the more dangerous, as vision ranks them
		better = function(a, b) return bot:IsMoreDangerous(a, b) end,
		-- its CLuaNextBotVision, where the binary has one: it looks, remembers and ranks
		native = nil,
	}, Senses)
	local native = previous and previous.native or NativeVision(bot)
	if native then
		if previous and previous.native then native:Reset() end
		self.native = native
		self.sight = NativeSight(native)
	else
		self.sight = Vision.New({
			reaction = REACTION,
			memory = MEMORY,
			unseen = true,
			track = Host.current:Marksmanship().track,
		})
	end
	local body = bot.state.body and bot.state.body.native
	self.attention = body and NativeAttention(body) or Attention.New()
	return self
end

-- What its vision has told since: the class's hooks hear of it (VisionTell). Nothing where its
-- looks are Lua's, which tell as they look.
function Senses:Drain()
	local native = self.native
	if native then self.bot:VisionTell(native:Events()) end
end

-- Each tick, a look round at its strategy's interval: whatever wants its
-- eyes noticed, then its focus told to the clients (the networked look);
-- an entity removed is forgotten at once.
function Senses:Update(now)
	self:Drain()
	if now < self.nextFocus then return end
	local bot, attention, strategy = self.bot, self.attention, self.strategy
	self.nextFocus = now + strategy.interval
	strategy:Notice(bot, now)
	local key, x, y, z = attention:Focus(now)
	while key and key ~= PLACE and not IsValid(Entity(key)) do
		attention:Forget(key)
		key, x, y, z = attention:Focus(now)
	end
	local net = bot.state.net
	net.looking = key ~= nil
	net.look = key and key ~= PLACE and Entity(key) or NULL
	net.urgent = key ~= nil and self.priorities[key] >= strategy.urgent
	if key then net.lookAt = Vector(x, y, z) end
end

-- Asks its head to look at pos, kept under key, at priority, for at least
-- seconds from now.
function Senses:Track(key, pos, priority, seconds)
	self.attention:Track(CurTime(), key, pos.x, pos.y, pos.z, priority, seconds)
	self.priorities[key] = priority
end

-- A look for enemies every LOOK_INTERVAL (its intention's): the removed and
-- the dead forgotten before any is ranked, then what it sees now
-- (VisionUpdate).
function Senses:Scan(now)
	if self.native then
		-- its own looks come as the engine updates it; this one is at its intention's pace, and
		-- neither is before its time
		self.native:Look()
		self:Drain()
		return
	end
	if now < self.nextLook then return end
	local bot = self.bot
	local interval = bot:ScanInterval(now)
	self.nextLook = now + interval
	self.looks = self.looks + 1
	-- a look costs its battery by how fast it looks: a whole ScanCost at the shortest interval,
	-- less the longer it waits, by ScanCurve (1: 5 a second at 0.2 s, 0.2 a second at 1 s)
	local curve = bot.BatteryDefaults.ScanCurve or 1
	bot:SpendBattery("ScanCost", (Vision.SCAN_MIN / interval) ^ curve)
	bot:VisionTell(self.sight:Prune(Alive, self.better))
	bot:VisionUpdate(now)
end

-- Whether this look may skip tracing for what its PVS leaves out (see FULL_LOOK).
function Senses:Culls()
	return PVS_CULL:GetBool() and self.bot.CullByPVS and self.looks % FULL_LOOK ~= 0
end

-- How violent it is about it now, from 0 to 1: an enemy fought in sight, being hurt lately
-- (falling off over HURT_SPAN), a hostile heard lately.
function Senses:Violence(now)
	if self.native then return self.native:Violence(now) end
	local violence = math.max(0, 1 - (now - self.hurtAt) / HURT_SPAN)
	local enemy = self.enemy
	if IsValid(enemy) and self.sight:Visible(enemy) then violence = math.max(violence, FIGHT_VIOLENCE) end
	for _, untilAt in pairs(self.noticed) do
		if untilAt > now then
			violence = math.max(violence, HEARD_VIOLENCE)
			break
		end
	end
	return violence
end

-- Whether it notices other wherever it faces: its enemy (looked for
-- wherever it walks, as TF2's head aims at its threat), who hurt it, or one
-- it heard.
function Senses:Notices(other, now)
	return other == self.enemy or other == self.attacker or (self.noticed[other] or 0) > now
end

-------------------------------------------------------------------------------
-- The ENT's vision (TF2's IVision, as NextBot's)

-- Its attention strategy (see the top of this file): the base's, unless the
-- class has its own.
function ENT:AttentionStrategy() return DefaultAttention end

-- Asks its head to look at ent's eyes, at priority, for at least seconds.
function ENT:Attend(ent, priority, seconds)
	self.state.senses:Track(ent:EntIndex(), ent:EyePos(), priority, seconds)
end

-- Asks its head to look at a place, at priority, for at least seconds.
function ENT:AttendTo(pos, priority, seconds)
	self.state.senses:Track(PLACE, pos, priority, seconds)
end

-- One of the base's own requests to look at target (an entity or a place),
-- as pressing as its strategy has that kind; none when it has no such kind.
function ENT:AttendAs(kind, target)
	local request = self.state.senses.strategy.requests[kind]
	if not request then return end
	if isentity(target) then
		self:Attend(target, request.priority, request.seconds)
	else
		self:AttendTo(target, request.priority, request.seconds)
	end
end

-- Its focus told again at the next tick, not its next look round: something
-- pressing just asked.
function ENT:Refocus() self.state.senses.nextFocus = 0 end

-- The enemy it settled on (its vision's contact), while it is there.
function ENT:GetEnemy()
	local enemy = self.state.senses.enemy
	return IsValid(enemy) and enemy or nil
end

function ENT:HasEnemy() return self:GetEnemy() ~= nil end

-- How it regards another, and how pressing that is: what its looks and its hearing
-- go by, only the hostile (D_HT, D_FR) seen or heard. Neutral to everyone here; a
-- class with relations says otherwise (base_nextsoldier's factions).
function ENT:Disposition(other) return D_NU, 0 end

-- What its looks' interval is of (Vision.ScanInterval), each from 0 to 1: hurry, its
-- behaviour's ShouldHurry answer; violence, its own fighting or its mode's
-- (ScenarioViolence), the greater; adherence, full here (a class in a squad has its
-- director's: base_nextsoldier).
function ENT:ScanFactors(now)
	local engine, hurry = nextsoldier.engine, 0
	if self.state.debug and engine and engine.ShouldHurry(self) == ANSWER_YES then hurry = 1 end
	return hurry, math.max(self.state.senses:Violence(now), self:ScenarioViolence(now)), 1
end

-- How violent its mode reckons the fight about it, from 0 to 1: none here.
function ENT:ScenarioViolence(now) return 0 end

-- Seconds until its next look: its slowest while its battery is exhausted.
function ENT:ScanInterval(now)
	if self:IsExhausted() then return Vision.SCAN_MAX end
	return Vision.ScanInterval(self:ScanFactors(now))
end

function ENT:IsDeaf() return false end
function ENT:GetHearingCoefficient() return self:IsDeaf() and 0 or 1 end

function ENT:GetRangeTo(target)
	if isentity(target) then target = target:GetPos() end
	return self:GetPos():Distance(target)
end

function ENT:SetNoTarget(none)
	if none then self:AddFlags(FL_NOTARGET) else self:RemoveFlags(FL_NOTARGET) end
end

-- A look around: the hostile entities (its relations' D_HT and D_FR) in its
-- field of view, near it, or noticed (Senses:Notices), its centre or its
-- eyes in a clear line, as TF2's vision tries more than one point of what
-- it looks at; vision's events raise the class's hooks.
function ENT:VisionUpdate(now)
	local senses = self.state.senses
	local eye, facing = self:GetEyePosition(), self:GetForward()
	local seen = {}
	local culls = senses:Culls()
	for _, other in ipairs(Combatants(now)) do
		if other ~= self and IsValid(other) and other:Health() > 0 and not other:IsFlagSet(FL_NOTARGET)
			and other:GetPos():DistToSqr(eye) <= SIGHT_RANGE * SIGHT_RANGE and Hostile(self:Disposition(other)) then
			local center = other:WorldSpaceCenter()
			local to = center - eye
			local distance = to:Length()
			local noticed = senses:Notices(other, now)
			if (distance <= NOTICE_NEAR or noticed or to:Dot(facing) >= FOV_COS * distance)
				-- what its PVS leaves out it cannot see: no trace for it (PERFORMANCE §2.2 #3), but
				-- for what it knows of, and on its full looks (Culls)
				and (not culls or noticed or self:TestPVS(other))
				and (Clear(eye, center, self, other) or Clear(eye, EyesOf(other), self, other)) then
				seen[other] = other:GetPos()
			end
		end
	end
	self:VisionTell(senses.sight:Update(now, seen, senses.better))
end

-- Vision's events as the class's hooks: sight, and the contact as its enemy.
function ENT:VisionTell(events)
	local senses = self.state.senses
	for _, event in ipairs(events) do
		-- a Lua look's event holds its enemy as `handle`, its CLuaNextBotVision's as `entity`
		local handle = event.entity or event.handle
		if event.kind == Vision.SIGHT then
			self:OnSpotted(handle)
		elseif event.kind == Vision.LOST_SIGHT then
			self:OnLost(handle)
		elseif event.kind == Vision.CONTACT then
			local old = self:GetEnemy()
			senses.enemy = handle
			-- a first enemy is new; another after it is a change (DrGBase's split)
			if old then self:OnEnemyChange(old, handle) else self:OnNewEnemy(handle) end
		elseif event.kind == Vision.CONTACT_LOST then
			senses.enemy = nil
			self:OnLastEnemy(handle)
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
	local senses = self.state.senses
	local now = CurTime()
	if not self:HasEnemy() then self:FaceTowards(sound.Pos) end
	if senses.native then
		-- known where it was heard, and noticed for its next looks wherever it stands
		senses.native:Hear(ent, sound.Pos)
		return
	end
	senses.noticed[ent] = now + HEARD_NOTICE
	-- known where it was heard, as TF2's OnSound adds a known entity
	self:VisionTell(senses.sight:Hear(now, ent, sound.Pos, senses.better))
end

return Senses
