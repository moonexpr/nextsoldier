-- TF2's flag carrier as the engine's own actions, from tf/bot/behavior:
--
--   CLuaBehaviour (a NextBot's; a NextSoldier has none) > TacticalMonitor (native)
--     > ScenarioMonitor (native) > FetchFlag
--                                > DeliverFlag, burying them while it has the flag
--
-- What they ask of the soldier: HasTheFlag(), IsFlagHome(), GetsFlagAsItSpawns(),
-- SecondsAlive(), PickUpFlag(), FlagToFetch() -> where it lies or nil,
-- FlagCaptureZone() -> where it is or nil, FollowPath(goal), Now(), RoundMode();
-- and, for its team's buildings (TF2's engineer keeping its nest up), BuildingToTend() -> where
-- the one needing it most stands or nil, WithinWrenchReach(spot), SwingAt(spot).
local Action = nextsoldier.behavior.action
local ipairs = ipairs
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

-- An engineer's upkeep (CTFBotEngineerBuild's, without building): to the building of its team
-- needing it most, swinging its wrench at it until all are whole.
TendBuildings = Action.Extend ("TendBuildings")

function TendBuildings:Update (me)
	local spot = me:BuildingToTend ()
	if not spot then return self:Done ("Nothing left to tend") end
	if me:WithinWrenchReach (spot) then
		me:SwingAt (spot)
	else
		me:FollowPath (spot)
	end
	return self:Continue ()
end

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
	if flag then me:FollowPath (flag) end
	return self:Continue ()
end

function FetchFlag:ShouldHurry () return Action.ANSWER_YES end
function FetchFlag:ShouldRetreat () return Action.ANSWER_NO end

Action.HoldsLegs (FetchFlag)

-- What a scenario's monitor may name.
local BEHAVIORS =
{
	FetchFlag = function () return FetchFlag:New () end
}

local GIVEN = { Has = function (_, name) return BEHAVIORS [name] ~= nil end }

-- The scenarios this soldier plays, on wartactics.scenarios as its host gives it (no
-- war class is asked of them): the flag in MvM and CTF, and elsewhere nothing.
function Compile (Scenarios)
	local registry = Scenarios.New ()
	for _, mode in ipairs ({ "mvm", "ctf" }) do
		registry:Register ({ name = mode, priority = Scenarios.MODE_PRIORITY, mode = mode, monitor = "FetchFlag", scenario = {} })
	end
	registry:Register ({ name = "nothing", priority = Scenarios.FREEFORM_PRIORITY, scenario = {} })
	return registry:Compile (GIVEN)
end

-- The tree it runs, the native monitors over the scenario chosen from compiled.
function InitialAction (engine, compiled)
	return engine.TacticalMonitor (
		{
			scenario = engine.ScenarioMonitor (
				{
					scenarios = compiled,
					context = function (me) return { mode = me:RoundMode () } end,
					behaviors = BEHAVIORS,
					interrupts =
					{
						{
							when = function (me) return me:HasTheFlag () end,
							action = function () return DeliverFlag:New () end,
							reason = "I've picked up the flag! Running it in..."
						},
						{
							when = function (me) return not me:HasTheFlag () and me:BuildingToTend () ~= nil end,
							action = function () return TendBuildings:New () end,
							reason = "A building needs tending"
						}
					}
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
