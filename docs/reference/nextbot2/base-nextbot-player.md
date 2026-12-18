# base_nextbot_player

**Realm:** server · **Source:** `lua/nextbots/base_nextbot_player.lua`

The class every bot player's class derives from. A bot player's **input controller** is an
instance of it (or of a class deriving from it). It gives a player what
[`base_nextbot2`](base-nextbot2.md) gives an entity (a profile, a root action, a battery,
life hooks) plus what only a player has: console commands and a user command each tick.

Every method is called `(self, me, ...)`: `self` is the input controller and `me` is the
player. In a class file the class's table is the global `BOT`:

```lua
-- lua/nextbots/nextbot_guard.lua
local Player = nextbot2.player
local Base = Player.Get (Player.ROOT_CLASS)

BOT.Base = Player.ROOT_CLASS
BOT.LocomotionDefaults = { WalkSpeed = 150 }

function BOT:OnSpawn (me)
	Base.OnSpawn (self, me)
	me:Give ("weapon_smg1")
end
```

Reach a bot player's input controller from anywhere with
[`nextbot2.player.InputController (ply)`](player.md#nextbot2playerinputcontroller-ply).

The contract of each method and field (its description, parameters and returns) is written in the
source beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the
page shows only the overview and the examples.

<!-- reference: methods BOT lua/nextbots/base_nextbot_player.lua -->

## The profile

A class's tunable values, in tables named `...Defaults`. A class sets only the values it
changes, in a table of the same name; the rest read through to its base class's. Each bot player
gets its own copy of every table (`self.LocomotionDefaults`), which only it changes.

### `BOT.NextBotDefaults`

<!-- reference: entry BOT.NextBotDefaults -->

### `BOT.LocomotionDefaults`

<!-- reference: entry BOT.LocomotionDefaults -->

### `BOT.BodyDefaults`

<!-- reference: entry BOT.BodyDefaults -->

### `BOT.VisionDefaults`

<!-- reference: entry BOT.VisionDefaults -->

### `BOT.BatteryDefaults`

<!-- reference: entry BOT.BatteryDefaults -->

### `BOT.ProfileTables`

<!-- reference: entry BOT.ProfileTables -->

### `BOT:SetupProfile (me)`

<!-- reference: entry BOT.SetupProfile -->

### `BOT:OnProfile (me)`

<!-- reference: entry BOT.OnProfile -->

```lua
function BOT:OnProfile (me)
	self.LocomotionDefaults.RunSpeed = math.random (360, 420)
end
```

## Behaviour

The root action `"NextBotPlayer"` does three things: each update it sets the bot player's pace
(`GetDesiredSpeed`, held to its walk while its battery is exhausted, a sprint drawing
`SprintCost` a second); it answers the `ShouldRetreat` query with yes while exhausted; and
it contains whatever `GetInitialAction` returns. It also passes the engine's `nb_command` text
to `RunCommand` and its stuck event to `OnStuck`.

To do more each update, register an action deriving from it and name it:

```lua
local Base = action_registry.Get ("NextBotPlayer")
local Root = action_registry.Register ("GuardRoot", {}, "NextBotPlayer")

function Root:Update (me, interval)
	Base.Update (self, me, interval)
	-- more, every update
	return self:Continue ()
end

BOT.Behavior = "GuardRoot"
```

### `BOT.Behavior`

<!-- reference: entry BOT.Behavior -->

### `BOT.ROOT`

<!-- reference: entry BOT.ROOT -->

### `BOT:GetInitialAction (me)`

<!-- reference: entry BOT.GetInitialAction -->

```lua
function BOT:GetInitialAction (me) return Action ("GuardPatrol"):New () end
```

### `BOT:GetRootAction (me)`

<!-- reference: entry BOT.GetRootAction -->

### `BOT:GetResponder (me)`

<!-- reference: entry BOT.GetResponder -->

### `BOT:GetDesiredSpeed (me)`

<!-- reference: entry BOT.GetDesiredSpeed -->

```lua
function BOT:GetDesiredSpeed (me)
	local profile = self.LocomotionDefaults
	return me:Health () < 30 and profile.RunSpeed or profile.WalkSpeed
end
```

## Setup and life

### `BOT:Initialize (me)`

<!-- reference: entry BOT.Initialize -->

```lua
function BOT:Initialize (me)
	Base.Initialize (self, me)
	self.state.patrol = { index = 1 }
end
```

### `BOT:Reset (me)`

<!-- reference: entry BOT.Reset -->

What `self.state` holds, by the table each part of it keeps:

- `self.state.life`: `alive`, and `measures`, what the engine was told of its body this life.
- `self.state.loco`: `running`, `goal` (where it is going, or `nil`), `pace` (set by the root),
  `speed` and `jump` (a jump asked for).
- `self.state.body`: `aim` (what it aims at, with `expires`), `face`, `posture` and `onTarget`.
- `self.state.vision`: the vision component's own.
- `self.state.input`: `held` (a mask of the keys its commands hold), `impulse` and `given` (a user
  command given by `SetVInputCmd`).
- `self.state.battery`: its battery.
- `self.state.components`: its components, `of [kind]` and `refused [kind]`.

### `BOT:IsAlive (me)`

<!-- reference: entry BOT.IsAlive -->

### `BOT:IsDead (me)`

<!-- reference: entry BOT.IsDead -->

### `BOT:IsDown (me)`

<!-- reference: entry BOT.IsDown -->

### `BOT:OnSpawn (me)`

<!-- reference: entry BOT.OnSpawn -->

### `BOT:OnInjured (me, dmg)`

<!-- reference: entry BOT.OnInjured -->

### `BOT:OnKilled (me, dmg)`

<!-- reference: entry BOT.OnKilled -->

### `BOT:OnDeath (me, dmg)`

<!-- reference: entry BOT.OnDeath -->

### `BOT:OnHurt (me, attacker, healthLeft, damage)`

<!-- reference: entry BOT.OnHurt -->

### `BOT:OnDied (me, inflictor, attacker)`

<!-- reference: entry BOT.OnDied -->

### `BOT:OnRemove (me)`

<!-- reference: entry BOT.OnRemove -->

### `BOT:OnStuck (me)`

<!-- reference: entry BOT.OnStuck -->

### `BOT:Think (me)`

<!-- reference: entry BOT.Think -->

### `BOT:BodyUpdate (me)`

<!-- reference: entry BOT.BodyUpdate -->

## Battery

Its battery is its fatigue and the budget of its costly work, a
[battery](behavior.md#nextbot2behaviorbattery) made anew each life from `BatteryDefaults`. Its root
reads it each update: a pace faster than its walk is a sprint, which draws `SprintCost` from it by
the second, and while it is exhausted the root holds the bot player to its walk and answers
`ShouldRetreat` yes.

!!! note "Off by default"
    Batteries are off until `nextbot2.behavior.battery.Enable (true)`. While they are off,
    `SpendBattery` spends nothing and answers 0, `RewardBattery` gives nothing back and
    `IsExhausted` is always false, so the sprint's cost and the retreat do nothing.

```lua
if not self:IsExhausted (me) then self:SpendBattery (me, 15) end
```

### `BOT:GetBattery (me)`

<!-- reference: entry BOT.GetBattery -->

### `BOT:IsExhausted (me)`

<!-- reference: entry BOT.IsExhausted -->

### `BOT:SpendBattery (me, cost, scale)`

<!-- reference: entry BOT.SpendBattery -->

### `BOT:RewardBattery (me, reward)`

<!-- reference: entry BOT.RewardBattery -->

## Console commands

### `BOT:RunCommand (me, text)`

<!-- reference: entry BOT.RunCommand -->

```lua
controller:RunCommand (me, 'say "On my way"; +duck')
```

### `BOT:ClientCommand (me, name, args, argStr)`

<!-- reference: entry BOT.ClientCommand -->

Button names are those of [`vinputcmd.BUTTONS`](vinputcmd.md#nextbot2playervinputcmdbuttons).

### `BOT:OnCommand (me, name, args, argStr)`

<!-- reference: entry BOT.OnCommand -->

```lua
function BOT:OnCommand (me, name, args, argStr)
	if name ~= "patrol" then return end
	self.state.patrol.index = tonumber (args [1]) or 1
	return true
end
```

## The user command

Each tick the game asks every player for a user command (GMod's `StartCommand` hook). For a
bot player this class builds it, from its components' state unless it is given one. A class rarely
overrides `StartCommand` itself.

### `BOT:StartCommand (me, cmd)`

<!-- reference: entry BOT.StartCommand -->

### `BOT:SetVInputCmd (me, fields)`

<!-- reference: entry BOT.SetVInputCmd -->

```lua
controller:SetVInputCmd (me, { buttons = { "attack" }, pitch = 0, yaw = 90 })
```

### `BOT:ComposeVInputCmd (me)`

<!-- reference: entry BOT.ComposeVInputCmd -->

### `BOT:OnVInputCmd (me, command)`

<!-- reference: entry BOT.OnVInputCmd -->

```lua
local VInputCmd = nextbot2.player.vinputcmd

-- this bot always holds its walk key
function BOT:OnVInputCmd (me, command)
	return VInputCmd.With (command, VInputCmd.BUTTONS.walk)
end
```

### `BOT:GetLookTarget (me, now)`

<!-- reference: entry BOT.GetLookTarget -->

## Components

A bot player's locomotion, body and vision components answer the engine from Lua tables
([the components of nextbot2.player](player.md#components)).

### `BOT:GetComponentClass (me, kind)`

<!-- reference: entry BOT.GetComponentClass -->

### `BOT:GetComponent (me, kind)`

<!-- reference: entry BOT.GetComponent -->

### `BOT:SetupComponents (me, engine)`

<!-- reference: entry BOT.SetupComponents -->

## Moves

The [core contract](contract.md)'s move intents, as a `base_nextbot2` entity's `me:FollowPath`
([nextbot2.locomotion.move](locomotion.md#nextbot2locomotionmove)), as methods of the input
controller. A behaviour asks once; each tick the input controller searches for the path, dispatches
the engine's follower along it and tells the behaviours how the move ended:
`OnMoveToSuccess (me, move)`, or `OnMoveToFailure (me, move, reason)` with `FAIL_NO_PATH_EXISTS`
(no way there) or `FAIL_STUCK` (the follower let the path go short of it, or the dispatched VInputs gave it
up after the bot player was stuck on the way for 3 s). A move replaced, stopped or ended by a death is told
nothing.

This is opt-in. A class that searches for and dispatches its own paths (`BOT:ComputePath` and
`BOT:DispatchVInputs`, as `nextbot_walker` does) keeps doing so, but must not use both at once:
they share one dispatch.

```lua
function Errand:OnStart (me)
	self.move = nextbot2.player.InputController (me):FollowPath (me, self.goal)
	return self:Continue ()
end

function Errand:OnMoveToFailure (me, move, reason)
	if move == self.move then return self:TryDone ("No way there") end
	return self:TryContinue ()
end
```

### `BOT:FollowPath (me, goal, how)`

<!-- reference: entry BOT.FollowPath -->

### `BOT:ChasePath (me, target, how)`

<!-- reference: entry BOT.ChasePath -->

### `BOT:PrecisePath (me, goal, how)`

<!-- reference: entry BOT.PrecisePath -->

How near the engine's follower stands it, measured on GMod's linux64 dedicated server
(gm_construct, `run_srcds_smoke_linux.sh SERVER 150 precise_stand_smoke.lua`, 2026-12-17): a
`nextbot_walker` sent from a spawn point to three level goals, in three runs. As the move settled
it stood 1.5 to 2.7 units from a precise goal (tolerance 4), 12.8 to 17.3 from a followed one (20),
and 42.3 to 44.9 from a precise goal with `how.tolerance` 48. Its VInputs no longer dispatched, it coasts on: a
second later it stood 5.7 to 8.2 units from the precise goal. With the follow mode's calibration
put in a precise move's place, it settled 12.8 to 17.3 units away.

### `BOT:StopMoving (me)`

<!-- reference: entry BOT.StopMoving -->

### `BOT:GetMove (me)`

<!-- reference: entry BOT.GetMove -->

### `BOT:IsMoving (me)`

<!-- reference: entry BOT.IsMoving -->

### `BOT:HasArrivedAt (me, goal, within)`

<!-- reference: entry BOT.HasArrivedAt -->

### `BOT:DistanceTo (me, target)`

<!-- reference: entry BOT.DistanceTo -->

### `BOT:FaceTowards (me, target)`

<!-- reference: entry BOT.FaceTowards -->

### `BOT:UpdateMove (me)`

<!-- reference: entry BOT.UpdateMove -->

### `BOT.Routes`

<!-- reference: entry BOT.Routes -->

### `BOT:GetPathSpec (me, route)`

<!-- reference: entry BOT.GetPathSpec -->

### `BOT:NewPath (me)`

<!-- reference: entry BOT.NewPath -->

### `BOT:PathClearance (me)`

<!-- reference: entry BOT.PathClearance -->

### `BOT.CHASE_REPLAN`

<!-- reference: entry BOT.CHASE_REPLAN -->

### `BOT.CHASE_DRIFT`

<!-- reference: entry BOT.CHASE_DRIFT -->

### `BOT.VInputsPan`

<!-- reference: entry BOT.VInputsPan -->

## Enemies, sight and relations

The [core contract](contract.md)'s, as a `base_nextbot2` entity's with the player as `me`. A bot player
player's vision is its class's choice. A class that sets `BOT.Vision` is given one at spawn through
[nextbot2.vision](vision.md)'s `Vision`, by the same defaults as an entity's (hostile by its
own relations, liking whoever shares a faction) with the class's keys over them. It is kept as the
input controller's `vision`, made once a bot player and reset each life after; the class looks with it
(`vision:Look ()`) and reads its events (`vision:Events ()`) as it chooses. A class that sets no
sight, `nextbot_walker` among them, has no vision and pays nothing for one, so it has no enemy and
sees nothing. Its relations are its own, kept on the input controller across its lives, and its
vision joins and leaves the same factions.

### `BOT.Vision`

<!-- reference: entry BOT.Vision -->

### `BOT:GetEnemy (me)`

<!-- reference: entry BOT.GetEnemy -->

### `BOT:HasEnemy (me)`

<!-- reference: entry BOT.HasEnemy -->

### `BOT:CanSeeEntity (me, ent)`

<!-- reference: entry BOT.CanSeeEntity -->

### `BOT:JoinFaction (me, faction)`

<!-- reference: entry BOT.JoinFaction -->

### `BOT:LeaveFaction (me, faction)`

<!-- reference: entry BOT.LeaveFaction -->

### `BOT:GetFactions (me)`

<!-- reference: entry BOT.GetFactions -->

### `BOT:GetDisposition (me, other)`

<!-- reference: entry BOT.GetDisposition -->

### `BOT:IsIgnoring (me, ent)`

<!-- reference: entry BOT.IsIgnoring -->

## Spatial queries

`base_nextbot2`'s ([Spatial queries](base-nextbot2.md#spatial-queries)) with the player as `me`,
priced by `GetPathSpec` for the route and the annotations binding the bot player. The same limits hold
([in full](world.md#limits)): no ladders, and each query a walk of its own outside the path
budget.

### `BOT:CanReach (me, goal, route)`

<!-- reference: entry BOT.CanReach -->

### `BOT:GetTravelDistance (me, goal, route)`

<!-- reference: entry BOT.GetTravelDistance -->

### `BOT:GetReachableAreas (me, range, route)`

<!-- reference: entry BOT.GetReachableAreas -->

### `BOT:GetNearestReachableArea (me, goal, range, route)`

<!-- reference: entry BOT.GetNearestReachableArea -->

### `BOT:GetTravelSpec (me, route)`

<!-- reference: entry BOT.GetTravelSpec -->

### `BOT:GetPaths (me)`

<!-- reference: entry BOT.GetPaths -->

## Paths

See [nextbot2.locomotion](locomotion.md#walking-a-bot-player-with-the-engines-follower)
for how a bot player is walked along a path.

The base gives the engine the body's measures (`BOT:GetBodyMeasures`) once a life, before the
life's first search or dispatch, so a class never calls `nextbot2.engine.SetBodyMeasures` itself.
The measures wait for that first search or dispatch because the gamemode sets the player's hull in
`GM:PlayerSpawn`, after the hooks a life begins on. A class whose body differs overrides
`GetBodyMeasures`, as `nextsoldier_bot` answers its soldier port's.

### `BOT:ComputePath (me, path, goal, spec)`

<!-- reference: entry BOT.ComputePath -->

### `BOT:DispatchVInputs (me, commands)`

<!-- reference: entry BOT.DispatchVInputs -->

### `BOT:GetBodyMeasures (me)`

<!-- reference: entry BOT.GetBodyMeasures -->

### `BOT:GetPricedAnnotations (me)`

<!-- reference: entry BOT.GetPricedAnnotations -->

## Other hooks

Each is `base_nextbot2`'s hook of the same name, handed the player first. Nothing in
`base_nextbot_player` itself calls the enemy and sight hooks: they are there for a class, or the
code driving its vision, to call.

### `BOT:OnNewEnemy (me, enemy)`

<!-- reference: entry BOT.OnNewEnemy -->

### `BOT:OnEnemyChange (me, old, new)`

<!-- reference: entry BOT.OnEnemyChange -->

### `BOT:OnLastEnemy (me, enemy)`

<!-- reference: entry BOT.OnLastEnemy -->

### `BOT:OnSpotted (me, ent)`

<!-- reference: entry BOT.OnSpotted -->

### `BOT:OnLost (me, ent)`

<!-- reference: entry BOT.OnLost -->

### `BOT:GetAnimation (me)`

<!-- reference: entry BOT.GetAnimation -->

## Debugging

### `BOT:DebugStack (me)`

<!-- reference: entry BOT.DebugStack -->

### `BOT:DebugWatch (me, log)`

<!-- reference: entry BOT.DebugWatch -->

### `BOT:DebugBehaviorChanged (me, from, to)`

<!-- reference: entry BOT.DebugBehaviorChanged -->

<!-- reference: rest BOT -->

## What a bot player does not answer

A bot player answers the [core contract](contract.md) as a
[`base_nextbot2`](base-nextbot2.md) entity does, and shares the profile, the root, the life
hooks, the battery and the debug methods under the same names. The members of `base_nextbot2`
listed here are the ones `base_nextbot_player` does not define. Most are an NPC's alone, and a
behaviour meant for both bodies calls none of them. A bot player is still a GMod player, so
where GMod's `Entity` or `Player` has a method of the same name, such as `IsOnGround`, a bot player
player answers it with GMod's own.

The list is read from the source as the site is built, so it holds whatever either class
defines today. It leaves out the fields that register an entity class with GMod (`Type`, `Base`,
`PrintName` and the like), since a bot player class registers with `nextbot2.player` and derives by its
own `Base`. It also leaves out what only clients define, since a behaviour runs on the server.

<!-- reference: lacks ENT lua/entities/base_nextbot2 -->
