# base_nextbot2

**Realm:** shared entity; almost all of its methods are server only ·
**Source:** `lua/entities/base_nextbot2/`

A NextBot base, in place of GMod's `base_nextbot`. A bot on it has a **behaviour** (a tree
of [actions](action.md) the engine runs), a **locomotion** (paths, climbs, jumps, ladders),
a **vision** (what it sees and hears, and the enemy it settles on), a **body** (hull,
posture, animation) and a **battery** (fatigue). There is no coroutine: no `RunBehaviour`
and no `MoveToPos`.

It needs the binary module `gmsv_nextbot2`; a bot spawned without it prints why and is
removed. It reads [the host](host.md) for how a body steps and jumps, the clearance a path
is priced by, and what it collides with.

To make a bot, set `ENT.Base = "base_nextbot2"`, change the profile values you want, return
a first action from `ENT:GetInitialAction ()`, and define the hooks you need.
[A first bot on base_nextbot2](../getting-started/first-nextbot.md) walks through it.

```lua
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Guard"
ENT.Spawnable = true

ENT.NextBotDefaults = { SpawnHealth = 200 }
ENT.LocomotionDefaults = { WalkSpeed = 80, RunSpeed = 240 }
ENT.BodyDefaults = { Model = "models/player/barney.mdl" }
```

The contract of each method and field (its description, parameters and returns) is written in the
source beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the
page shows only the overview and the examples.

<!-- reference: methods ENT lua/entities/base_nextbot2 -->

## How its methods are named

A method's prefix says what it is, so a class knows whether it is being told, asked or
commanded:

- **`On*`** tells the class that something happened (`OnInjured`, `OnFallImpact`). It returns
  nothing.
- **`Should*`** asks the class a question of judgement. The answer is yes or no, or one of a
  range of graded values (`ShouldWorry` answers three, each from 0 to 1).
- **`Can*`**, **`Is*`** and **`Has*`** ask about the bot's own state and answer yes or no
  (`CanSeeEntity`, `IsExhausted`, `HasEnemy`).
- **`Get*`** and **`Predict*`** ask for a value (`GetAmbientStress`, `GetEyePoint`,
  `PredictEntityMotion`).
- **`Perform*`** commands the bot to act now. It returns `true` when the bot took the action,
  else `false` and why (`PerformVault`, `PerformSprintJump`).

Its behaviour, locomotion, vision and body methods are named this way. What is left as it was: the engine's and GMod's own hooks (`Initialize`, `Think`, `OnInjured`, `OnKilled`, `BodyUpdate`), setters and requests that are carried out later (`SetCrouching`, `Pace`, `Hop`, `Attend`, `FollowPath`), and the life, networking and debug methods, not yet reviewed.

## What a bot player answers too

A [bot player](base-nextbot-player.md) answers the [core contract](contract.md) as this base does,
each method with the player first: the move intents, its enemy and sight, its relations and the
spatial queries. It also has, under the same names, the profile tables, `Behavior`, `Routes`, its
root and life methods, its battery, the hooks, `GetPricedAnnotations` and the debug layer's
methods. Its other methods and fields are **NPC-only**, apart from the fields that register the
class with GMod and what only clients draw, and a behaviour meant for both bodies calls none of
them. The bot player's page lists them, read from the source as the site is built
([What a bot player does not answer](base-nextbot-player.md#what-a-bot-player-does-not-answer)).

## Class fields

### `ENT.Base`

<!-- reference: entry ENT.Base -->

### `ENT.Type`

<!-- reference: entry ENT.Type -->

### `ENT.PrintName`

<!-- reference: entry ENT.PrintName -->

### `ENT.Spawnable`

<!-- reference: entry ENT.Spawnable -->

### `ENT.IsNextBot2`

<!-- reference: entry ENT.IsNextBot2 -->

### `ENT.CrouchHeight`

<!-- reference: entry ENT.CrouchHeight -->

### `ENT.CullByPVS`

<!-- reference: entry ENT.CullByPVS -->

### `ENT.Vision`

<!-- reference: entry ENT.Vision -->

### `ENT.Routes`

<!-- reference: entry ENT.Routes -->

### `ENT.NativePathCost`

<!-- reference: entry ENT.NativePathCost -->

## The profile

A class's tunable values, in tables named `...Defaults`. A class sets only the values it
changes, in a table of the same name (`ENT.LocomotionDefaults = { WalkSpeed = 75 }`); the
rest read through to its base class's. Each bot has its own copy of each table
(`self.LocomotionDefaults`), which only it changes.

### `ENT.NextBotDefaults`

<!-- reference: entry ENT.NextBotDefaults -->

### `ENT.LocomotionDefaults`

<!-- reference: entry ENT.LocomotionDefaults -->

### `ENT.BodyDefaults`

<!-- reference: entry ENT.BodyDefaults -->

### `ENT.BatteryDefaults`

<!-- reference: entry ENT.BatteryDefaults -->

### `ENT.ProfileTables`

<!-- reference: entry ENT.ProfileTables -->

### `ENT:OnProfile ()`

<!-- reference: entry ENT.OnProfile -->

```lua
function ENT:OnProfile ()
	self.LocomotionDefaults.WalkSpeed = math.random (70, 100)
	self.BodyDefaults.Model = table.Random (MODELS)
end
```

### `ENT:SetupProfile ()`

<!-- reference: entry ENT.SetupProfile -->

## Behaviour

The root action `"NextBot2"` sets the bot's pace each update while it is alive and not
climbing (`GetDesiredSpeed`; held to its walk while its battery is exhausted; a sprint
draws `SprintCost` a second), answers the `ShouldRetreat` query with yes while exhausted,
and contains what `GetInitialAction` returns. A class with more to do every update registers
an action deriving from it:

```lua
local Base = action_registry.Get ("NextBot2")
local Root = action_registry.Register ("GuardRoot", {}, "NextBot2")

function Root:Update (me, interval)
	Base.Update (self, me, interval)
	-- more, every update
	return self:Continue ()
end

ENT.Behavior = "GuardRoot"
```

### `ENT.Behavior`

<!-- reference: entry ENT.Behavior -->

### `ENT:GetInitialAction ()`

<!-- reference: entry ENT.GetInitialAction -->

```lua
function ENT:GetInitialAction () return Action ("GuardPatrol"):New () end
```

### `ENT:GetRootAction ()`

<!-- reference: entry ENT.GetRootAction -->

### Legs

The base has no legs. A class that wants the second tree, run beside the main one after it
each update, equips it once the base has spawned:

```lua
function ENT:Initialize ()
	BaseClass.Initialize (self)
	nextbot2.engine.InsertGroup (self, action_registry.New ("MyLegs"), self)
end
```

See [`engine.InsertGroup`](engine.md). Legs run beside the behaviour, so such a class keeps
its behaviour component on.

### `ENT:GetDesiredSpeed ()`

<!-- reference: entry ENT.GetDesiredSpeed -->

```lua
function ENT:GetDesiredSpeed ()
	local profile = self.LocomotionDefaults
	return self:HasEnemy () and profile.RunSpeed or profile.WalkSpeed
end
```

### `ENT:IsAdopted ()`

<!-- reference: entry ENT.IsAdopted -->

### `ENT:BehaveStart ()`

<!-- reference: entry ENT.BehaveStart -->

### `ENT:BehaveUpdate (interval)`

<!-- reference: entry ENT.BehaveUpdate -->

### `ENT:Think ()`

<!-- reference: entry ENT.Think -->

### `ENT:BodyUpdate ()`

<!-- reference: entry ENT.BodyUpdate -->
## Movement

A behaviour asks the bot once for a move, and its locomotion keeps it: it plans a path when it
needs one, repaths as its goal moves, walks it every tick, and tells the behaviours how it ended,
by `OnMoveToSuccess (me, move)` and `OnMoveToFailure (me, move, reason)`
([nextbot2.locomotion.move](locomotion.md#nextbot2locomotionmove)). Each of the three intents
**returns** the move it keeps. Asked again for the same goal and route, an intent answers the move
under way, so a behaviour may ask on every update; another goal replaces the move quietly. These
are the [core contract](contract.md)'s intents, which a bot player answers alike.

The same verbs are on its engine locomotion, `me.loco:FollowPath (goal[, how])` and the rest
([Moves a locomotion keeps](locomotion.md#moves-a-locomotion-keeps)), and keep the same move.

### `ENT:FollowPath (goal[, how])`

<!-- reference: entry ENT.FollowPath -->

```lua
function Patrol:OnStart (me)
	self.move = me:FollowPath (self.post)
	return self:Continue ()
end

function Patrol:OnMoveToSuccess (me, move)
	if move == self.move then return self:TryDone (Action.RESULT_IMPORTANT, "At my post") end
	return self:TryContinue ()
end
```

### `ENT:ChasePath (target[, how])`

<!-- reference: entry ENT.ChasePath -->

```lua
function Hunt:Update (me, interval)
	local enemy = me:GetEnemy ()
	if not enemy then return self:Done ("Lost them") end
	me:ChasePath (enemy)
	return self:Continue ()
end

function Hunt:OnEnd (me)
	me:StopMoving ()
end
```

### `ENT:PrecisePath (goal[, how])`

<!-- reference: entry ENT.PrecisePath -->

### The move it keeps

A bot whose locomotion keeps no move (a flyer's, a stand-in's) refuses these and the three
intents by name.

### `ENT:GetMove ()`

<!-- reference: entry ENT.GetMove -->

### `ENT:StopMoving ()`

<!-- reference: entry ENT.StopMoving -->

### Each update, its own way

An action that walks its own way each update, reading what each step answers, asks its
locomotion component, `me.state.loco`, and not the bot: `Follow (goal, tolerance, now)`,
`Chase (target, now)` and `Precise (goal, now)` each take one step and **return** one of
`"moving"`, `"reached"`, `"obstacle"`, `"unreachable"`, `"hopped"` or `"vaulted"`. Each takes the
wheel: a move the locomotion kept ends quietly. These are the locomotion component's interface
([nextbot2.components](components.md)), answered by any implementation of it, and no part of the
core contract: a bot player has none.

### Other movement methods

### `ENT:GetPath ()`

<!-- reference: entry ENT.GetPath -->

### `ENT:PlanPath (goal[, tolerance])`

<!-- reference: entry ENT.PlanPath -->

### `ENT:Repath ()`

<!-- reference: entry ENT.Repath -->

### `ENT:Pace (gait)`

<!-- reference: entry ENT.Pace -->

### `ENT:HasArrivedAt (goal, within)`

<!-- reference: entry ENT.HasArrivedAt -->

### `ENT:HoldStill (seconds)`

<!-- reference: entry ENT.HoldStill -->

### `ENT:FaceTowards (target)`

<!-- reference: entry ENT.FaceTowards -->

### `ENT:IsMoving ()`

<!-- reference: entry ENT.IsMoving -->

### `ENT:PerformJump ()`

<!-- reference: entry ENT.PerformJump -->

### `ENT:GetStepHeight ()`

<!-- reference: entry ENT.GetStepHeight -->

### `ENT:GetDeathDropHeight ()`

<!-- reference: entry ENT.GetDeathDropHeight -->

### `ENT:IsOnGround ()`

<!-- reference: entry ENT.IsOnGround -->
### Spatial queries

Questions a behaviour asks without moving the bot or laying a path. They are answered by the
binary's walk over the mesh ([nextbot2.world.travel](world.md#nextbot2worldtravel)), each move
priced by the bot's native path spec for the route named (a name in `ENT.Routes`; the default
where none is), so they agree with the paths it lays. A class that prices its links in Lua
(`GetLinkCost`) has no native spec, and its queries are refused.

Two limits ([in full](world.md#limits)): **a ladder is not walked**, so where one is the only
way, `CanReach` says no although a path exists; and **each query is a walk of its own**, outside
the tick's path budget, costing as many areas as lie within its range. Ask on a timer or on a
change, not every tick, and keep `range` short.

### `ENT:CanReach (goal[, route])`

<!-- reference: entry ENT.CanReach -->

### `ENT:GetTravelDistance (goal[, route])`

<!-- reference: entry ENT.GetTravelDistance -->

### `ENT:GetReachableAreas (range[, route])`

<!-- reference: entry ENT.GetReachableAreas -->

### `ENT:GetNearestReachableArea (goal[, range[, route]])`

<!-- reference: entry ENT.GetNearestReachableArea -->

### `ENT:GetTravelSpec ([route])`

<!-- reference: entry ENT.GetTravelSpec -->

### `ENT:GetPaths ()`

<!-- reference: entry ENT.GetPaths -->

```lua
function Hunt:Update (me, interval)
	local enemy = me:GetEnemy ()
	if enemy and not me:CanReach (enemy) then return self:SuspendFor (Action ("Snipe")) end
	...
end
```

### Climbs, jumps and ladders

A climb is a movement carried out over several ticks along a curve (onto a ledge, across a
gap, up a ladder). While one is under way nothing else moves the bot.

### `ENT:PerformClimb (motion)`

<!-- reference: entry ENT.PerformClimb -->

### `ENT:GetClimb ()`

<!-- reference: entry ENT.GetClimb -->

### `ENT:IsClimbing ()`

<!-- reference: entry ENT.IsClimbing -->

### `ENT:CanClimb ()`

<!-- reference: entry ENT.CanClimb -->

### `ENT:Hop (p)`

<!-- reference: entry ENT.Hop -->

### `ENT:PerformHop (dir)`

<!-- reference: entry ENT.PerformHop -->

### `ENT:PerformVault (way)`

<!-- reference: entry ENT.PerformVault -->

### `ENT:PerformSprintJump (goal)`

<!-- reference: entry ENT.PerformSprintJump -->

### `ENT:GetBesideTops ()`

<!-- reference: entry ENT.GetBesideTops -->

### `ENT:IsBesideTop (area)`

<!-- reference: entry ENT.IsBesideTop -->

### Path cost

How these compare with annotations dropped on the map, and when to use which:
[Shaping routes](../guides/route-costs.md).

### `ENT:GetLinkCost (from, to, ladder, route)`

<!-- reference: entry ENT.GetLinkCost -->

### `ENT:GetPathGenerator (cost, bound, links, route, parted)`

<!-- reference: entry ENT.GetPathGenerator -->

### `ENT:GetPathCostSpec (cost, bound, links, route, parted)`

<!-- reference: entry ENT.GetPathCostSpec -->

### `ENT:GetPathParts (goal)`

<!-- reference: entry ENT.GetPathParts -->

### `ENT:GetNativePathSpec (bound, links, route)`

<!-- reference: entry ENT.GetNativePathSpec -->

### `ENT:GetAnnotations ()`

<!-- reference: entry ENT.GetAnnotations -->

### `ENT:GetPricedAnnotations ()`

<!-- reference: entry ENT.GetPricedAnnotations -->

!!! note "Not yet checked live"
    The props' parts are held by the tests alone. Two live checks are owed: a NextBot2 bot
    walking end to end under parts, and a ladder or drop pair under parts.

```lua
-- this bot avoids water
function ENT:GetLinkCost (from, to, ladder)
	if to:IsUnderwater () then return -1 end
end
```

### Movement hooks

### `ENT:OnFallImpact (fallSpeed)`

<!-- reference: entry ENT.OnFallImpact -->

### `ENT:ShouldClimb (ledge, height, down)`

<!-- reference: entry ENT.ShouldClimb -->

## Vision and enemies

The bot's vision looks on its own; the class is told what it found through hooks, and asks
it questions through these methods. Who counts as an enemy is decided by *relationships*:
the bot's own toward an entity, then its factions', then its default.

### `ENT:GetEnemy ()`

<!-- reference: entry ENT.GetEnemy -->

### `ENT:HasEnemy ()`

<!-- reference: entry ENT.HasEnemy -->

### `ENT:AddEntityRelationship (other, disposition, priority)`

<!-- reference: entry ENT.AddEntityRelationship -->

```lua
function ENT:OnInjured (dmg)
	self.BaseClass.OnInjured (self, dmg)
	local attacker = dmg:GetAttacker ()
	if IsValid (attacker) then self:AddEntityRelationship (attacker, D_HT, 10) end
end
```

### Relationships and factions

### `ENT:SetFactionRelationship (faction, disposition, priority)`

<!-- reference: entry ENT.SetFactionRelationship -->

### `ENT:JoinFaction (faction)`

<!-- reference: entry ENT.JoinFaction -->

### `ENT:LeaveFaction (faction)`

<!-- reference: entry ENT.LeaveFaction -->

### `ENT:GetFactions ()`

<!-- reference: entry ENT.GetFactions -->

### `ENT:GetDisposition (other)`

<!-- reference: entry ENT.GetDisposition -->

### `ENT:SetNoTarget (none)`

<!-- reference: entry ENT.SetNoTarget -->

### What it sees

### `ENT:CanSeeEntity (ent)`

<!-- reference: entry ENT.CanSeeEntity -->

### `ENT:CanRecallEntity (ent, now)`

<!-- reference: entry ENT.CanRecallEntity -->

### `ENT:PredictEntityMotion (ent, at)`

<!-- reference: entry ENT.PredictEntityMotion -->

### `ENT:GetStress (now)`

<!-- reference: entry ENT.GetStress -->

### `ENT:DistanceTo (target)`

<!-- reference: entry ENT.DistanceTo -->

### `ENT:GetEyePosition ()`

<!-- reference: entry ENT.GetEyePosition -->

### `ENT:GetEyePoint ()`

<!-- reference: entry ENT.GetEyePoint -->

### `ENT:IsDeaf ()`

<!-- reference: entry ENT.IsDeaf -->

### `ENT:GetHearingCoefficient ()`

<!-- reference: entry ENT.GetHearingCoefficient -->

### Vision hooks

### `ENT:OnSpotted (ent)`

<!-- reference: entry ENT.OnSpotted -->

### `ENT:OnLost (ent)`

<!-- reference: entry ENT.OnLost -->

### `ENT:OnNewEnemy (enemy)`

<!-- reference: entry ENT.OnNewEnemy -->

### `ENT:OnEnemyChange (old, new)`

<!-- reference: entry ENT.OnEnemyChange -->

### `ENT:OnLastEnemy (enemy)`

<!-- reference: entry ENT.OnLastEnemy -->

### `ENT:OnSoundHeard (ent, soundData)`

<!-- reference: entry ENT.OnSoundHeard -->

### `ENT:GetAmbientStress (now)`

<!-- reference: entry ENT.GetAmbientStress -->

### `ENT:ShouldWorry (now)`

<!-- reference: entry ENT.ShouldWorry -->

### Attention: where its head looks

### `ENT:Attend (ent, priority, seconds)`

<!-- reference: entry ENT.Attend -->

### `ENT:AttendTo (pos, priority, seconds)`

<!-- reference: entry ENT.AttendTo -->

### `ENT:AttendAs (kind, target)`

<!-- reference: entry ENT.AttendAs -->

### `ENT:Refocus ()`

<!-- reference: entry ENT.Refocus -->

### `ENT:GetAttentionStrategy ()`

<!-- reference: entry ENT.GetAttentionStrategy -->

### `ENT:GetExposedArea ()`

<!-- reference: entry ENT.GetExposedArea -->

### `ENT:GetExposedAreas ()`

<!-- reference: entry ENT.GetExposedAreas -->

### `ENT:GetLookPoint ()`

<!-- reference: entry ENT.GetLookPoint -->

### Vision internals

The engine's vision looks each update and the base's think tells the class what it found. A class looks with these only at its own time, as base_nextsoldier's intention does each update.

### `ENT:PerformLook ()`

<!-- reference: entry ENT.PerformLook -->

## Life

### `ENT:Initialize ()`

<!-- reference: entry ENT.Initialize -->

A class that overrides it calls it through first, then builds its own:

```lua
function ENT:Initialize ()
	self.BaseClass.Initialize (self)
	if not self.state then return end -- refused: it is being removed
	self.state.guard = { post = self:GetPos () }
end
```

On the client, `Initialize` sets up the profile, the networked properties and the model cache.

### Life methods and hooks

### `ENT:Reset ()`

<!-- reference: entry ENT.Reset -->

### `ENT:IsAlive ()`

<!-- reference: entry ENT.IsAlive -->

### `ENT:IsDead ()`

<!-- reference: entry ENT.IsDead -->

### `ENT:IsDown ()`

<!-- reference: entry ENT.IsDown -->

### `ENT:OnInjured (dmg)`

<!-- reference: entry ENT.OnInjured -->

### `ENT:OnKilled (dmg)`

<!-- reference: entry ENT.OnKilled -->

### `ENT:OnDeath (dmg)`

<!-- reference: entry ENT.OnDeath -->

### `ENT:Linger (seconds)`

<!-- reference: entry ENT.Linger -->

### `ENT:DeathSequence (sequence)`

<!-- reference: entry ENT.DeathSequence -->

### `ENT:OnRemove ()`

<!-- reference: entry ENT.OnRemove -->

### `ENT:NeededComponents ()`

<!-- reference: entry ENT.NeededComponents -->

### Battery

Its battery is its fatigue and the budget of its costly work, a
[battery](behavior.md#nextbot2behaviorbattery) made anew each life from `BatteryDefaults`.

### `ENT:GetBattery ()`

<!-- reference: entry ENT.GetBattery -->

### `ENT:IsExhausted ()`

<!-- reference: entry ENT.IsExhausted -->

### `ENT:SpendBattery (cost[, scale])`

<!-- reference: entry ENT.SpendBattery -->

### `ENT:RewardBattery (reward)`

<!-- reference: entry ENT.RewardBattery -->

## Body

### `ENT:IsCrouching ()`

<!-- reference: entry ENT.IsCrouching -->

### `ENT:SetCrouching (crouching)`

<!-- reference: entry ENT.SetCrouching -->

### `ENT:SetScale (scale)`

<!-- reference: entry ENT.SetScale -->

### `ENT:IsBodyShown (now)`

<!-- reference: entry ENT.IsBodyShown -->

### `ENT:OnBodyAim (now)`

<!-- reference: entry ENT.OnBodyAim -->

### `ENT:GetHoldType ()`

<!-- reference: entry ENT.GetHoldType -->

### `ENT:GetHoldAct (prefix)`

<!-- reference: entry ENT.GetHoldAct -->

### `ENT:GetDefaultAnimation ()`

<!-- reference: entry ENT.GetDefaultAnimation -->

### `ENT:GetAnimation ()`

<!-- reference: entry ENT.GetAnimation -->

### `ENT:GetJumpAct (phase)`

<!-- reference: entry ENT.GetJumpAct -->

### `ENT:GetJumpSequence (phase)`

<!-- reference: entry ENT.GetJumpSequence -->

### `ENT:ShouldPlayJump ()`

<!-- reference: entry ENT.ShouldPlayJump -->

### `ENT:Draw ()`

<!-- reference: entry ENT.Draw -->

### `ENT:SmoothRender ()`

<!-- reference: entry ENT.SmoothRender -->

### Melee

For a class that swings at things. A swing is a
[nextbot2.body.melee_interval](body.md#nextbot2bodymelee_interval).

### `ENT:GetMeleeRange (target)`

<!-- reference: entry ENT.GetMeleeRange -->

### `ENT:GetMeleeFacing (target)`

<!-- reference: entry ENT.GetMeleeFacing -->

### `ENT:IsMeleeClear (target)`

<!-- reference: entry ENT.IsMeleeClear -->

### `ENT:CanMeleeLand (target, interval)`

<!-- reference: entry ENT.CanMeleeLand -->

### Speech

### `ENT:SpeakConcept (concept[, criteria])`

<!-- reference: entry ENT.SpeakConcept -->

### `ENT:GetSpeechCriteria ()`

<!-- reference: entry ENT.GetSpeechCriteria -->

## Networked properties

What the server tells clients about a bot, each an NW2 variable behind `self.state.net`,
which reads and writes the same on both realms.

### `ENT.NetworkedField (kind, key, default)`

<!-- reference: entry ENT.NetworkedField -->

### `ENT:NetworkedFields ()`

<!-- reference: entry ENT.NetworkedFields -->

### `ENT:SetupNWProps ()`

<!-- reference: entry ENT.SetupNWProps -->

### `ENT:SetupCache ()`

<!-- reference: entry ENT.SetupCache -->

### `ENT:RefreshCache ()`

<!-- reference: entry ENT.RefreshCache -->

```lua
local Base = scripted_ents.GetStored ("base_nextbot2").t
local FIELDS = { alarmed = Base.NetworkedField ("Bool", "GuardAlarmed", false) }

local fields
function ENT:NetworkedFields ()
	if not fields then
		fields = table.Copy (Base.NetworkedFields (self))
		table.Merge (fields, FIELDS)
	end
	return fields
end

-- then, on either realm:
-- self.state.net.alarmed = true
```

## Components

See [nextbot2.components](components.md) for what each component's interface is and what
cutting one means.

### `ENT.NextBotFeatures`

<!-- reference: entry ENT.NextBotFeatures -->

### `ENT.NextBotOverrideComponents`

<!-- reference: entry ENT.NextBotOverrideComponents -->

## Debugging

### `ENT:DebugStack ()`

<!-- reference: entry ENT.DebugStack -->

### `ENT:DebugWatch (log)`

<!-- reference: entry ENT.DebugWatch -->

### `ENT:DebugStep (component, kind[, detail])`

<!-- reference: entry ENT.DebugStep -->

### `ENT:DebugBehaviorChanged (from, to)`

<!-- reference: entry ENT.DebugBehaviorChanged -->

<!-- reference: rest ENT -->

## Notes

- The entity also has underscore-prefixed helpers (`_Hull`, `_Timer`, `_TraceHull`,
  `_TraceLine`). They are the base's own and are not part of the interface.
- Drawing its path: set `ent.DebugDrawPath = true` on the server and `Think` draws it.
