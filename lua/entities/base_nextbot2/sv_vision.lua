-- Vision (IVision) and attention. self.vision is the bot's CLuaNextBotVision, in Rust
-- (engine.NextBotVision: nextsoldier's native/src/nextbot/vision.rs): it looks, remembers,
-- ranks and tells; this file is what that vision asks of a bot and its class, and the class's
-- hooks it tells in turn. Its attention, what its head looks at, is its body's (self.body).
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
-- arguments: NativeWorld (GMod's own Lua functions for the traces, the PVS and an entity's
-- places) and NativeOpinion (who it is hostile to, which threat is the worse, how urgent its
-- looks are).
--
-- Attention takes requests to look at an entity or a place, each with a priority and a
-- lifetime, and holds its focus for that lifetime unless something more pressing asks; the
-- clients turn the head to that focus. What asks, and how pressing each is, is its attention
-- strategy, which a class swaps for its own (AttentionStrategy):
--   interval          seconds between its looks round
--   urgent            the priority from which its head snaps to its focus
--   requests[kind]    { priority, seconds } of the base's own requests, by
--                     kind: "path" (the way ahead of a new path), "hurt"
--                     (whoever hurt it); a kind it lacks is not looked at
--   :Notice(bot, now) at each look, attends (Attend, AttendTo) to whatever
--                     else wants its eyes

local Gaze = nextsoldier.body.gaze
local Intention = nextsoldier.behavior.intention
local ANSWER_YES = nextsoldier.behavior.action.ANSWER_YES
local Host = nextsoldier.host

-- The events its vision tells, by kind (the binary's names for them).
local SIGHT, LOST_SIGHT, CONTACT, CONTACT_LOST = "OnSight", "OnLostSight", "OnContact", "OnContactLost"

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
-- ENT.CullByPVS false, and not at all while nextbot2_vision_pvs is 0.
local PVS_CULL = CreateConVar("nextbot2_vision_pvs", "1", FCVAR_ARCHIVE,
	"Whether NextBot2 bots skip tracing for what their PVS leaves out (0: trace for all)", 0, 1)
-- Periodic steps are phased by entity index over this many parts of their interval, so bots
-- made together (a respawn wave) do not all look on one tick (PERFORMANCE §2.2 #1).
local PHASES = 8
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

-- Another's eyes: a soldier's own, else its EyePos.
local function EyesOf(other)
	if other.GetEyePosition then return other:GetEyePosition() end
	return other:EyePos()
end

local function Hostile(disposition) return disposition == D_HT or disposition == D_FR end

-------------------------------------------------------------------------------
-- What its vision asks of the world and of a class (engine.NextBotVision's host)

local NativeWorld = {}

-- A dead bot looks at nothing: what the engine's own updates would still make it look for.
function NativeWorld.Combatants(_, bot)
	if not bot:IsAlive() then return {} end
	return Combatants(CurTime())
end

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

-- Its looks' urgency (ScanFactors: its hurry, its mode's violence and its adherence), and
-- whether its battery leaves it the means to look often.
function NativeOpinion.Urgency(_, bot, now)
	local hurry, violence, adherence = bot:ScanFactors(now)
	return { hurry = hurry, violence = violence, adherence = adherence, exhausted = bot:IsExhausted() }
end

-- A look costs its battery by how fast it looks: a whole ScanCost at the shortest interval
-- (`quickness` 1), less the longer it waits, by ScanCurve.
function NativeOpinion.Looked(_, bot, interval, quickness)
	local curve = bot.BatteryDefaults.ScanCurve or 1
	bot:SpendBattery("ScanCost", quickness ^ curve)
end

-- Its vision as CLuaNextBotVision, which it needs: an error where the binary has none or
-- refuses it.
function ENT:SetupVision()
	local engine = nextsoldier.engine
	if not (engine and engine.NextBotVision) then
		error("nextsoldier.engine has no NextBotVision" .. (engine and engine.refused and ": " .. engine.refused or ""), 0)
	end
	self.vision = engine.NextBotVision(self, {
		world = NativeWorld,
		opinion = NativeOpinion,
		cullByPVS = self.CullByPVS,
		track = Host.current:Marksmanship().track,
	})
end

-------------------------------------------------------------------------------
-- Attention: what its head looks at, kept by its body (self.body)

local Attending = {}
Attending.__index = Attending

-- The first time a periodic step of `interval` seconds runs for `bot`: now, phased by its
-- entity index.
local function Phased(bot, interval)
	return CurTime() + interval * (bot:EntIndex() % PHASES) / PHASES
end

function Attending.New(bot)
	local strategy = bot:AttentionStrategy()
	return setmetatable({
		bot = bot,
		-- what asks, and how pressing each is
		strategy = strategy,
		-- the priority each request was asked at, by key
		priorities = {},
		-- the next look round (Update)
		nextFocus = Phased(bot, strategy.interval),
		-- the enemy its class was told of last (VisionTell)
		enemy = nil,
	}, Attending)
end

-- Each tick, a look round at its strategy's interval: whatever wants its
-- eyes noticed, then its focus told to the clients (the networked look);
-- an entity removed is forgotten at once.
function Attending:Update(now)
	if now < self.nextFocus then return end
	local bot, strategy = self.bot, self.strategy
	self.nextFocus = now + strategy.interval
	strategy:Notice(bot, now)
	local body = bot.body
	local key, point = body:Focus()
	while key and key ~= PLACE and not IsValid(Entity(key)) do
		body:Forget(key)
		key, point = body:Focus()
	end
	local net = bot.state.net
	net.looking = key ~= nil
	net.look = key and key ~= PLACE and Entity(key) or NULL
	net.urgent = key ~= nil and self.priorities[key] ~= nil and self.priorities[key] >= strategy.urgent
	if key then net.lookAt = point end
end

-- Asks its head to look at pos, kept under key, at priority, for at least
-- seconds from now.
function Attending:Track(key, pos, priority, seconds)
	self.bot.body:Attend(key, pos, priority, seconds)
	self.priorities[key] = priority
end

-------------------------------------------------------------------------------
-- The ENT's vision (TF2's IVision, as NextBot's)

-- Its attention strategy (see the top of this file): the base's, unless the
-- class has its own.
function ENT:AttentionStrategy() return DefaultAttention end

-- Asks its head to look at ent's eyes, at priority, for at least seconds.
function ENT:Attend(ent, priority, seconds)
	self.state.attention:Track(ent:EntIndex(), ent:EyePos(), priority, seconds)
end

-- Asks its head to look at a place, at priority, for at least seconds.
function ENT:AttendTo(pos, priority, seconds)
	self.state.attention:Track(PLACE, pos, priority, seconds)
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

-- Its focus told again at the next tick, not its next look round: something
-- pressing just asked.
function ENT:Refocus() self.state.attention.nextFocus = 0 end

-- The enemy it settled on (its vision's contact), while it is there.
function ENT:GetEnemy()
	local enemy = self.vision:Enemy()
	return IsValid(enemy) and enemy or nil
end

function ENT:HasEnemy() return self:GetEnemy() ~= nil end

-- How it regards another, and how pressing that is: what its looks and its hearing
-- go by, only the hostile (D_HT, D_FR) seen or heard. Neutral to everyone here; a
-- class with relations says otherwise (base_nextsoldier's factions).
function ENT:Disposition(other) return D_NU, 0 end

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

-- Vision's events as the class's hooks: sight, and the contact as its enemy.
function ENT:VisionTell(events)
	local attention = self.state.attention
	for _, event in ipairs(events) do
		local entity = event.entity
		if event.kind == SIGHT then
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

return Attending
