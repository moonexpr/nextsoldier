-- What NextLegs does under its root (group_identity), as L4D2's survivors' legs:
-- an order's action (LegsMuster, LegsFallBack, LegsAssault), and under it the action its squad's mode says,
-- each moving its member about the squad's point and its place, never the point itself:
--   STATIONARY  LegsStationary  rests at a seat near its place, one no other member holds
--   ALERT       LegsPatrol      patrols spots round the squad's point on its own side
--   CAUTIOUS    LegsWander      wanders near its own place
--   PANIC       LegsEvacuate    runs out of the room by the way out furthest from the threat, to
--                               hide out of its sight where its room is known (else past the door)
--   CLOSE       LegsStayClose   keeps near its leader, running to it when too far
-- A member strayed far from its squad's point suspends what it does for LegsRegroup, running
-- back to its place. A full squad's leader calls the fall back once (FALL_BACK_LINE) and its
-- squad evacuates: its casualties heavy, or a danger near its squad's point, which it evacuates
-- away from. A danger near the member itself (LegsThreat) suspends its order's action, or its ease,
-- for LegsRetreat, L4D2's SurvivorLegsRetreat: it runs where the retreat search says (LegsWayFrom),
-- else straight away, until it is RETREAT_CLEAR ranges off, the threat is gone or out of its sight
-- RETREAT_UNSEEN; the threat moved RETREAT_MOVED, it plans again.
--
-- The family answers failure as L4D2's legs do: stuck, every legs action asks a fresh route
-- (LegsRepath) and stands; resumed, it asks one too, as L4D2 invalidates its path; ended, it lets the
-- body go (LegsRelease), so the main tree's orders move it again; a move's failure (OnMoveToFailure,
-- FAIL_*) makes a moving action give up what it cannot reach: a regroup is done, a member going in
-- goes to its place, a retreat tries straight away then gives up, an evacuation another way out, a
-- seat, a patrol's or a stay-close spot is drawn again, a stack is staged where it stands. A rest,
-- a patience or a pause is drawn about its constant (TIMER_SPREAD, from LegsDraw), so a squad never
-- moves in lockstep (L4D2's RandomFloat timers).
--
-- An assault comes first: under LegsAssault each member stages (LegsStage) at its place in the
-- stack around the entrance, out of the room's sight, and waits there ready; its leader signals
-- (SIGNAL_LINE) once all are staged, or STACK_PATIENCE after it is; then each goes in (LegsEnter),
-- running for its assault point, and holds it (LegsClear) until the room is clear (CLEAR_LINE),
-- then runs its squad's mode's action about its place in the room. With more than one entrance,
-- the member nearest the front is the decoy (LegsDecoy): hidden beside it until the rest are
-- staged, it shows itself there until it draws the enemy or DECOY_PATIENCE passes, then hides
-- again, and the rest go in by the sides and back only once it has. Falling back (half the squad
-- lost: its leader calls it, the first to see the leader lost taking the lead), every part of an
-- assault leaves off and evacuates. Staging round the room, a member hops from door to door: crouched
-- HOP_PAUSE on a doorway's near side, then across its sight at a run.
--
-- A member on orders is told them by LegsOrder(), senses its group by LegsSense() each
-- update, and heads where its action says by LegsHeadFor(spot, gait[, keepOut]) (keepOut: nav area ids
-- its way there keeps out of), its mode's gait held to its pace (nextsoldier.behavior.pace, chosen
-- from LegsPace(), its situation: the slower of the two wins, so a rest still rests and a run is
-- held to a walk where its pace says). Its place is
-- LegsPlace(), where it stands LegsAt(), its clock Now(), its draws LegsDraw() (0 to 1),
-- LegsAdmit(around) the map's word on a spot near around, as Places takes it,
-- LegsSeats(place, radius) the spots near its place it could rest at, LegsDanger(point) a
-- danger near point its squad should leave (nil for none), LegsThreat() the danger nearest the
-- member itself ({ at, range (to clear), visible }, or nil), LegsWayFrom(at, range) where the mesh
-- lets it retreat to from at within range (nextbot2.locomotion.retreat_search's; nil for nowhere),
-- LegsTeammates() its squad's other members near enough to matter ({ at, visible }s: where each
-- stands, and whether it has a clear line to it; a member covered by none within reach keeps
-- closer to its leader, one out of sight of all for GroupIdentity.WORRY_TIME regroups),
-- LegsRepath() its route asked afresh, LegsRelease() the body let go, LegsContact() whether it is
-- fighting an enemy now, and LegsSay(line) what it calls out. An order kind of the squad's
-- (nextsoldier.squad) runs the action it registered (nextsoldier.squad.orders).
local Action = nextbot2.behavior.action
local Move = nextbot2.locomotion.move
local GroupIdentity = nextsoldier.behavior.group_identity
local SquadOrders = nextsoldier.squad.orders
local Enum = core.enum
local Geometry = math.geometry
local Select = list.select
local pi, atan2 = math.pi, math.atan2
local ipairs, getmetatable, next, pairs = ipairs, getmetatable, next, pairs
local Registry = action_registry
-- read when asked: pace reads this module's gaits as it loads, after it
local function PaceRules () return nextsoldier.behavior.pace end
module ("nextsoldier.behavior.gib_behaviors")

local MODE = GroupIdentity.MODE

--- How a member heads for a spot, a `core.enum` from 0: `WALK`, `RUN`, or `REST`, to rest there.
---@type table
GAIT = Enum.New ("LegsGait", 0, { "WALK", "RUN", "REST" })

-- The war's own: a defender's rounds near its post, an attacker's wander in setup.
--- A patrol's spots lie within `PATROL_RADIUS` units of the squad's point, and it rests `PATROL_REST`
--- seconds at each, drawn about that time.
PATROL_RADIUS, PATROL_REST = 384, 6
--- A wanderer's spots lie within `WANDER_RADIUS` units of its place, and it rests `WANDER_REST`
--- seconds at each, drawn about that time.
WANDER_RADIUS, WANDER_REST = 300, 12
--- How far from the threat an evacuating member runs with no way out known (`EVACUATE_DISTANCE`), and
--- how far past a way out it runs, clear of the room (`EXIT_CLEARANCE`). In units.
EVACUATE_DISTANCE, EXIT_CLEARANCE = 768, 192
--- How far apart the members of an evacuated squad hide, in units.
HIDE_APART = 72
--- How far from its place a member looks for a seat, in units.
REST_RADIUS = 192
--- How far from its leader a member staying close lets itself be (`STAY_CLOSE_RANGE`), and how near
--- its leader it runs back to (`STAY_CLOSE_RADIUS`). In units.
STAY_CLOSE_RANGE, STAY_CLOSE_RADIUS = 256, 128
--- How far from its squad's point a member has strayed (`REGROUP_RANGE`), and how near its place it
--- has regrouped (`REGROUP_NEAR`). In units.
REGROUP_RANGE, REGROUP_NEAR = 1024, 96
--- The line a leader calls the fall back by.
FALL_BACK_LINE = "Fall back!"
--- An assault's staging: how near its place in the stack a member is staged (`STAGE_REACH`, in units),
--- how long a staged leader waits for the rest before it signals with those it has (`STACK_PATIENCE`,
--- in seconds), and how near its place in the room a member going in has arrived (`ENTER_REACH`, in
--- units).
STAGE_REACH, STACK_PATIENCE, ENTER_REACH = 24, 10, 48
--- The line a leader signals the assault by.
SIGNAL_LINE = "Move in!"
--- How long, in seconds, no member may have met the enemy for the room to be clear, once every member
--- holds its assault point. Its leader then calls it clear.
CLEAR_GRACE = 5
--- The line a leader calls the room clear by.
CLEAR_LINE = "Room clear!"
--- How long, in seconds, a decoy shows itself drawing no one before it takes the enemy as drawn, or
--- never there, and hides again.
DECOY_PATIENCE = 4
--- How long, in seconds, a member hopping from door to door on its way to its stack waits crouched on
--- the near side of a doorway before it runs across.
HOP_PAUSE = 1.5
-- How many spots a member draws before it keeps to its place.
local TRIES = 6
--- How far a rest, a patience or a pause is drawn about its constant: between (1 - `TIMER_SPREAD`)
--- and (1 + `TIMER_SPREAD`) times it, so a squad never moves in lockstep.
TIMER_SPREAD = 0.5
--- A retreat is done `RETREAT_CLEAR` ranges off the threat, or once the threat has been out of sight
--- `RETREAT_UNSEEN` seconds. It plans again from where it stands once the threat has moved
--- `RETREAT_MOVED` units, or once its spot is reached (within `RETREAT_REACH` units) with the danger
--- still near.
-- L4D2's SurvivorLegsRetreat, whose search is bounded by the range from the walker, so each plan
-- carries it a range further.
RETREAT_CLEAR, RETREAT_UNSEEN, RETREAT_MOVED, RETREAT_REACH = 1.5, 1, 50, 32
--- Why a move failed, as `OnMoveToFailure` is told: NextBot2's own (`nextbot2.locomotion.move`), after
--- NextBot's `MoveToFailureType`.
---@type number
FAIL_NO_PATH_EXISTS, FAIL_STUCK = Move.FAIL_NO_PATH_EXISTS, Move.FAIL_STUCK

-- seconds drawn about itself by TIMER_SPREAD.
local function DrawnTimer (me, seconds)
	return seconds * (1 - TIMER_SPREAD + 2 * TIMER_SPREAD * me:LegsDraw ())
end

--- The action every legs action derives from. Being held and let go by a main tree's action, being
--- stuck and a move's failure are the family's responders, which every legs action answers, as
--- `action_registry` refuses one that does not as it is made. Held, a legs action lets the body go
--- and waits (`LegsWait`); stuck, it asks its route afresh and stands; resumed, it asks its route
--- afresh; ended, it lets the body go. A file adding to the legs' state adds its own responders.
---@class nextsoldier.behavior.gib_behaviors.Legs
---@type nextsoldier.behavior.gib_behaviors.Legs
Legs = Action.Extend ("Legs")
if Registry then
	Registry.Responders ("Legs", { Action.LEGS_HOLD, Action.LEGS_RELEASE, "OnStuck", "OnMoveToFailure" })
end

-- Stuck, a legs action asks its route afresh and stands as it is (L4D2's ResolveStuckSituation and
-- TryToSustain); a move failed is carried on from, unless the action knows better (below).
function Legs:OnStuck (me)
	me:LegsRepath ()
	return self:TryToSustain (Action.RESULT_TRY, "Stuck: a fresh route")
end

function Legs:OnMoveToFailure ()
	return self:TryContinue ()
end

-- Resumed, it may have been moved far from where it was: its route asked afresh.
function Legs:OnResume (me)
	me:LegsRepath ()
	return self:Continue ()
end

-- Ended, the body is the main tree's again.
function Legs:OnEnd (me)
	me:LegsRelease ()
end

--- Stands its ground, issuing nothing, until every main tree's action holding the legs has let go
--- (`nextbot2.behavior.action.HoldsLegs`). Holders are counted rather than stacked: an event reaches
--- only the top of the legs' stack, so a second hold joins this wait. With no holders it is a plain
--- wait, a member with no group, which a hold suspends as it would any legs action.
---@class nextsoldier.behavior.gib_behaviors.LegsWait
---@type nextsoldier.behavior.gib_behaviors.LegsWait
LegsWait = Action.Extend ("LegsWait", "Legs")

function LegsWait:Update ()
	if self.holders and next (self.holders) == nil then return self:Done ("Released") end
	return self:Continue ()
end

function LegsWait:OnLegsHold (me, holder)
	if not self.holders then return Legs.OnLegsHold (self, me, holder) end
	self.holders [holder] = true
	return self:TryContinue ()
end

function LegsWait:OnLegsRelease (_, holder)
	if not self.holders then return self:TryContinue () end
	self.holders [holder] = nil
	if next (self.holders) == nil then return self:TryDone (Action.RESULT_IMPORTANT, "Released") end
	return self:TryContinue ()
end

-- Every other legs action, held: it lets the body go to the main tree's action holding it, and is
-- suspended for a wait, resumed where it was once released (its route asked afresh: OnResume).
function Legs:OnLegsHold (me, holder)
	me:LegsRelease ()
	return self:TrySuspendFor (LegsWait:New ({ holders = { [holder] = true } }), Action.RESULT_IMPORTANT, "Held")
end

-- Every other legs action, let go: nothing holds it (a hold suspends it for a wait, which hears
-- the release on top).
function Legs:OnLegsRelease ()
	return self:TryContinue ()
end

--- A member with no order. It waits for one, and retreats from a danger near it.
---@class nextsoldier.behavior.gib_behaviors.LegsAtEase
---@type nextsoldier.behavior.gib_behaviors.LegsAtEase
LegsAtEase = Action.Extend ("LegsAtEase", "Legs")
--- A muster order's action. It contains its squad's mode's action, and its leader calls the fall
--- back when the squad routs or a danger nears its point.
---@class nextsoldier.behavior.gib_behaviors.LegsMuster
---@type nextsoldier.behavior.gib_behaviors.LegsMuster
LegsMuster = Action.Extend ("LegsMuster", "Legs")
--- A fall back order's action. It contains its squad's mode's action, as `LegsMuster` does.
---@class nextsoldier.behavior.gib_behaviors.LegsFallBack
---@type nextsoldier.behavior.gib_behaviors.LegsFallBack
LegsFallBack = Action.Extend ("LegsFallBack", "Legs")
--- The stationary mode's action: the member rests at a seat near its place that no other member
--- holds, or at its place where its seat is out of reach.
---@class nextsoldier.behavior.gib_behaviors.LegsStationary
---@type nextsoldier.behavior.gib_behaviors.LegsStationary
LegsStationary = Action.Extend ("LegsStationary", "Legs")
--- The alert mode's action: the member patrols spots round the squad's point on its own side,
--- walking, and rests at each.
---@class nextsoldier.behavior.gib_behaviors.LegsPatrol
---@type nextsoldier.behavior.gib_behaviors.LegsPatrol
LegsPatrol = Action.Extend ("LegsPatrol", "Legs")
--- The cautious mode's action: the member wanders to spots near its own place, walking, and rests
--- at each.
---@class nextsoldier.behavior.gib_behaviors.LegsWander
---@type nextsoldier.behavior.gib_behaviors.LegsWander
LegsWander = Action.Extend ("LegsWander", "Legs")
--- The panic mode's action: the member runs out of the room by the way out furthest from the
--- threat, to hide out of its sight where its room is known, or else past the door. A way out
--- it cannot reach is given up for another.
---@class nextsoldier.behavior.gib_behaviors.LegsEvacuate
---@type nextsoldier.behavior.gib_behaviors.LegsEvacuate
LegsEvacuate = Action.Extend ("LegsEvacuate", "Legs")
--- The close mode's action: the member keeps near its leader, and runs to it when too far or
--- covered by no teammate it can see. The leader keeps to its place.
---@class nextsoldier.behavior.gib_behaviors.LegsStayClose
---@type nextsoldier.behavior.gib_behaviors.LegsStayClose
LegsStayClose = Action.Extend ("LegsStayClose", "Legs")
--- Runs a member strayed far from its squad's point, or out of sight of its squad, back to its
--- place. It is done near its place, as its squad evacuates, or where its place is out of reach.
---@class nextsoldier.behavior.gib_behaviors.LegsRegroup
---@type nextsoldier.behavior.gib_behaviors.LegsRegroup
LegsRegroup = Action.Extend ("LegsRegroup", "Legs")
--- An assault order's action. Its members stage around the entrance, out of the room's sight,
--- and go in on its leader's signal. The leader gives it once all are staged, or once it has been
--- staged itself for `STACK_PATIENCE`. Where the room has a decoy, the leader also waits until the
--- decoy has drawn the enemy. A leader whose squad is in the panic mode gives no signal.
---@class nextsoldier.behavior.gib_behaviors.LegsAssault
---@type nextsoldier.behavior.gib_behaviors.LegsAssault
LegsAssault = Action.Extend ("LegsAssault", "Legs")
--- Stages a member at its place in the stack, out of the room's sight, hopping from door to door
--- on the way, and waits there until the signal. A member with no place in the stack, or one out
--- of reach, is staged where it stands.
---@class nextsoldier.behavior.gib_behaviors.LegsStage
---@type nextsoldier.behavior.gib_behaviors.LegsStage
LegsStage = Action.Extend ("LegsStage", "Legs")
--- Runs a member going in to its assault point, then holds it (`LegsClear`). With no point, the
--- member goes straight to its place and its squad's mode's action.
---@class nextsoldier.behavior.gib_behaviors.LegsEnter
---@type nextsoldier.behavior.gib_behaviors.LegsEnter
LegsEnter = Action.Extend ("LegsEnter", "Legs")
--- Holds a member's assault point, telling of any enemy met, until every member holds its own and
--- none has met one for `CLEAR_GRACE`. The leader then calls the room clear, and each member goes
--- on to its squad's mode's action.
---@class nextsoldier.behavior.gib_behaviors.LegsClear
---@type nextsoldier.behavior.gib_behaviors.LegsClear
LegsClear = Action.Extend ("LegsClear", "Legs")
--- The decoy's part in an assault on a room with more than one entrance. Hidden beside the front
--- until the rest are staged, it shows itself there until it draws the enemy or `DECOY_PATIENCE`
--- passes, and then hides again until the room is clear.
---@class nextsoldier.behavior.gib_behaviors.LegsDecoy
---@type nextsoldier.behavior.gib_behaviors.LegsDecoy
LegsDecoy = Action.Extend ("LegsDecoy", "Legs")
--- Retreats a member from a danger near it, after L4D2's `SurvivorLegsRetreat`: it runs to where
--- the retreat search says (`LegsWayFrom`), or else straight away, until it is `RETREAT_CLEAR`
--- ranges off, the threat is gone, or the threat has been out of sight `RETREAT_UNSEEN`.
---@class nextsoldier.behavior.gib_behaviors.LegsRetreat
---@type nextsoldier.behavior.gib_behaviors.LegsRetreat
LegsRetreat = Action.Extend ("LegsRetreat", "Legs")

local ORDER_ACTIONS = { Muster = LegsMuster, FallBack = LegsFallBack, Assault = LegsAssault }

--- The action of each squad mode, by its `group_identity.MODE` number: `LegsStationary`, `LegsPatrol`,
--- `LegsWander`, `LegsEvacuate` and `LegsStayClose`.
---@type table
MODE_ACTIONS =
{
	[MODE.STATIONARY] = LegsStationary,
	[MODE.ALERT] = LegsPatrol,
	[MODE.CAUTIOUS] = LegsWander,
	[MODE.PANIC] = LegsEvacuate,
	[MODE.CLOSE] = LegsStayClose
}

-- What a member told order runs.
local function ActionFor (order)
	if not order then return LegsAtEase:New () end
	return (ORDER_ACTIONS [order.kind] or SquadOrders.Action (order.kind)):New ({ order = order })
end

--- A suspension for a retreat (`LegsRetreat`) where a danger is near the member, within the danger's
--- range (`LegsThreat`). An order's action, or a member at ease, asks it each update, as L4D2's
--- `StayClose` asks for its contained action.
---@param self table The action asking.
---@param me table The member.
---@return table|nil result The action's result suspending it for the retreat, or nil where no danger
--- is near.
function DangerRetreat (self, me)
	local threat = me:LegsThreat ()
	if not threat or Geometry.Distance2D (me:LegsAt (), threat.at) > threat.range then return nil end
	return self:SuspendFor (LegsRetreat:New (), "DangerRetreat from a danger")
end

local function Orders (self, me)
	me:LegsSense ()
	local order = me:LegsOrder ()
	if order ~= self.order then
		return self:ChangeTo (ActionFor (order), order and ("Told to " .. order.kind) or "Dissolved")
	end
	return DangerRetreat (self, me) or self:Continue ()
end

-- On orders, it hears whether they have changed; kept to them, its leader calls the fall back
-- when the squad routs.
local function OnOrders (self, me)
	local result = Orders (self, me)
	if result.type ~= Action.CONTINUE then return result end
	local order = self.order
	-- its leader lost, the first of the squad to see it takes the lead
	if order.leader == nil then order:Lead (me) end
	if order.leader ~= me then return result end
	local danger = not order.routed and me:LegsDanger (order.point)
	if (danger and order:Endanger (danger)) or order:Rout () then me:LegsSay (FALL_BACK_LINE) end
	return result
end

-- What it does on them, its squad's mode's.
local function ModeAction (self) return MODE_ACTIONS [self.order.mode]:New ({ order = self.order }) end

LegsAtEase.Update = Orders
LegsMuster.Update, LegsMuster.InitialContainedAction = OnOrders, ModeAction
LegsFallBack.Update, LegsFallBack.InitialContainedAction = OnOrders, ModeAction

-- An assault: its members stage around the entrance, out of the room's sight, then go in on its
-- leader's signal, given once all are staged, or STACK_PATIENCE after the leader is, and with a
-- decoy once it has drawn the enemy; never in the panic mode.
function LegsAssault:Update (me)
	local result = OnOrders (self, me)
	if result.type ~= Action.CONTINUE then return result end
	local order = self.order
	if order.leader ~= me or order:Signalled () or order.mode == MODE.PANIC then return result end
	local since = order:StagedAt (me)
	self.patience = self.patience or DrawnTimer (me, STACK_PATIENCE)
	local staged = order:AllStaged () or (since and me:Now () - since >= self.patience)
	-- with a decoy, the rest go in only once it has drawn the enemy
	if staged and (not order.decoy or order:Engaged ()) then
		order:Signal ()
		me:LegsSay (SIGNAL_LINE)
	end
	return result
end

-- The decoy's own part, or staging with the rest.
function LegsAssault:InitialContainedAction (me)
	local place = me and me:LegsPlace ()
	if place and self.order:DecoyOf (place) then return LegsDecoy:New ({ order = self.order }) end
	return LegsStage:New ({ order = self.order })
end

-- The ground a member staging or hiding keeps out of: the room's own (room.inside, area ids), so
-- a flank walks round it, not through; nil where the room gives none.
local function KeepOut (order) return order.room and order.room.inside end

-- Falling back, an assault leaves off whatever part it is at and evacuates.
local function Evacuating (self)
	if self.order.mode ~= MODE.PANIC then return nil end
	return self:ChangeTo (LegsEvacuate:New ({ order = self.order }), "Fall back")
end

-- The decoy: hidden beside the front, staged, until the rest are; then out to show itself in the
-- room's sight, until it draws the enemy (its contact) or DECOY_PATIENCE passes; then back to hide,
-- holding there as the rest's points are held, until the room is clear; then its squad's mode's.
function LegsDecoy:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	local fall = Evacuating (self)
	if fall then return fall end
	order:Decoy (me)
	local part, now, at = order:DecoyOf (me:LegsPlace ()), me:Now (), me:LegsAt ()
	if order.cleared then return self:ChangeTo (ModeAction (self), "Clear") end
	if me:LegsContact () then
		order:Engage ()
		order:Contact (now)
	end
	if not order:Engaged () then
		if order:StagedAt (me) and order:AllStaged () and part.show then
			if Geometry.Distance2D (at, part.show) <= STAGE_REACH then
				if not self.shownAt then self.shownAt, self.patience = now, DrawnTimer (me, DECOY_PATIENCE) end
				if now - self.shownAt >= self.patience then order:Engage () end
			end
			if not order:Engaged () then
				me:LegsHeadFor (part.show, GAIT.RUN, KeepOut (order))
				return self:Continue ()
			end
		elseif part.hide and Geometry.Distance2D (at, part.hide) > STAGE_REACH then
			me:LegsHeadFor (part.hide, GAIT.WALK, KeepOut (order))
			return self:Continue ()
		else
			order:Staged (me, now)
			me:LegsHeadFor (part.hide or at, GAIT.REST, KeepOut (order))
			return self:Continue ()
		end
	end
	local hide = part.hide or at
	if Geometry.Distance2D (at, hide) <= STAGE_REACH then
		order:Breached (me, now)
		if order:AllBreached () and now - order:QuietSince () >= CLEAR_GRACE then
			if order.leader == me and order:CallClear () then me:LegsSay (CLEAR_LINE) end
			return self:ChangeTo (ModeAction (self), "Clear")
		end
		me:LegsHeadFor (hide, GAIT.REST, KeepOut (order))
	else
		me:LegsHeadFor (hide, GAIT.RUN, KeepOut (order))
	end
	return self:Continue ()
end

-- Its hiding place out of reach, the decoy hides where it stands.
function LegsDecoy:OnMoveToFailure (me)
	local part = self.order:DecoyOf (me:LegsPlace ())
	if part then part.hide, part.show = me:LegsAt (), part.show and me:LegsAt () end
	return self:TryContinue ()
end

-- To its place in the stack, walking, and there staged, ready; with none, staged where it stands.
-- Signalled, it goes in.
function LegsStage:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	local fall = Evacuating (self)
	if fall then return fall end
	if order:Signalled () then return self:ChangeTo (LegsEnter:New ({ order = order }), "Signalled") end
	local place = me:LegsPlace ()
	local at = me:LegsAt ()
	local staging = place and not self.unreachable and order:StagingOf (place)
	if not staging then
		order:Staged (me, me:Now ())
		me:LegsHeadFor (at, GAIT.REST, KeepOut (order))
		return self:Continue ()
	end
	if Geometry.Distance2D (at, staging) <= STAGE_REACH then
		order:Staged (me, me:Now ())
		me:LegsHeadFor (staging, GAIT.REST, KeepOut (order))
		return self:Continue ()
	end
	-- on its way, door to door: crouched a while on a doorway's near side, then across at a run
	local hops, now = order:HopsOf (place), me:Now ()
	local hop = hops [self.hop or 1]
	if hop and Geometry.Distance2D (at, hop.point) <= STAGE_REACH then
		if hop.pause then
			if not self.pausedAt then self.pausedAt, self.pause = now, DrawnTimer (me, HOP_PAUSE) end
			if now - self.pausedAt < self.pause then
				me:LegsHeadFor (hop.point, GAIT.REST, KeepOut (order))
				return self:Continue ()
			end
		end
		self.hop, self.pausedAt = (self.hop or 1) + 1, nil
		hop = hops [self.hop]
	end
	if hop then
		me:LegsHeadFor (hop.point, hop.cross and GAIT.RUN or GAIT.WALK, KeepOut (order))
	else
		me:LegsHeadFor (staging, GAIT.WALK, KeepOut (order))
	end
	return self:Continue ()
end

-- Its stack out of reach, a member is staged where it stands.
function LegsStage:OnMoveToFailure ()
	self.unreachable = true
	return self:TryContinue ()
end

-- Into the room, running for its assault point, and there holding it until the room is clear;
-- with no point, straight for its place and its squad's mode's.
function LegsEnter:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	local fall = Evacuating (self)
	if fall then return fall end
	local place = me:LegsPlace ()
	local point = place and order:BreachOf (place)
	local goal = point or place
	if not goal or Geometry.Distance2D (me:LegsAt (), goal) <= ENTER_REACH then
		if not point then return self:ChangeTo (ModeAction (self), "In") end
		order:Breached (me, me:Now ())
		return self:ChangeTo (LegsClear:New ({ order = order, point = point }), "On its point")
	end
	me:LegsHeadFor (goal, GAIT.RUN)
	return self:Continue ()
end

-- Its point out of reach, a member going in, or holding, goes to its place and its squad's mode's.
local function ToItsPlace (self)
	return self:TryChangeTo (ModeAction (self), Action.RESULT_CRITICAL, "Its point unreachable")
end

LegsEnter.OnMoveToFailure, LegsClear.OnMoveToFailure = ToItsPlace, ToItsPlace

-- On its assault point, ready, telling of any enemy met, until every member holds its own and
-- none has met one for CLEAR_GRACE: then the leader calls the room clear, and each goes on to its
-- squad's mode's.
function LegsClear:Update (me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	local fall = Evacuating (self)
	if fall then return fall end
	local now = me:Now ()
	if me:LegsContact () then order:Contact (now) end
	if order:AllBreached () and now - order:QuietSince () >= CLEAR_GRACE then
		if order.leader == me and order:CallClear () then me:LegsSay (CLEAR_LINE) end
		return self:ChangeTo (ModeAction (self), "Clear")
	end
	me:LegsHeadFor (self.point, GAIT.REST)
	return self:Continue ()
end

-- A spot drawn around center, angle within half a turn of side (or any way, for none), radius
-- between least and most, its height z; nil if the map refuses TRIES of them.
local function Drawn (me, admit, center, z, side, least, most)
	for _ = 1, TRIES do
		local angle = side and side + (me:LegsDraw () - 0.5) * pi or me:LegsDraw () * 2 * pi
		local spot = Geometry.Polar (center, least + (most - least) * me:LegsDraw (), angle)
		local admitted = admit ({ x = spot.x, y = spot.y, z = z })
		if admitted then return admitted end
	end
	return nil
end

-- The side of point place stands on, an angle; nil on the point itself.
local function Side (point, place)
	if place.x == point.x and place.y == point.y then return nil end
	return atan2 (place.y - point.y, place.x - point.x)
end

-- The spot it keeps to rest seconds (drawn about rest), then draws again (draw() -> a spot, nil:
-- its place).
local function Kept (self, me, place, rest, draw)
	local now = me:Now ()
	if not self.spot or now >= self.spotUntil then
		self.spot, self.spotUntil = draw () or place, now + DrawnTimer (me, rest)
	end
	return self.spot
end

-- The slower of two gaits: REST, then WALK, then RUN.
local SLOWNESS = { [GAIT.REST] = 0, [GAIT.WALK] = 1, [GAIT.RUN] = 2 }

local function SlowerGait (a, b)
	return SLOWNESS [a] <= SLOWNESS [b] and a or b
end

-- Its mode's gait held to its pace (L4D2's GetPace): the slower wins.
local function PacedGait (me, gait)
	local Pace = PaceRules ()
	return SlowerGait (gait, Pace.GaitOf (Pace.Choose (me:LegsPace ())))
end

-- Whether any of teammates ({ at, visible }s) is in a clear line.
local function AnyVisible (teammates)
	for _, teammate in ipairs (teammates) do
		if teammate.visible then return true end
	end
	return false
end

-- Whether a member with teammates has had none in sight for GroupIdentity.WORRY_TIME (L4D2's
-- GetTimeSinceAnyFriendVisible): its last touch is kept on the action, and taken as now again
-- when it regroups, so it waits the worry time before it regroups once more.
local function LostTouch (self, me)
	local teammates, now = me:LegsTeammates (), me:Now ()
	if #teammates == 0 or self.touchAt == nil or AnyVisible (teammates) then
		self.touchAt = now
		return false
	end
	if not GroupIdentity.OutOfTouch (now - self.touchAt) then return false end
	self.touchAt = now
	return true
end

-- The modes' template: kept to its order and its squad's mode, a member strayed from the point
-- regroups (where its mode does), as does one that has lost sight of its squad (LostTouch), else
-- heads where its mode says (Head(me, place) -> spot, gait), at that gait or its pace's, the slower.
local function OnMode (self, me)
	local order = self.order
	if me:LegsOrder () ~= order then return self:Continue () end
	local class = MODE_ACTIONS [order.mode]
	if class ~= getmetatable (self) then
		return self:ChangeTo (class:New ({ order = order }), "Squad " .. MODE [order.mode])
	end
	local place = me:LegsPlace ()
	if not place then return self:Continue () end
	if self.regroups and Geometry.Distance2D (me:LegsAt (), order.point) > REGROUP_RANGE then
		return self:SuspendFor (LegsRegroup:New ({ order = order }), "Strayed")
	end
	if self.regroups and LostTouch (self, me) then
		return self:SuspendFor (LegsRegroup:New ({ order = order }), "Lost sight of the squad")
	end
	local spot, gait = self:Head (me, place)
	me:LegsHeadFor (spot, PacedGait (me, gait))
	return self:Continue ()
end

for _, class in ipairs ({ LegsStationary, LegsPatrol, LegsWander, LegsEvacuate, LegsStayClose }) do
	class.Update = OnMode
end
LegsStationary.regroups, LegsPatrol.regroups, LegsWander.regroups = true, true, true

-- A spot out of reach is given up: the next update draws another (Kept, StayClose's Head).
local function GiveUpSpot (self)
	self.spot = nil
	return self:TryContinue ()
end

for _, class in ipairs ({ LegsPatrol, LegsWander, LegsStayClose }) do class.OnMoveToFailure = GiveUpSpot end

-- Its seat out of reach, a member rests at its place.
function LegsStationary:OnMoveToFailure (me)
	self.seat = me:LegsPlace ()
	return self:TryContinue ()
end

function LegsStationary:Head (me, place)
	if not self.seat then
		self.seat = self.order:Seat (me, me:LegsSeats (place, REST_RADIUS), place) or place
	end
	return self.seat, GAIT.REST
end

function LegsPatrol:Head (me, place)
	local point = self.order.point
	return Kept (self, me, place, PATROL_REST, function ()
		return Drawn (me, me:LegsAdmit (point), point, place.z, Side (point, place), PATROL_RADIUS / 2, PATROL_RADIUS)
	end), GAIT.WALK
end

function LegsWander:Head (me, place)
	return Kept (self, me, place, WANDER_REST, function ()
		return Drawn (me, me:LegsAdmit (place), place, place.z, nil, 0, WANDER_RADIUS)
	end), GAIT.WALK
end

-- The way out from at furthest from the threat, beyond it the nearer, and past it, clear of the
-- room (EXIT_CLEARANCE out from the squad's point, where the map admits it), else the way out
-- itself, and that way out, leaving out the ways out found unreachable (failed); with none the map
-- admits, where the retreat search says (LegsWayFrom), else straight away from the threat, nearer
-- each try.
local function WayOut (me, order, at, admit, failed)
	local threat, exits = order.from or order.point, order.exits or {}
	local ranked = Select.Order (exits, function (a, b)
		return Geometry.Distance2D (threat, a) - Geometry.Distance2D (at, a)
			> Geometry.Distance2D (threat, b) - Geometry.Distance2D (at, b)
	end)
	for _, i in ipairs (ranked) do
		local exit = exits [i]
		local spot = not failed [exit] and admit (exit)
		if spot then
			local hideout = order:Hideout (me, exit, HIDE_APART, function (around) return me:LegsAdmit (around) end)
			if hideout then return hideout end
			local past = me:LegsAdmit (exit) (Geometry.Offset2D (exit, order.point, EXIT_CLEARANCE, 0))
			return past or spot, exit
		end
	end
	local way = me:LegsWayFrom (threat, EVACUATE_DISTANCE)
	if way then return way end
	for try = 0, TRIES - 1 do
		local spot = admit (Geometry.Offset2D (at, threat, EVACUATE_DISTANCE / 2 ^ try, 0))
		if spot then return spot end
	end
	return nil
end

function LegsEvacuate:Head (me, place)
	if not self.exit then
		local at = me:LegsAt ()
		self.failed = self.failed or {}
		self.exit, self.exitBy = WayOut (me, self.order, at, me:LegsAdmit (at), self.failed)
		self.exit = self.exit or place
	end
	return self.exit, GAIT.RUN
end

-- Its way out unreachable, a member takes another.
function LegsEvacuate:OnMoveToFailure ()
	self.failed = self.failed or {}
	if self.exitBy then self.failed [self.exitBy] = true end
	self.exit = nil
	return self:TryContinue ()
end

-- Near its leader, where it stands or the spot it last ran to; too far, a spot near the leader
-- on its own side, running. The leader, or a member of a squad with none, keeps to its place.
function LegsStayClose:Head (me, place)
	local leader = self.order.leader
	if not leader or leader == me then return place, GAIT.WALK end
	local near = leader:LegsAt ()
	local at = me:LegsAt ()
	-- near the leader yet covered by no teammate it can see: closer still (L4D2's coverage count)
	local teammates = me:LegsTeammates ()
	local uncovered = #teammates > 0 and GroupIdentity.Coverage (at, teammates) == 0
	if self.spot and not uncovered and Geometry.Distance2D (self.spot, near) <= STAY_CLOSE_RANGE then
		return self.spot, self.gait
	end
	if not uncovered and Geometry.Distance2D (at, near) <= STAY_CLOSE_RANGE then
		self.spot, self.gait = at, GAIT.WALK
	else
		self.spot = Drawn (me, me:LegsAdmit (near), near, near.z, Side (near, at), 0, STAY_CLOSE_RADIUS) or near
		self.gait = GAIT.RUN
	end
	return self.spot, self.gait
end

-- Back to its place, running, until it is near it; done at once when its squad evacuates.
function LegsRegroup:Update (me)
	local order = self.order
	local place = me:LegsPlace ()
	if me:LegsOrder () ~= order or order.mode == MODE.PANIC or not place then return self:Done ("Evacuating") end
	if Geometry.Distance2D (me:LegsAt (), place) <= REGROUP_NEAR then return self:Done ("Regrouped") end
	me:LegsHeadFor (place, GAIT.RUN)
	return self:Continue ()
end

-- Its place out of reach, a member gives up regrouping.
function LegsRegroup:OnMoveToFailure ()
	return self:TryDone (Action.RESULT_CRITICAL, "Unreachable")
end

-- Away from the danger near (L4D2's SurvivorLegsRetreat): to where the retreat search says, else
-- straight away by the threat's range, running; its spot kept until the threat moves RETREAT_MOVED
-- or the spot is reached, then planned again from there. Done RETREAT_CLEAR ranges off, the threat
-- gone, or unseen RETREAT_UNSEEN.
function LegsRetreat:Update (me)
	local threat = me:LegsThreat ()
	if not threat then return self:Done ("Threat is gone") end
	local at, now = me:LegsAt (), me:Now ()
	if Geometry.Distance2D (at, threat.at) > RETREAT_CLEAR * threat.range then
		return self:Done ("Retreated a safe distance")
	end
	if threat.visible then
		self.hiddenSince = nil
	else
		self.hiddenSince = self.hiddenSince or now
		if now - self.hiddenSince >= RETREAT_UNSEEN then return self:Done ("Retreated out of sight of threat") end
	end
	if self.spot and Geometry.Distance2D (at, self.spot) <= RETREAT_REACH then self.spot = nil end
	if not self.spot or Geometry.Distance2D (threat.at, self.from) > RETREAT_MOVED then
		self.from = { x = threat.at.x, y = threat.at.y, z = threat.at.z }
		self.spot = not self.straight and me:LegsWayFrom (threat.at, threat.range)
			or Geometry.Offset2D (at, threat.at, threat.range, 0)
	end
	me:LegsHeadFor (self.spot, GAIT.RUN)
	return self:Continue ()
end

-- Its way out unreachable, a retreat goes straight away from the threat; that unreachable too, it
-- gives up (its orders find it somewhere to be).
function LegsRetreat:OnMoveToFailure ()
	if self.straight then return self:TryDone (Action.RESULT_CRITICAL, "No way out") end
	self.straight, self.spot = true, nil
	return self:TryContinue ()
end
