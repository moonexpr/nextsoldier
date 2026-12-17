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
root and life methods (`Initialize`, `SetupProfile`, `Reset`, `IsAlive`, `IsDead`, `IsDown`, `GetDesiredSpeed`,
`GetInitialAction`, `GetRootAction`, `Think`, `BodyUpdate`, `BehaveStart`, `BehaveUpdate`,
`OnRemove`), its battery
(`GetBattery`, `IsExhausted`, `SpendBattery`, `RewardBattery`), the hooks (`OnProfile`,
`OnInjured`, `OnKilled`, `OnDeath`, `OnSpotted`, `OnLost`, `OnNewEnemy`, `OnEnemyChange`,
`OnLastEnemy`, `GetAnimation`, `GetLinkCost`), `GetPricedAnnotations` and the debug layer's
methods. Every other method and field on this page is **NPC-only**: a bot player does not answer
it, and a behaviour meant for both bodies calls none of them.

## Class fields

| Name | Value | |
|---|---|---|
| `ENT.Base` | `"base_entity"` | |
| `ENT.Type` | `"nextbot"` | |
| `ENT.PrintName` | `"NextBot2 Base Entity"` | |
| `ENT.Spawnable` | `false` | |
| `ENT.IsNextBot2` | `true` | Marks an entity as on this base: `if ent.IsNextBot2 then` |
| `ENT.CrouchHeight` | `36` | Its hull's height crouching |
| `ENT.CullByPVS` | `true` | Whether its looks skip tracing toward what its PVS leaves out. The convar `nextbot2_vision_pvs` turns it off for every bot |
| `ENT.Vision` | `nil` | A class's own vision, each key replacing the vision's default where set: `reaction` and `memory` (seconds), `range` and `noticeNear` (units), `fieldOfView` (degrees). An unknown key or a value out of range refuses the bot at its spawn, naming it |
| `ENT.Routes` | `{ default = true }` | The route names its locomotion's moves take (`me.loco:FollowPath (goal, { route = "retreat" })`). Each is passed to `GetLinkCost` and the path cost methods as `route`, so the class prices it as it likes; a move naming another is refused |
| `ENT.NativePathCost` | `false` | Whether its path search uses the binary's cost function instead of the Lua one. The Lua one is the default |

## The profile

A class's tunable values, in tables named `...Defaults`. A class sets only the values it
changes, in a table of the same name (`ENT.LocomotionDefaults = { WalkSpeed = 75 }`); the
rest read through to its base class's. Each bot has its own copy of each table
(`self.LocomotionDefaults`), which only it changes.

| Name | Defaults | |
|---|---|---|
| `ENT.NextBotDefaults` | `SpawnHealth = 100`, `RagdollOnDeath = true` | Its health as it spawns, and whether its body becomes a ragdoll when it dies (else it is removed) |
| `ENT.LocomotionDefaults` | `WalkSpeed = 90`, `RunSpeed = 220`, `ClimbLedges = true`, `ClimbLedgesMaxHeight = 64`, `DeathDropHeight = 200`, `SprintJumps = true`, `PassBeside = true` | Its two paces; whether it climbs ledges its path asks for, and how high; how far it will drop; whether it makes the sprint jumps laid on the nav mesh; whether it goes round a small obstacle's top its path would climb |
| `ENT.BodyDefaults` | `Model = "models/player/kleiner.mdl"` | Its model. Unset by default: `BloodColor`, `CollisionBounds` (a Vector: its half width and height; else a player-sized hull), `IdleAnimation`, `WalkAnimation`, `RunAnimation` (else a player model's activities) |
| `ENT.BatteryDefaults` | `Capacity = 100`, `Recharge = 8`, `Empty = 5`, `Recovered = 50`, `SprintCost = 10`, `ScanCost = 1`, `ScanCurve = 1`, `RepathCost = 3`, `ClimbCost = 8`, `SprintJumpCost = 6`, `ManeuverReward = 12`, `AmbushReward = 25` | Its [battery](behavior.md#nextbot2behaviorbattery): capacity, recharge a second, the charge it is spent at and the one it recovers at; what its actions cost; what clever play gives back |
| `ENT.ProfileTables` | the four names above | The profile's tables. A class that adds a table lists all of them |

### `ENT:OnProfile ()`

A hook, called once in `Initialize` after the bot has its own copies of the profile and
before anything is built from them. Change this one bot's values here.

```lua
function ENT:OnProfile ()
	self.LocomotionDefaults.WalkSpeed = math.random (70, 100)
	self.BodyDefaults.Model = table.Random (MODELS)
end
```

### `ENT:SetupProfile ()`

Gives the bot its own copy of each profile table, reading through to its class's, each
class's to its base class's. `Initialize` calls it.

## Behaviour

| Name | Default | |
|---|---|---|
| `ENT.Behavior` | `"NextBot2"` | The name, in [`action_registry`](action-registry.md), of the action at the root of the bot's behaviour |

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

### `ENT:GetInitialAction ()`

A hook. **Returns** the bot's first action, which the engine starts under its root, or
`nil` for none (the default).

```lua
function ENT:GetInitialAction () return Action ("GuardPatrol"):New () end
```

### `ENT:GetRootAction ()`

**Returns** a new instance of the root action (`action_registry.New (self.Behavior)`).
Override it when the root takes more than a name to make.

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

A hook. **Returns** how fast the bot wants to go now, in units a second. The default is
`WalkSpeed`.

```lua
function ENT:GetDesiredSpeed ()
	local profile = self.LocomotionDefaults
	return self:HasEnemy () and profile.RunSpeed or profile.WalkSpeed
end
```

### Other behaviour methods

| Name | |
|---|---|
| `ENT:IsAdopted ()` | **Returns** whether its root is still its behaviour. `false` once something reset its intention, which puts GMod's own behaviour back |
| `ENT:BehaveStart ()` | Empty. Called only on a bot whose behaviour was refused, or whose class turned its behaviour component off |
| `ENT:BehaveUpdate (interval)` | Empty. As `BehaveStart`: a class that turned its behaviour component off drives the bot from here |
| `ENT:Think ()` | Updates its locomotion, vision and attention each tick while alive, and its body while a player could see it. A class that overrides it calls it through |
| `ENT:BodyUpdate ()` | The engine's body update: ticks its body |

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

Keeps a move toward a goal that stays put, or nearly.

| Parameter | Type | |
|---|---|---|
| `goal` | Vector or Entity | A point, or an entity (where it stands) |
| `how` | table or `nil` | `tolerance`, how near counts as reached (the `follow` mode's where unset); `route`, a name in `ENT.Routes` |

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

Keeps a chase of a moving entity: its path leads the target, is planned again often, and
approaches straight on once close. Asking it on every update keeps the one chase.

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

Keeps a move to a spot to stand on exactly (a Vector): through a doorway, a small gap or a
window, within a few units, cutting no corners.

### The move it keeps

| Name | |
|---|---|
| `ENT:GetMove ()` | **Returns** the move its locomotion keeps, or `nil` |
| `ENT:StopMoving ()` | Ends the move quietly: no behaviour is told |

A bot whose locomotion keeps no move (a flyer's, a stand-in's) refuses these and the three
intents by name.

### Each update, its own way

An action that walks its own way each update, reading what each step answers, asks its
locomotion component, `me.state.loco`, and not the bot: `Follow (goal, tolerance, now)`,
`Chase (target, now)` and `Precise (goal, now)` each take one step and **return** one of
`"moving"`, `"reached"`, `"obstacle"`, `"unreachable"`, `"hopped"` or `"vaulted"`. Each takes the
wheel: a move the locomotion kept ends quietly. These are the locomotion component's interface
([nextbot2.components](components.md)), answered by any implementation of it, and no part of the
core contract: a bot player has none.

### Other movement methods

| Name | |
|---|---|
| `ENT:GetPath ()` | **Returns** the path it is following |
| `ENT:PlanPath (goal, tolerance)` | Plans a path to `goal` as `FollowPath` would. What it returns was not determined from the source |
| `ENT:Repath ()` | Has its path planned again from where it stands |
| `ENT:Pace (gait)` | Sets its pace for this update, in units a second. Its root calls this; a class changes `GetDesiredSpeed` instead |
| `ENT:HasArrivedAt (goal, within)` | **Returns** whether it has come within `within` units of `goal` across the ground |
| `ENT:HoldStill (seconds)` | Has it stand still for `seconds`, its path waiting |
| `ENT:FaceTowards (target)` | Turns it toward a Vector or an entity |
| `ENT:IsMoving ()` | **Returns** whether it is moving across the ground |
| `ENT:PerformJump ()` | Has its locomotion jump now. **Returns** `true` |
| `ENT:GetStepHeight ()` | **Returns** its locomotion's step height |
| `ENT:GetDeathDropHeight ()` | **Returns** its locomotion's death drop height |
| `ENT:IsOnGround ()` | **Returns** whether it stands on the ground |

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

| Name | |
|---|---|
| `ENT:CanReach (goal[, route])` | **Returns** whether it can walk to `goal` (a Vector or an entity) |
| `ENT:GetTravelDistance (goal[, route])` | **Returns** the walk's cost to `goal`, or `nil` where it cannot get there |
| `ENT:GetReachableAreas (range[, route])` | **Returns** area id → cost, of every area it reaches within `range` |
| `ENT:GetNearestReachableArea (goal[, range[, route]])` | **Returns** the nav area it reaches nearest `goal`, its cost, and how far `goal` is from that area's floor; `nil` where it reaches none |
| `ENT:GetTravelSpec ([route])` | **Returns** the spec its queries are priced by: `GetNativePathSpec` for the route |
| `ENT:GetPaths ()` | **Returns** every path it follows, `{ path, owner }`s: its locomotion's (`"locomotion"`), then each action's `self.path` on its stacks ([the convention](action.md#the-paths-a-bot-follows)). `DebugDrawPath` draws them all, `nb2_probe path` walks them all |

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

| Name | |
|---|---|
| `ENT:PerformClimb (motion)` | Begins a climb: `motion` is `{ duration, curve or at (t) → position, done (), act, rate, jumps }`. It draws `ClimbCost` from the battery. **Returns** `true` when the climb began, else `false` and why (its locomotion climbs nothing: a stand-in's, a flyer's) |
| `ENT:GetClimb ()` | **Returns** the climb under way, or `nil` |
| `ENT:IsClimbing ()` | **Returns** whether it is in a climb |
| `ENT:CanClimb ()` | **Returns** whether a climb may begin (not where its locomotion component is a stand-in) |
| `ENT:Hop (p)` | Asks for a hop toward `p`, taken as it next moves along a path (that move answers `"hopped"` or `"vaulted"`): a vault if one fits, else a plain hop. For a stuck bot. **Returns** whether it hops |
| `ENT:PerformHop (dir)` | Hops now the way `dir` points, as high as it climbs. **Returns** `true`, else `false` and why (`dir` points no way) |
| `ENT:PerformVault (way)` | Vaults now. `way` is a direction (a `Vector`, read flat), over what stands that way, or a plan already made (`{ from, top, land }`). **Returns** `true` when it vaulted, else `false` and why there is no way over. Planning, the push across and the vault of what holds up its path are its locomotion's own |
| `ENT:PerformSprintJump (goal)` | Sprint jumps now. `goal` is a point (a `Vector`), or a nav area, reached by the jump the mesh laid into it from the area the bot stands on. **Returns** `true` when it took the jump, else `false` and why: its run and jump fall short of it, no jump is laid, its take-off is too far, or its battery is spent. Its path's own sprint jumps are its locomotion's |
| `ENT:GetBesideTops ()` | **Returns** the obstacle tops its path goes round, or `nil` when the class goes round none (`PassBeside`) |
| `ENT:IsBesideTop (area)` | **Returns** whether a nav area is a top it goes round |

### Path cost

How these compare with annotations dropped on the map, and when to use which:
[Shaping routes](../guides/route-costs.md).

| Name | |
|---|---|
| `ENT:GetLinkCost (from, to, ladder, route)` | A hook, asked for each link of a path being searched, `route` the name of the move's route (`"default"` where it names none): **return** a cost to add, or a number below 0 to refuse the link. `nil` by default; a class that keeps the default is priced with no call to it |
| `ENT:GetPathGenerator (cost, bound, links, route, parted)` | **Returns** the cost function its path search takes (`Path:Compute`'s generator) |
| `ENT:GetPathCostSpec (cost, bound, links, route, parted)` | **Returns** its path's cost as data: the spec `nextbot2.locomotion.path_cost.New` takes. `parted` (`GetPathParts`'s) adds the props' parts, which gate every move whatever prices it |
| `ENT:GetPathParts (goal)` | **Returns** the props' parts its annotations tell it, as a compute to `goal` takes them (`nav_notes.Parted`), or `nil` where none are told. A compute under parts is priced in Lua, and its finished route is checked and searched again |
| `ENT:GetNativePathSpec (bound, links, route)` | **Returns** its path's cost as a spec the engine's own search prices without calling Lua, or `nil` where pricing needs Lua (a class that defines `GetLinkCost`) |
| `ENT:GetAnnotations ()` | **Returns** what the map's `info_annotator` annotations binding this bot say, or `nil` |
| `ENT:GetPricedAnnotations ()` | **Returns** those annotations as a path's cost reads them, or `nil` |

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

Empty by default unless noted.

| Name | |
|---|---|
| `ENT:OnFallImpact (fallSpeed)` | A hook: it has landed hard, at `fallSpeed` units a second. Its locomotion noticed the fall itself and has already slowed it while it recovers; nothing by default |
| `ENT:ShouldClimb (ledge, height, down)` | A hook: whether to jump a ledge it could. **Return** `true` and the base jumps onto it, if the way up and across is clear and its body fits where it lands. The default agrees to a ledge above it while it can climb, and not for a while after a jump with no way up |

## Vision and enemies

The bot's vision looks on its own; the class is told what it found through hooks, and asks
it questions through these methods. Who counts as an enemy is decided by *relationships*:
the bot's own toward an entity, then its factions', then its default.

### `ENT:GetEnemy ()`

**Returns** the enemy it has settled on, while that entity is valid, else `nil`.

### `ENT:HasEnemy ()`

**Returns** whether it has an enemy.

### `ENT:AddEntityRelationship (other, disposition, priority)`

Sets how the bot regards one entity.

| Parameter | Type | |
|---|---|---|
| `other` | Entity | |
| `disposition` | number or `nil` | GMod's `D_HT` (hate), `D_FR` (fear), `D_LI` (like), `D_NU` (neutral); `nil` clears it |
| `priority` | number | A whole number; 0 when none |

Only what it hates or fears is seen or heard as a threat.

```lua
function ENT:OnInjured (dmg)
	self.BaseClass.OnInjured (self, dmg)
	local attacker = dmg:GetAttacker ()
	if IsValid (attacker) then self:AddEntityRelationship (attacker, D_HT, 10) end
end
```

### Relationships and factions

| Name | |
|---|---|
| `ENT:SetFactionRelationship (faction, disposition, priority)` | Sets how it regards everyone in a faction |
| `ENT:JoinFaction (faction)` | Puts it in a faction. Bots sharing a faction like each other |
| `ENT:LeaveFaction (faction)` | Takes it out of a faction |
| `ENT:GetFactions ()` | **Returns** the factions it is in |
| `ENT:GetDisposition (other)` | **Returns** how it regards `other` |
| `ENT:SetNoTarget (none)` | Sets or clears `FL_NOTARGET` on it |

### What it sees

| Name | |
|---|---|
| `ENT:CanSeeEntity (ent)` | **Returns** whether `ent` is in sight, as of its last look |
| `ENT:CanRecallEntity (ent, now)` | **Returns** whether `ent` has been in sight for its reaction time, or was |
| `ENT:PredictEntityMotion (ent, at)` | **Returns** where it believes `ent` is at time `at`, and how fast it goes (two `{ x, y, z }`), or `nil` |
| `ENT:GetStress (now)` | **Returns** how stressed it is now, from 0 to 1 |
| `ENT:DistanceTo (target)` | **Returns** its distance to a Vector or an entity |
| `ENT:GetEyePosition ()` | **Returns** where it looks from: its model's eyes, else a player's eye height |
| `ENT:GetEyePoint ()` | **Returns** where its eyes are for other bots' looks, computed cheaply |
| `ENT:IsDeaf ()` | A hook: `false` by default |
| `ENT:GetHearingCoefficient ()` | **Returns** `0` when deaf, else `1` |

### Vision hooks

Empty by default unless noted.

| Name | |
|---|---|
| `ENT:OnSpotted (ent)` | It caught sight of `ent` |
| `ENT:OnLost (ent)` | It lost sight of `ent` |
| `ENT:OnNewEnemy (enemy)` | It settled on an enemy, having had none |
| `ENT:OnEnemyChange (old, new)` | Its enemy changed |
| `ENT:OnLastEnemy (enemy)` | It lost its last enemy |
| `ENT:OnSoundHeard (ent, soundData)` | It heard a noise: `soundData` is `{ Entity, Pos, SoundLevel, Volume }`. The default makes a hostile source known where it was heard, and turns a bot with no enemy toward it |
| `ENT:GetAmbientStress (now)` | A hook: **return** the stress the gamemode reckons about it, apart from its own (`GetStress`), 0 to 1. `0` by default |
| `ENT:ShouldWorry (now)` | **Returns** `hurry`, `stress`, `adherence`, each 0 to 1: what sets how often it looks |

### Attention: where its head looks

| Name | |
|---|---|
| `ENT:Attend (ent, priority, seconds)` | Asks its head to look at `ent`'s eyes, following them, at `priority`, for at least `seconds` |
| `ENT:AttendTo (pos, priority, seconds)` | Asks its head to look at a place |
| `ENT:AttendAs (kind, target)` | Makes one of the base's own named requests (such as `"hurt"`) to look at an entity or a place |
| `ENT:Refocus ()` | Has its attention reconsider at the next tick instead of its next look round |
| `ENT:GetAttentionStrategy ()` | **Returns** its attention strategy; a class with its own returns it |
| `ENT:GetExposedArea ()` | **Returns** how much ground it is exposed to and has not looked at yet, in square units |
| `ENT:GetExposedAreas ()` | **Returns** those areas, newest last |
| `ENT:GetLookPoint ()` | *Client.* **Returns** the point its attention is on, or `nil` |

### Vision internals

Called by the base each think. Listed for completeness; a class rarely calls them.

| Name | |
|---|---|
| `ENT:PerformLook ()` | Takes a look now, if one is due, and tells the class what it found. **Returns** `true` |

## Life

### `ENT:Initialize ()`

Builds the bot: its profile, health, components and root action. A class that overrides it
calls it through first, then builds its own:

```lua
function ENT:Initialize ()
	self.BaseClass.Initialize (self)
	if not self.state then return end -- refused: it is being removed
	self.state.guard = { post = self:GetPos () }
end
```

A bot that cannot be built (no binary, a component refused) prints why and removes itself
next tick; `self.state` is unset or incomplete then. On the client, `Initialize` sets up the
profile, the networked properties and the model cache.

### Life methods and hooks

| Name | |
|---|---|
| `ENT:Reset ()` | Begins a life again: senses, path, climb, jumps and battery afresh, networked properties at their defaults |
| `ENT:IsAlive ()` | **Returns** whether it is alive |
| `ENT:IsDead ()` | The opposite of `IsAlive` |
| `ENT:IsDown ()` | `false` here; a class with a downed state answers it |
| `ENT:OnInjured (dmg)` | The `NEXTBOT` hook, before damage is taken. The base notices the attacker and turns its head to them; call it through |
| `ENT:OnKilled (dmg)` | The `NEXTBOT` hook. The base ends the life, runs `OnNPCKilled` and `OnDeath`, then makes a ragdoll or removes the body; override `OnDeath` instead |
| `ENT:OnDeath (dmg)` | A hook: it died. Empty by default |
| `ENT:Linger (seconds)` | Has its body stay at least `seconds` once dead, when it does not ragdoll |
| `ENT:DeathSequence (sequence)` | Has its body play `sequence` once as its last. **Returns** the sequence's length in seconds |
| `ENT:OnRemove ()` | Ends what its root and legs hold. A class that overrides it calls it through |
| `ENT:NeededComponents ()` | **Returns** the components the class cannot run without (see [nextbot2.components](components.md)) |

### Battery

| Name | |
|---|---|
| `ENT:GetBattery ()` | **Returns** its battery ([nextbot2.behavior.battery](behavior.md#nextbot2behaviorbattery)) |
| `ENT:IsExhausted ()` | **Returns** whether its battery is spent and not yet recovered |
| `ENT:SpendBattery (cost, scale)` | Draws a cost: a `BatteryDefaults` name (`"SprintCost"`) or an amount, times `scale` (default 1). **Returns** what it spent |
| `ENT:RewardBattery (reward)` | Gives charge back: a `BatteryDefaults` name (`"ManeuverReward"`) or an amount |

## Body

| Name | |
|---|---|
| `ENT:IsCrouching ()` | **Returns** whether it is crouched |
| `ENT:SetCrouching (crouching)` | Crouches it or stands it up; its hull changes with it |
| `ENT:SetScale (scale)` | Sets its model scale (`SetModelScale`) |
| `ENT:IsBodyShown (now)` | **Returns** whether a player could see it (it is in some player's PVS), asked again a few times a second |
| `ENT:OnBodyAim (now)` | A hook: its body is being aimed, each tick. Nothing by default; a class holding a gun aims it here |
| `ENT:GetHoldType ()` | A hook: the hold type its animations are chosen for. The base's default hold; a class holding a weapon says which |
| `ENT:GetHoldAct (prefix)` | **Returns** its hold type's activity named with `prefix` |
| `ENT:GetDefaultAnimation ()` | **Returns** its animation now: the profile's `IdleAnimation`, `WalkAnimation`, `RunAnimation` when set, else a player model's activities |
| `ENT:GetAnimation ()` | A hook: **return** the activity it plays now and its rate, in place of `GetDefaultAnimation`'s. `nil` by default |
| `ENT:GetJumpAct (phase)` | **Returns** the activity its model plays for a phase of a jump, or `nil` |
| `ENT:GetJumpSequence (phase)` | **Returns** that activity's sequence, or `nil` |
| `ENT:ShouldPlayJump ()` | A hook: whether being off the ground counts as a jump |
| `ENT:Draw ()` | *Client.* Draws it |
| `ENT:SmoothRender ()` | *Client.* Draws it where its recent positions say, smoothing the engine's coarser NextBot updates (the client convar `nextbot2_smooth`) |

### Melee

For a class that swings at things. `interval` is a
[nextbot2.body.melee_interval](body.md#nextbot2bodymelee_interval).

| Name | |
|---|---|
| `ENT:GetMeleeRange (target)` | **Returns** the distance from its feet to the nearest point of `target`'s bounds |
| `ENT:GetMeleeFacing (target)` | **Returns** the dot product of its forward and the way to `target`'s centre |
| `ENT:IsMeleeClear (target)` | **Returns** whether nothing that blocks sight lies between their centres |
| `ENT:CanMeleeLand (target, interval)` | **Returns** whether `interval`'s blow lands on `target` now |

### Speech

| Name | |
|---|---|
| `ENT:SpeakConcept (concept, criteria)` | Says a line chosen by the response rules for `concept`, with `criteria` (a table) added to its own. **Returns** what it said (`{ rule, response, delay, soundLevel }`) or `nil` |
| `ENT:GetSpeechCriteria ()` | **Returns** its criteria: `healthfrac` and `randomnum`. A class adds its own and calls this through |

## Networked properties

What the server tells clients about a bot, each an NW2 variable behind `self.state.net`,
which reads and writes the same on both realms.

| Name | |
|---|---|
| `ENT.NetworkedField (kind, key, default)` | Makes a field: `kind` is an NW2 type (`"Bool"`, `"Entity"`, `"Vector"`, `"String"`, ...), `key` its NW2 name. Called with a dot, not a colon |
| `ENT:NetworkedFields ()` | **Returns** its fields by name. A class with more returns the base's and its own |
| `ENT:SetupNWProps ()` | Builds `self.state.net`; on the server, sets each field to its default |
| `ENT:SetupCache ()` | Builds `self.state.cache`: what it reads of its model once (its eyes attachment, aim range). A class adds its own |
| `ENT:RefreshCache ()` | Rebuilds the cache when its model has changed |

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

| Name | |
|---|---|
| `ENT.NextBotFeatures` | `{ behavior = true, locomotion = true, body = true, vision = true }`. Which components the bot has. Name only the ones you change: `{ vision = false }`. Each one turned off is replaced by a [stand-in](components.md) that does nothing |
| `ENT.NextBotOverrideComponents` | `nil`. A class's own implementation of `locomotion`, `body` or `vision`: each `{ make = function (bot) → component, needs = { names } }` |

See [nextbot2.components](components.md) for what each component's interface is and what
cutting one means.

## Debugging

| Name | |
|---|---|
| `ENT:DebugStack ()` | **Returns** the class name and the stack of actions the debug layer shows |
| `ENT:DebugWatch (log)` | Has the debug layer's `log` told each change to its stack |
| `ENT:DebugStep (component, kind, detail)` | Reports one thing it did to a debug session tracing it (the hook `NextBot2DebugStep`). Does nothing unless traced |
| `ENT:DebugBehaviorChanged (from, to)` | Tells a watching log that the class's own named behaviour changed |

## Notes

- The entity also has underscore-prefixed helpers (`_Hull`, `_Timer`, `_TraceHull`,
  `_TraceLine`). They are the base's own and are not part of the interface.
- The file header of `shared.lua` says the root calls `BehaveStart` and `BehaveUpdate`;
  the code and the other headers say it does not. This page follows the code.
- Drawing its path: set `ent.DebugDrawPath = true` on the server and `Think` draws it.
