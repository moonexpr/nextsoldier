-- HL2's city scanner (npc_cscanner) as the engine's own actions: nextbot_cscanner's behaviour.
--
--   NextBot2 > ScannerMonitor > ScannerPatrol
--   ScannerFollow, ScannerAttack or ScannerEvacuate, suspending the monitor and its patrol
--
-- The scanner's actions are a family (Scanner), whose responders (action_registry.Responders)
-- are three questions, which Scanner answers none of, so each of its actions answers all three
-- for itself:
--   ShouldEvacuate  hurt badly since it last evacuated: fly away from its enemy
--   ShouldAttack    an enemy: close in and flash it, to blind it
--   ShouldFollow    a player it inspects, near enough to keep: keep near them, photographing
-- Its monitor asks them of what it runs (the bot's intention, from the innermost action out:
-- its patrol answers) in that order of urgency and suspends for the first answered yes. That
-- action keeps on while its own answers call for it, changes to a more urgent one they call for,
-- and is done once they call for none: the patrol resumes.
--
-- What its actions ask of the scanner (PORT): Now(), Health(), MaxHealth(), Position(),
-- Target() and TargetPosition() (whom it inspects, or nil), Enemy() and EnemyPosition() (whom
-- it fights, or nil), HurtSince(t), PatrolSpot() (a spot to fly to, or nil), FlyTo(p) (at its
-- hover height over p), Hover() (hold where it is), Flash(who) (its camera's flash at them),
-- Ask(query) (its intention's answer). Positions are plain { x, y, z } tables.
--
-- The distances and times are this port's own, not read from HL2's npc_scanner.
local Action = nextsoldier.behavior.action
local Port = core.port
local Geometry = math.geometry
local ipairs = ipairs
local Registry = action_registry
module ("nextsoldier.behavior.cscanner")

PORT = Port.New ("city scanner",
	{
		"Now",
		"Health",
		"MaxHealth",
		"Position",
		"Target",
		"TargetPosition",
		"Enemy",
		"EnemyPosition",
		"HurtSince",
		"PatrolSpot",
		"FlyTo",
		"Hover",
		"Flash",
		"Ask"
	}
)

-- Patrolling: how near a spot it has arrived, and how long it rests there.
PATROL_REACH, PATROL_REST = 48, 3
-- Following: how far from whom it inspects it keeps, and how far off it lets them go.
FOLLOW_DISTANCE, FOLLOW_LOSE = 160, 1500
-- Photographing them: within what range, and how often.
PHOTO_RANGE, PHOTO_INTERVAL = 320, 4
-- Attacking: how near its enemy it flies, within what range it flashes them, and how often.
ATTACK_DISTANCE, FLASH_RANGE, FLASH_INTERVAL = 128, 256, 2.5
-- Evacuating: hurt within HURT_WINDOW and at most this share of its health, it flies this far
-- from its enemy and keeps away this long.
EVACUATE_HEALTH, HURT_WINDOW = 0.25, 3
EVACUATE_DISTANCE, EVACUATE_SECONDS = 768, 4

local YES, NO = Action.ANSWER_YES, Action.ANSWER_NO

local function Answer (yes) return yes and YES or NO end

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
-- What the answers read

-- Hurt badly: since it last evacuated, within HURT_WINDOW, and its health at most
-- EVACUATE_HEALTH of its most.
local function Endangered (state, me)
	local since = me:Now () - HURT_WINDOW
	if state.evacuatedAt and state.evacuatedAt > since then since = state.evacuatedAt end
	return me:HurtSince (since) and me:Health () <= me:MaxHealth () * EVACUATE_HEALTH
end

local function Hostile (me) return me:Enemy () ~= nil end

-- Someone to inspect, within FOLLOW_LOSE.
local function Inspecting (me)
	if me:Target () == nil then return false end
	return Geometry.Distance (me:Position (), me:TargetPosition ()) <= FOLLOW_LOSE
end

-- The answers an action gives as things are, and the ones Evacuate gives (fleeing, it attacks
-- and follows no one).
local function ShouldEvacuate (self, me) return Answer (Endangered (self.state, me)) end
local function ShouldAttack (_, me) return Answer (Hostile (me)) end
local function ShouldFollow (_, me) return Answer (Inspecting (me)) end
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

-- A flash at who, at most once an interval: when it is due (self [key]), it flashes and the
-- next is due an interval on.
function Scanner:FlashEvery (me, who, key, interval)
	local now = me:Now ()
	if self [key] and now < self [key] then return end
	me:Flash (who)
	self [key] = now + interval
end

-------------------------------------------------------------------------------
-- The monitor: what it runs answers, and it suspends for what they call for

function ScannerMonitor:Init ()
	-- what its actions share: when it last evacuated
	self.state = {}
end

function ScannerMonitor:InitialContainedAction () return ScannerPatrol:New ({ state = self.state }) end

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
-- Follow: keeps FOLLOW_DISTANCE from whom it inspects, photographing them in range

ScannerFollow.ShouldEvacuate = ShouldEvacuate
ScannerFollow.ShouldAttack = ShouldAttack
ScannerFollow.ShouldFollow = ShouldFollow

function ScannerFollow:Update (me)
	local carried = self:Carry (me)
	if carried then return carried end
	local at, them = me:Position (), me:TargetPosition ()
	me:FlyTo (Geometry.Toward (them, at, FOLLOW_DISTANCE))
	if Geometry.Distance (at, them) <= PHOTO_RANGE then self:FlashEvery (me, me:Target (), "photoAt", PHOTO_INTERVAL) end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Attack: closes to ATTACK_DISTANCE of its enemy, flashing them in range

ScannerAttack.ShouldEvacuate = ShouldEvacuate
ScannerAttack.ShouldAttack = ShouldAttack
ScannerAttack.ShouldFollow = ShouldFollow

function ScannerAttack:Update (me)
	local carried = self:Carry (me)
	if carried then return carried end
	local at, them = me:Position (), me:EnemyPosition ()
	me:FlyTo (Geometry.Toward (them, at, ATTACK_DISTANCE))
	if Geometry.Distance (at, them) <= FLASH_RANGE then self:FlashEvery (me, me:Enemy (), "flashAt", FLASH_INTERVAL) end
	return self:Continue ()
end

-------------------------------------------------------------------------------
-- Evacuate: EVACUATE_DISTANCE away from its enemy (hovering, with none to flee), for
-- EVACUATE_SECONDS; hurt only after it ends calls for it again.

function ScannerEvacuate:ShouldEvacuate (me) return Answer (me:Now () < self.untilAt) end
ScannerEvacuate.ShouldAttack = Never
ScannerEvacuate.ShouldFollow = Never

function ScannerEvacuate:OnStart (me)
	self.untilAt = me:Now () + EVACUATE_SECONDS
	local threat = me:EnemyPosition ()
	if threat then self.away = Geometry.Offset2D (me:Position (), threat, EVACUATE_DISTANCE, 0) end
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
