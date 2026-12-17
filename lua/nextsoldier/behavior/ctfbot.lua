-- TF2's flag carrier as the engine's own actions, from tf/bot/behavior:
--
--   CLuaBehaviour (a NextBot's; a NextSoldier has none) > TacticalMonitor (native)
--     > ScenarioMonitor (native) > FetchFlag
--                                > DeliverFlag, burying them while it has the flag
--
-- What they ask of the soldier: HasTheFlag(), IsFlagHome(), GetsFlagAsItSpawns(),
-- SecondsAlive(), PickUpFlag(), FlagToFetch() -> where it lies or nil,
-- FlagCaptureZone() -> where it is or nil, FollowPath(goal) and StopMoving() (the move it keeps,
-- the core contract's: nextbot2.contract), Now(), RoundMode();
-- and, of a soldier built to tend its team's buildings (InitialAction's tends: TF2's engineer
-- keeping its nest up), BuildingToTend() -> where the one needing it most stands or nil,
-- WithinWrenchReach(spot), SwingAt(spot). One built without it (MvM's bomb carrier, npc_ctfbot)
-- is never asked them, as TF2's bots run an engineer's actions only as engineers.
local Action = nextbot2.behavior.action
module ("nextsoldier.behavior.ctfbot")

-- CTFBotFetchFlag gives a robot the bomb only just as it spawns.
local JUST_SPAWNED = 1

TAUNT_SECONDS = 1.5

-- CTFBotTaunt, without its animation: stands for its time.
Taunt = Action.Extend ("Taunt")

function Taunt:OnStart (me)
	self.endsAt = me:Now () + TAUNT_SECONDS
	return self:Continue ()
end

function Taunt:Update (me)
	if me:Now () >= self.endsAt then return self:Done ("Taunt finished") end
	return self:Continue ()
end

Action.HoldsLegs (Taunt)

-- An action walking the body where it goes asks the move each update (the same goal asked again
-- is the move under way) and lets it go as it is buried or ends, so nothing it asked walks on.
local function LetGo (self, me)
	me:StopMoving ()
	return self:Continue ()
end

-- An engineer's upkeep (CTFBotEngineerBuild's, without building): to the building of its team
-- needing it most, swinging its wrench at it until all are whole.
TendBuildings = Action.Extend ("TendBuildings")

function TendBuildings:Update (me)
	local spot = me:BuildingToTend ()
	if not spot then return self:Done ("Nothing left to tend") end
	if me:WithinWrenchReach (spot) then
		me:StopMoving ()
		me:SwingAt (spot)
	else
		me:FollowPath (spot)
	end
	return self:Continue ()
end

TendBuildings.OnSuspend = LetGo
function TendBuildings:OnEnd (me) me:StopMoving () end

-- each walks the body where it goes: its legs wait meanwhile, as L4D2's for DispatchEnemy
Action.HoldsLegs (TendBuildings)

-- CTFBotDeliverFlag: runs it in.
DeliverFlag = Action.Extend ("DeliverFlag")

function DeliverFlag:Update (me)
	if not me:HasTheFlag () then return self:Done ("I'm no longer carrying the flag") end
	local zone = me:FlagCaptureZone ()
	if not zone then return self:Done ("No flag capture zone exists!") end
	me:FollowPath (zone)
	return self:Continue ()
end

function DeliverFlag:ShouldHurry () return Action.ANSWER_YES end
function DeliverFlag:ShouldRetreat () return Action.ANSWER_NO end
DeliverFlag.OnSuspend = LetGo
function DeliverFlag:OnEnd (me) me:StopMoving () end

Action.HoldsLegs (DeliverFlag)

-- CTFBotFetchFlag: MvM's bomb as it spawns, else the flag where it lies. Who has it
-- then is the scenario monitor's to see.
FetchFlag = Action.Extend ("FetchFlag")

function FetchFlag:Update (me)
	if me:HasTheFlag () then return self:Continue () end
	if me:IsFlagHome () and me:GetsFlagAsItSpawns () and me:SecondsAlive () < JUST_SPAWNED then
		me:PickUpFlag ()
		return self:Continue ()
	end
	local flag = me:FlagToFetch ()
	if flag then me:FollowPath (flag) else me:StopMoving () end
	return self:Continue ()
end

function FetchFlag:ShouldHurry () return Action.ANSWER_YES end
function FetchFlag:ShouldRetreat () return Action.ANSWER_NO end
FetchFlag.OnSuspend = LetGo
function FetchFlag:OnEnd (me) me:StopMoving () end

Action.HoldsLegs (FetchFlag)

-- What a scenario's monitor may name.
local BEHAVIORS =
{
	FetchFlag = function () return FetchFlag:New () end
}

-- The scenarios this soldier plays, chosen by its own plain chooser (the native
-- ScenarioMonitor's choose and monitors; no wartactics at NextSoldier's level): the flag in MvM
-- and CTF, and elsewhere nothing.
MONITORS = { "FetchFlag" }
local FLAG_MODES = { mvm = 1, ctf = 1 }

-- The place it plays in its round's mode (MONITORS'), or nil for nothing.
function Choose (me) return FLAG_MODES [me:RoundMode ()] end

-- With the flag, its delivery buries what it runs.
local DELIVER =
{
	when = function (me) return me:HasTheFlag () end,
	action = function () return DeliverFlag:New () end,
	reason = "I've picked up the flag! Running it in..."
}

-- A building of its team needing it, but for the flag, buries what it runs under its tending.
local TEND =
{
	when = function (me) return not me:HasTheFlag () and me:BuildingToTend () ~= nil end,
	action = function () return TendBuildings:New () end,
	reason = "A building needs tending"
}

-- The tree it runs, the native monitors over the scenario it chooses: kinds is the soldier's
-- binary's table (nextsoldier.engine), whose TacticalMonitor and ScenarioMonitor make them;
-- options.tends, for a soldier that keeps its team's buildings up (a bot player with a wrench).
function InitialAction (kinds, options)
	local interrupts = { DELIVER }
	if options and options.tends then interrupts [#interrupts + 1] = TEND end
	return kinds.TacticalMonitor (
		{
			scenario = kinds.ScenarioMonitor (
				{
					choose = Choose,
					monitors = MONITORS,
					behaviors = BEHAVIORS,
					interrupts = interrupts
				}
			),
			never_retreats = true,
			commands =
			{
				taunt = function () return Taunt:New () end
			}
		}
	)
end
