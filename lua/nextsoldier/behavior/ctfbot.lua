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
-- is never asked them, as in TF2, where an engineer's actions run only for engineers.
local Action = nextbot2.behavior.action
module ("nextsoldier.behavior.ctfbot")

-- CTFBotFetchFlag gives a robot the bomb only just as it spawns.
local JUST_SPAWNED = 1

--- How long a taunt stands, in seconds.
TAUNT_SECONDS = 1.5

--- Stands for `TAUNT_SECONDS`, after `CTFBotTaunt` without its animation. The tactical monitor runs
--- it on its `taunt` command, and the legs wait meanwhile.
---@class nextsoldier.behavior.ctfbot.Taunt
---@type nextsoldier.behavior.ctfbot.Taunt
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

--- An engineer's upkeep, after `CTFBotEngineerBuild` without building: it goes to the building of its
--- team needing it most and swings its wrench at it, until all are whole. The legs wait meanwhile.
---@class nextsoldier.behavior.ctfbot.TendBuildings
---@type nextsoldier.behavior.ctfbot.TendBuildings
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

--- Runs the flag in to its capture zone, after `CTFBotDeliverFlag`, in a hurry and never retreating.
--- It is done once the soldier no longer carries the flag, or where there is no capture zone. The legs
--- wait meanwhile.
---@class nextsoldier.behavior.ctfbot.DeliverFlag
---@type nextsoldier.behavior.ctfbot.DeliverFlag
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

--- Goes for the flag, after `CTFBotFetchFlag`, in a hurry and never retreating: MvM's bomb just as
--- the soldier spawns, or else the flag where it lies. Who has it then is the scenario monitor's to see.
--- The legs wait meanwhile.
---@class nextsoldier.behavior.ctfbot.FetchFlag
---@type nextsoldier.behavior.ctfbot.FetchFlag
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

--- The scenarios this soldier plays, by the names of their actions: `FetchFlag`. The native
--- `ScenarioMonitor` runs the one `Choose` picks, in MvM and CTF, and elsewhere nothing.
-- Its own plain chooser: no wartactics at NextSoldier's level.
---@type table
MONITORS = { "FetchFlag" }
local FLAG_MODES = { mvm = 1, ctf = 1 }

--- The scenario a soldier plays in its round's mode.
---@param me table The soldier, answering `RoundMode ()`.
---@return number|nil place Its place in `MONITORS`, or nil for nothing.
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

--- Makes the tree a flag carrier runs: the native monitors over the scenario it chooses. With the flag,
--- `DeliverFlag` buries what it runs, and, for a soldier that tends, a building needing it buries what
--- it runs under `TendBuildings`.
---@param kinds table The soldier's binary's table, `nextsoldier.engine`, whose `TacticalMonitor` and
--- `ScenarioMonitor` make the monitors.
---@param options? table `{ tends }`: true for a soldier that keeps its team's buildings up, as a bot
--- player with a wrench does.
---@return table root The tree's root: a `TacticalMonitor`'s config, marked for `nextbot2.engine.Insert`.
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
