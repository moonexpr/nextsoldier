-- HL2's city scanner (npc_cscanner) as the engine's own actions: nextbot_cscanner's behaviour,
-- from source-sdk-2013's hl2/npc_scanner.cpp and npc_basescanner.cpp.
--
--   NextBot2 > ScannerMonitor > ScannerPatrol
--   ScannerFollow, ScannerAttack or ScannerEvacuate, suspending the monitor and its patrol
--
-- The scanner's actions are a family (Scanner), whose responders (action_registry.Responders)
-- are three questions, which Scanner answers none of, so each of its actions answers all three
-- for itself. Its monitor asks them of what it runs (the NPC's intention, from the innermost
-- action out: its patrol answers) in CNPC_CScanner::SelectSchedule's order and suspends for the
-- first answered yes. That action keeps on while its own answers call for it, changes to a more
-- urgent one they call for, and is done once they call for none: the patrol resumes.
--   ShouldEvacuate  SCHED_TAKE_COVER_FROM_ORIGIN: hurt within HURT_WINDOW (since it last took
--                   cover), alert with no enemy, below EVACUATE_HEALTH of its health. Fighting,
--                   HL2's scanner never takes cover
--   ShouldAttack    an enemy: SCHED_SCANNER_ATTACK_HOVER, ATTACK_DISTANCE off (SUIT_SHARE of it from
--                   a player in the suit) and ATTACK_HEIGHT over it (MoveToAttack's
--                   IdealGoalForMovement), and its blinding flash (SCHED_CSCANNER_ATTACK_FLASH:
--                   PRE_FLASH of red first) within ATTACK_RANGE, facing it (ATTACK_FACING),
--                   ATTACK_MIN_DELAY to ATTACK_MAX_DELAY apart
--   ShouldFollow    someone to inspect (SCHED_CSCANNER_PHOTOGRAPH_HOVER, _PHOTOGRAPH), kept from
--                   when it looks until its inspection ends (SetInspectTargetToEnt): held
--                   FOLLOW_DISTANCE off and FOLLOW_HEIGHT over their eyes, photographed between
--                   PHOTO_NEAR and PHOTO_FAR once under PHOTO_SPEED, facing them within
--                   PHOTO_FACING with nothing between (COND_CSCANNER_CAN_PHOTOGRAPH), for
--                   INSPECT_LENGTH from its photograph; then no one for INSPECT_DELAY, as just made
--
-- Left out: its spotlight, the physcannon, squads, inspecting hints and sounds, the coin flip
-- between flashing and chasing, its enemy taking the place of whom it inspects, the dive bomb as
-- it dies, and its NPC state: HL2's scanner flinches at a hurt while idle and takes cover only
-- once alert; here any hurt with no enemy finds it alert.
--
-- What its actions ask of the scanner (PORT): Now(), Random() (a draw from 0 to 1), Health(),
-- MaxHealth(), Position(), Speed(), YawTo(p) (degrees its facing is off the way to p, across the
-- ground), Target() and TargetPosition() (whom it inspects, or nil), Inspect() (looks for someone
-- to inspect and keeps them: CNPC_CScanner::BestInspectTarget, or nil), Release() (lets them go),
-- CanSeeEntity(who) (nothing between), Enemy() and EnemyPosition() (whom it fights, or nil),
-- EnemyInSuit(), HurtSince(t), HurtFrom() (where its last hurt came from, or nil), PatrolSpot()
-- (a spot to fly to, or nil), FlyTo(p) (at p, at least its hover height over the floor), Hover()
-- (hold where it is), Photograph(who), PreFlash(who) (its attack's red warning), Flash(who) (its
-- attack's flash), Ask(query) (its intention's answer). Positions are plain { x, y, z } tables.
local Action = nextbot2.behavior.action
local Port = core.port
local Geometry = math.geometry
local ipairs = ipairs
local math = math
local Registry = action_registry

-- nextbot_cscanner's init.lua includes this file once and keeps what it returns.
local _M = {}
setfenv (1, _M)

PORT = Port.New ("city scanner",
	{
		"Now",
		"Random",
		"Health",
		"MaxHealth",
		"Position",
		"Speed",
		"YawTo",
		"Target",
		"TargetPosition",
		"Inspect",
		"Release",
		"CanSeeEntity",
		"Enemy",
		"EnemyPosition",
		"EnemyInSuit",
		"HurtSince",
		"HurtFrom",
		"PatrolSpot",
		"FlyTo",
		"Hover",
		"Photograph",
		"PreFlash",
		"Flash",
		"Ask"
	}
)

-- Patrolling (this port's own: HL2 flies its patrol by nodes): how near a spot it has arrived, and
-- how long it rests there.
PATROL_REACH, PATROL_REST = 48, 3
-- Inspecting: how far off it holds (between SCANNER_PHOTO_NEAR_DIST and _FAR_DIST) and how far over
-- their eyes (MoveToPhotograph's).
FOLLOW_DISTANCE, FOLLOW_HEIGHT = 96, 32
-- Its photographs (COND_CSCANNER_CAN_PHOTOGRAPH): 2D, strictly between these; under this speed;
-- its yaw within this many degrees of the way to them (HL2's UTIL_AngleDiff, taken whole: as
-- written, any yaw short of theirs passed); its flash on this long, then a wait drawn from these.
PHOTO_NEAR, PHOTO_FAR = 64, 128
PHOTO_SPEED, PHOTO_FACING = 64, 4
PHOTO_FLASH = 0.1
PHOTO_MIN_DELAY, PHOTO_MAX_DELAY = 5, 10
-- How long an inspection lasts from when it arrives, and how long before it inspects again
-- (SCANNER_CIT_INSPECT_LENGTH, _DELAY).
INSPECT_LENGTH, INSPECT_DELAY = 5, 10
-- Attacking: how far off it holds (between SCANNER_ATTACK_NEAR_DIST and _FAR_DIST), and the share of
-- it from a player in the suit (GetGoalDistance), how far over its enemy's feet (MoveToAttack's:
-- SCANNER_ATTACK_NEAR_DIST), within what 2D range it flashes (SCANNER_ATTACK_RANGE), facing it how
-- squarely (MeleeAttack1Conditions' dot, across the ground), how long its red warning shows first
-- (TASK_CSCANNER_ATTACK_PRE_FLASH), and a wait between flashes drawn from these.
ATTACK_DISTANCE, ATTACK_HEIGHT, ATTACK_RANGE = 225, 150, 350
SUIT_SHARE, ATTACK_FACING, PRE_FLASH = 0.5, 0.7, 1
ATTACK_MIN_DELAY, ATTACK_MAX_DELAY = 8, 12
-- Taking cover: below this share of its health (3 * sk_scanner_health / 4), hurt within this
-- window (SCANNER_EVADE_TIME); how far from the hurt it flies, and how long it keeps away (this
-- port's own: HL2 takes cover at a node).
EVACUATE_HEALTH, HURT_WINDOW = 0.75, 1
EVACUATE_DISTANCE, EVACUATE_SECONDS = 768, 4

local YES, NO = Action.ANSWER_YES, Action.ANSWER_NO

local function Answer (yes) return yes and YES or NO end

-- A wait drawn between low and high.
local function Wait (me, low, high) return low + me:Random () * (high - low) end

-- Where it holds off them (IdealGoalForMovement): range back from them across the ground, toward
-- where it is (at them, where it is right over them), height over them; its flyer lifts it off the
-- floor.
local function Ideal (them, at, range, height)
	local p = Geometry.Offset2D (them, at, -range, 0)
	p.z = p.z + height
	return p
end

-- The family: its responders, and what its actions share. A file adding to a scanner's state
-- adds its own question (Registry.Responders ("Scanner", { ... })), which every action answers.
Scanner = Action.Extend ("Scanner")
RESPONDERS = { "ShouldFollow", "ShouldEvacuate", "ShouldAttack" }
if Registry then Registry.Responders ("Scanner", RESPONDERS) end

ScannerMonitor = Action.Extend ("ScannerMonitor")
ScannerPatrol = Action.Extend ("ScannerPatrol", "Scanner")
ScannerFollow = Action.Extend ("ScannerFollow", "Scanner")
ScannerAttack = Action.Extend ("ScannerAttack", "Scanner")
ScannerEvacuate = Action.Extend ("ScannerEvacuate", "Scanner")

-- Most urgent first: the question, and the action a yes calls for.
local CALLS =
{
	{ "ShouldEvacuate", ScannerEvacuate },
	{ "ShouldAttack", ScannerAttack },
	{ "ShouldFollow", ScannerFollow }
}

-- The action the answers call for (ask(query) -> an answer), or nil for none.
local function Called (ask)
	for _, call in ipairs (CALLS) do
		if ask (call [1]) == YES then return call [2] end
	end
	return nil
end

-------------------------------------------------------------------------------
-- What the answers read; state is what the scanner's actions share: when it last took cover
-- (evacuatedAt), when it may look for someone to inspect again (inspectAgainAt), when it may flash
-- again (attackAt)

local function Hostile (me) return me:Enemy () ~= nil end

-- Hurt within HURT_WINDOW since it last took cover, with no enemy, below EVACUATE_HEALTH.
local function Endangered (state, me)
	if Hostile (me) then return false end
	local since = me:Now () - HURT_WINDOW
	if state.evacuatedAt and state.evacuatedAt > since then since = state.evacuatedAt end
	return me:HurtSince (since) and me:Health () < me:MaxHealth () * EVACUATE_HEALTH
end

-- Someone it inspects, or found once its delay since the last inspection is over
-- (CNPC_CScanner::GatherConditions' m_fCheckCitizenTime).
local function Inspecting (state, me)
	if me:Target () ~= nil then return true end
	if state.inspectAgainAt and me:Now () < state.inspectAgainAt then return false end
	return me:Inspect () ~= nil
end

-- The answers an action gives as things are.
local function ShouldEvacuate (self, me) return Answer (Endangered (self.state, me)) end
local function ShouldAttack (_, me) return Answer (Hostile (me)) end
local function ShouldFollow (self, me) return Answer (Inspecting (self.state, me)) end
local function Never () return NO end

-------------------------------------------------------------------------------
-- The family's own

-- An action called for: keeps on while its own answers call for it (nil), changes to a more
-- urgent one they call for, and is done once they call for none.
function Scanner:Carry (me)
	local called = Called (function (query) return self [query] (self, me) end)
	if called == nil then return self:Done ("Nothing calls for " .. self.name) end
	if called.name ~= self.name then return self:ChangeTo (called:New ({ state = self.state }), called.name) end
	return nil
end

-------------------------------------------------------------------------------
-- The monitor: what it runs answers, and it suspends for what they call for

function ScannerMonitor:Init ()
	self.state = {}
end

function ScannerMonitor:InitialContainedAction () return ScannerPatrol:New ({ state = self.state }) end

-- Just made, it looks for no one to inspect for INSPECT_DELAY (CNPC_CScanner::Spawn).
function ScannerMonitor:OnStart (me)
	self.state.inspectAgainAt = me:Now () + INSPECT_DELAY
	return self:Continue ()
end

function ScannerMonitor:Update (me)
	local called = Called (function (query) return me:Ask (query) end)
	if called then return self:SuspendFor (called:New ({ state = self.state }), called.name) end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Patrol: spot to spot, resting at each; hovering where it is when it has none

ScannerPatrol.ShouldEvacuate = ShouldEvacuate
ScannerPatrol.ShouldAttack = ShouldAttack
ScannerPatrol.ShouldFollow = ShouldFollow

function ScannerPatrol:Update (me)
	if self.spot == nil then self.spot = me:PatrolSpot () end
	if self.spot == nil then
		me:Hover ()
		return self:Continue ()
	end
	if Geometry.Distance2D (me:Position (), self.spot) > PATROL_REACH then
		me:FlyTo (self.spot)
		return self:Continue ()
	end
	local now = me:Now ()
	self.restUntil = self.restUntil or now + PATROL_REST
	-- rested: its next update draws the next spot
	if now >= self.restUntil then self.spot, self.restUntil = nil, nil end
	me:Hover ()
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Follow: inspects whom it keeps, held FOLLOW_DISTANCE off and FOLLOW_HEIGHT over their eyes,
-- photographing them once it can; its inspection counts from its photograph
-- (CNPC_CScanner::GatherConditions refreshes m_fInspectEndTime while MovingToInspectTarget: in
-- photograph mode, its photograph not yet taken)

-- Its inspection over, it is not called for, whatever else holds.
function ScannerFollow:ShouldFollow (me)
	if self.inspectEnd and me:Now () > self.inspectEnd then return NO end
	return ShouldFollow (self, me)
end

ScannerFollow.ShouldEvacuate = ShouldEvacuate
ScannerFollow.ShouldAttack = ShouldAttack

-- COND_CSCANNER_CAN_PHOTOGRAPH: 2D, strictly between PHOTO_NEAR and PHOTO_FAR of them, under
-- PHOTO_SPEED, facing them within PHOTO_FACING, nothing between.
local function CanPhotograph (me, at, them)
	local distance = Geometry.Distance2D (at, them)
	if distance <= PHOTO_NEAR or distance >= PHOTO_FAR then return false end
	if me:Speed () >= PHOTO_SPEED or me:YawTo (them) >= PHOTO_FACING then return false end
	return me:CanSeeEntity (me:Target ())
end

function ScannerFollow:Update (me)
	local now = me:Now ()
	-- on its way to them, its inspection starts afresh until its photograph; then it may be over
	if not self.photographed then self.inspectEnd = now + INSPECT_LENGTH end
	if now > self.inspectEnd then
		me:Release ()
		self.state.inspectAgainAt = now + INSPECT_DELAY
		return self:Done ("Inspected")
	end
	local carried = self:Carry (me)
	if carried then return carried end
	local at, them = me:Position (), me:TargetPosition ()
	me:FlyTo (Ideal (them, at, FOLLOW_DISTANCE, FOLLOW_HEIGHT))
	if (self.photoAt == nil or now >= self.photoAt) and CanPhotograph (me, at, them) then
		me:Photograph (me:Target ())
		self.photographed = true
		self.photoAt = now + PHOTO_FLASH + Wait (me, PHOTO_MIN_DELAY, PHOTO_MAX_DELAY)
	end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Attack: holds ATTACK_DISTANCE off its enemy and ATTACK_HEIGHT over its feet, and flashes it
-- within ATTACK_RANGE, facing it, once its wait since the last flash is over (the scanner's, kept
-- across its attacks: m_flNextAttack): PRE_FLASH of red, then the flash, which goes off whatever
-- else but its enemy lost (SCHED_CSCANNER_ATTACK_FLASH's interrupts)

ScannerAttack.ShouldEvacuate = ShouldEvacuate
ScannerAttack.ShouldAttack = ShouldAttack
ScannerAttack.ShouldFollow = ShouldFollow

-- COND_CAN_MELEE_ATTACK1 (MeleeAttack1Conditions): its wait over, within ATTACK_RANGE across the
-- ground, facing it at ATTACK_FACING or squarer.
local function CanFlash (state, me, at, them)
	if state.attackAt and me:Now () < state.attackAt then return false end
	if Geometry.Distance2D (at, them) > ATTACK_RANGE then return false end
	return math.cos (math.rad (me:YawTo (them))) >= ATTACK_FACING
end

function ScannerAttack:Update (me)
	local carried = self:Carry (me)
	if carried then return carried end
	local at, them, now = me:Position (), me:EnemyPosition (), me:Now ()
	local distance = ATTACK_DISTANCE
	if me:EnemyInSuit () then distance = distance * SUIT_SHARE end
	me:FlyTo (Ideal (them, at, distance, ATTACK_HEIGHT))
	local state = self.state
	if self.flashAt then
		if now >= self.flashAt then
			me:Flash (me:Enemy ())
			state.attackAt = now + Wait (me, ATTACK_MIN_DELAY, ATTACK_MAX_DELAY)
			self.flashAt = nil
		end
	elseif CanFlash (state, me, at, them) then
		me:PreFlash (me:Enemy ())
		self.flashAt = now + PRE_FLASH
	end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Evacuate: EVACUATE_DISTANCE away from where its hurt came from (hovering, with none known), for
-- EVACUATE_SECONDS; only a hurt after it ends calls for it again.

function ScannerEvacuate:ShouldEvacuate (me) return Answer (me:Now () < self.untilAt) end
ScannerEvacuate.ShouldAttack = Never
ScannerEvacuate.ShouldFollow = Never

function ScannerEvacuate:OnStart (me)
	self.untilAt = me:Now () + EVACUATE_SECONDS
	local from = me:HurtFrom ()
	if from then self.away = Geometry.Offset2D (me:Position (), from, EVACUATE_DISTANCE, 0) end
	return self:Continue ()
end

function ScannerEvacuate:Update (me)
	local carried = self:Carry (me)
	if carried then return carried end
	if self.away then me:FlyTo (self.away) else me:Hover () end
	return self:Continue ()
end

function ScannerEvacuate:OnEnd (me)
	self.state.evacuatedAt = me:Now ()
end

return _M
