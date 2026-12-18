# base_nextbot_player

**Realm:** server · **Source:** `lua/nextbots/base_nextbot_player.lua`

The class every bot player's class derives from. A bot's **input controller** is an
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

Reach a bot's input controller from anywhere with
[`nextbot2.player.InputController (ply)`](player.md#nextbot2playerinputcontroller-ply).

<!-- reference: methods BOT lua/nextbots/base_nextbot_player.lua -->

## The profile

A class's tunable values, in tables named `...Defaults`. A class sets only the values it
changes, in a table of the same name; the rest read through to its base class's. Each bot
gets its own copy of every table (`self.LocomotionDefaults`), which only it changes.

| Name | Defaults | |
|---|---|---|
| `BOT.NextBotDefaults` | `{}` | Empty for a player: its health is the gamemode's to set as it spawns |
| `BOT.LocomotionDefaults` | `WalkSpeed = 200`, `RunSpeed = 400`, `StepHeight = 18`, `MaxJumpHeight = 58`, `DeathDropHeight = 200` | Its two paces (`GetDesiredSpeed` chooses between them) and what a path is planned by |
| `BOT.BodyDefaults` | `HullWidth = 32`, `HullHeight = 72`, `CrouchHullHeight = 36` | Its hull, standing and crouched |
| `BOT.VisionDefaults` | `FieldOfView = 90`, `MaxVisionRange = 2000`, `MinRecognizeTime = 0.2` | What its vision component answers the engine |
| `BOT.BatteryDefaults` | `Capacity = 100`, `Recharge = 8`, `Empty = 5`, `Recovered = 50`, `SprintCost = 10`, `ManeuverReward = 12`, `AmbushReward = 25` | Its [battery](behavior.md#nextbot2behaviorbattery): capacity, recharge a second, the charge it is spent at and the one it recovers at, what a second of sprint costs, and what clever play gives back |
| `BOT.ProfileTables` | the five names above | The profile's tables. A class that adds a table lists all of them |

### `BOT:SetupProfile (me)`

Gives the input controller its own copy of each profile table, under the same name, reading
through to its class's. `Initialize` calls it; you do not need to.

### `BOT:OnProfile (me)`

A hook, called once from `Initialize` after `SetupProfile` and before anything is built
from the profile. Change this bot's own values here.

```lua
function BOT:OnProfile (me)
	self.LocomotionDefaults.RunSpeed = math.random (360, 420)
end
```

## Behaviour

| Name | Default | |
|---|---|---|
| `BOT.Behavior` | `"NextBotPlayer"` | The name, in [`action_registry`](action-registry.md), of the action at the root of the bot's behaviour |
| `BOT.ROOT` | the `"NextBotPlayer"` class | The root action class itself, for a class that wants to call its hooks through |

The root action `"NextBotPlayer"` does three things: each update it sets the bot's pace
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

### `BOT:GetInitialAction (me)`

A hook. **Returns** the first action the bot runs, contained under its root, or `nil` for
none (the default).

```lua
function BOT:GetInitialAction (me) return Action ("GuardPatrol"):New () end
```

### `BOT:GetRootAction (me)`

**Returns** a new instance of the bot's root action (`action_registry.New (self.Behavior)`).
Override it when the root takes more than a name to make, or return `nil` when the
gamemode inserts each life's tree itself.

### `BOT:GetResponder (me)`

A hook. **Returns** the responder the bot equips, or `nil` for none (the default): the first
action of an optional second tree that runs beside the main one, after it, each update, and
hears the engine's events after it (legs, as Left 4 Dead 2's survivors have). `Initialize`
gives it to the engine with [`engine.InsertGroup`](engine.md).

### `BOT:GetDesiredSpeed (me)`

**Returns** how fast the bot wants to go now, in units a second. The default is `RunSpeed`
while `self.state.loco.running` is true (it is from each spawn), else `WalkSpeed`.

```lua
function BOT:GetDesiredSpeed (me)
	local profile = self.LocomotionDefaults
	return me:Health () < 30 and profile.RunSpeed or profile.WalkSpeed
end
```

## Setup and life

### `BOT:Initialize (me)`

Called once, by [`nextbot2.player.Attach`](player.md#nextbot2playerattach-ply-name). It sets
up the profile (`SetupProfile`, `OnProfile`), makes `self.state`, begins a life (`Reset`),
connects its components to the engine (`SetupComponents`), and puts its root action and
the responder it equips, if any (`GetResponder`), in the engine's behaviour. A class with more to build calls this through first:

```lua
function BOT:Initialize (me)
	Base.Initialize (self, me)
	self.state.patrol = { index = 1 }
end
```

The engine is always bound here: where it is not, no bot player is made
([`nextbot2.player.Refused`](player.md#nextbot2playerrefused)), so a class need not check.

### `BOT:Reset (me)`

Begins a life again: fresh `self.state.life`, `loco`, `body`, `vision` and `input`, and a
full battery made from `BatteryDefaults`. Called by `Initialize` and by `OnSpawn`.

### The state tables

| Field | Holds |
|---|---|
| `self.state.life` | `alive` |
| `self.state.loco` | `running`, `goal` (where it is going, or `nil`), `pace` (set by the root), `speed`, `jump` (a jump asked for) |
| `self.state.body` | `aim` (what it aims at, with `expires`), `face`, `posture`, `onTarget` |
| `self.state.vision` | The vision component's own |
| `self.state.input` | `held` (a mask of keys its commands hold), `impulse`, `given` (a user command given by `SetUserCmd`) |
| `self.state.battery` | Its battery |
| `self.state.components` | Its components: `of [kind]`, `refused [kind]` |

### Life

| Name | |
|---|---|
| `BOT:IsAlive (me)` | Whether the player is alive (`me:Alive ()`) |
| `BOT:IsDead (me)` | The opposite of `IsAlive` |
| `BOT:IsDown (me)` | Always `false` here; a class with a downed state answers it |
| `BOT:OnSpawn (me)` | A life begins (`PlayerSpawn`). The base calls `Reset`; call it through |
| `BOT:OnInjured (me, dmg)` | Hurt, before the damage is taken (`EntityTakeDamage`). The base remembers the attacker in `self.state.attacker`; call it through |
| `BOT:OnKilled (me, dmg)` | Dead (`DoPlayerDeath`). The base ends the life, lets go of where it was going and aiming, then calls `OnDeath`; override `OnDeath` rather than this |
| `BOT:OnDeath (me, dmg)` | A hook: the bot died. Empty by default |
| `BOT:OnHurt (me, attacker, healthLeft, damage)` | A hook, after the game applied damage it let through (`PlayerHurt`) |
| `BOT:OnDied (me, inflictor, attacker)` | A hook, among the game's death hooks (`PlayerDeath`) |
| `BOT:OnRemove (me)` | The player is leaving the game: what its root holds is ended now. Call it through |
| `BOT:OnStuck (me)` | A hook: the engine reported the bot stuck. Empty by default |

### Battery

| Name | |
|---|---|
| `BOT:GetBattery (me)` | **Returns** its battery ([nextbot2.behavior.battery](behavior.md#nextbot2behaviorbattery)) |
| `BOT:IsExhausted (me)` | **Returns** whether its battery is spent and not yet recovered. While it is, the root holds the bot to its walk and answers `ShouldRetreat` with yes |
| `BOT:SpendBattery (me, cost, scale)` | Draws a cost from its battery: `cost` is a `BatteryDefaults` name (`"SprintCost"`) or an amount, multiplied by `scale` (default 1). **Returns** what it spent |
| `BOT:RewardBattery (me, reward)` | Gives charge back: `reward` is a `BatteryDefaults` name (`"ManeuverReward"`) or an amount |

```lua
if not self:IsExhausted (me) then self:SpendBattery (me, 15) end
```

## Console commands

### `BOT:RunCommand (me, text)`

Runs a line of console commands as the bot, as if its client had typed them. Commands are
split at semicolons and line ends outside double quotes
([`nextbot2.player.commands.Parse`](usercmd.md#nextbot2playercommands)).

```lua
controller:RunCommand (me, 'say "On my way"; +duck')
```

### `BOT:ClientCommand (me, name, args, argStr)`

Runs one console command as the bot. In order, the first that takes it wins:

1. the class's `OnCommand` hook;
2. a held key: `+name` holds the button `name` and `-name` lets it go (names from
   [`usercmd.BUTTONS`](usercmd.md#nextbot2playerusercmdbuttons)); held keys are pressed in
   every user command until let go;
3. a player's own commands: `say`, `say_team`, `kill`, `use <weapon class>`,
   `impulse <number>`;
4. a Lua console command (`concommand.Run`).

**Returns** whether anything ran it.

### `BOT:OnCommand (me, name, args, argStr)`

A hook, asked first for every command. **Return** `true` when the class handled it.

```lua
function BOT:OnCommand (me, name, args, argStr)
	if name ~= "patrol" then return end
	self.state.patrol.index = tonumber (args [1]) or 1
	return true
end
```

## The user command

Each tick the game asks every player for a user command (GMod's `StartCommand` hook). For a
bot this class builds it.

### `BOT:StartCommand (me, cmd)`

Called each tick with the engine's `CUserCmd`. It takes the command given by `SetUserCmd`
if there is one (once), else what `ComposeUserCmd` returns; adds the keys its console
commands hold and any impulse asked; lets `OnUserCmd` replace it; writes it onto `cmd`; and
selects the weapon it names. While its kept move drives it (see [Moves](#moves)), the keys
are the engine's and it writes nothing. You rarely override this.

When a drive ended with the bot held on a ladder, jump is pressed over what `OnUserCmd`
returns until the ladder lets it go ([`engine.LettingGoOfLadder`](engine.md#bot-players)).
GMod's ladders hold a player for as long as its ladder is set, and only the jump key clears
it, so a bot left there by its drive would otherwise stay there.

### `BOT:SetUserCmd (me, fields)`

Gives the bot the user command it presses at its next tick, in place of what it would
compose. `fields` is a table as [`usercmd.New`](usercmd.md#nextbot2playerusercmdnew-fields)
takes, parsed now.

**Errors** now when `fields` is not a valid user command.

```lua
controller:SetUserCmd (me, { buttons = { "attack" }, pitch = 0, yaw = 90 })
```

It lasts one tick. To hold a key, run `+attack` through `RunCommand` instead.

### `BOT:ComposeUserCmd (me)`

**Returns** the user command the bot's state means: moving toward `self.state.loco.goal`
at its pace, eyes where its body aims (else along its way), a jump when one was asked,
ducking while its body's posture is crouched. A goal it has reached is cleared.

Override it for a class that composes its own keys from scratch.

### `BOT:OnUserCmd (me, command)`

A hook with the last word on each tick's command. **Return** another user command to
replace it, or `nil` to keep it.

```lua
local Usercmd = nextbot2.player.usercmd

-- this bot always holds its walk key
function BOT:OnUserCmd (me, command)
	return Usercmd.With (command, Usercmd.BUTTONS.walk)
end
```

### `BOT:GetLookTarget (me, now)`

**Returns** the point the bot looks at this tick and whether to look level, or `nil`: what
its body aims at while that has not expired, else the way its body was last turned.

## Components

A bot player's locomotion, body and vision components answer the engine from Lua tables
([the components of nextbot2.player](player.md#components)).

| Name | |
|---|---|
| `BOT:ComponentClass (me, kind)` | **Returns** the table the class's component of `kind` (`"locomotion"`, `"body"` or `"vision"`) answers from, or `nil` to leave the engine's own component. The base returns `nextbot2.player.COMPONENTS [kind]` |
| `BOT:GetComponent (me, kind)` | **Returns** this bot's own component of `kind`, a table reading through to its class's, or `nil` when its class has none |
| `BOT:SetupComponents (me, engine)` | Gives each kind's table to the engine (`engine.OverrideComponent`). Where the binary cannot override a kind, `self.state.components.refused [kind]` says why and the component is reached from Lua alone. Called by `Initialize` |
| `BOT:Think (me)` | A hook, every tick. Empty by default |
| `BOT:BodyUpdate (me)` | A hook, every tick after `Think`. Empty by default |

## Moves

The [core contract](contract.md)'s move intents, as a `base_nextbot2` entity's `me:FollowPath`
([nextbot2.locomotion.move](locomotion.md#nextbot2locomotionmove)), as methods of the input
controller. A behaviour asks once; each tick the input controller searches for the path, drives
the engine's follower along it and tells the behaviours how the move ended:
`OnMoveToSuccess (me, move)`, or `OnMoveToFailure (me, move, reason)` with `FAIL_NO_PATH_EXISTS`
(no way there) or `FAIL_STUCK` (the follower let the path go short of it, or the drive gave it up
after the bot was stuck on the way for 3 s). A move replaced,
stopped or ended by a death is told nothing.

This is opt-in. A class that drives its own paths (`nextbot2.engine.Drive`, as `nextbot_walker`
does) keeps doing so, but must not use both at once: they share one drive.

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

| Name | |
|---|---|
| `BOT:FollowPath (me, goal[, how])` | Keeps a move to `goal` (a Vector or an entity). `how`: `tolerance`, `route` (a name in `BOT.Routes`). **Returns** the move; asked again with the same goal and route, the move under way. The engine's follower decides arrival, by the path's goal tolerance: `tolerance` where given, else the mode's (`follow`'s 20) |
| `BOT:ChasePath (me, target[, how])` | Keeps a chase of `target`, laid again once it has moved `BOT.CHASE_DRIFT` units, at most every `BOT.CHASE_REPLAN` seconds |
| `BOT:PrecisePath (me, goal[, how])` | Keeps a precise move: its path is laid to the `precise` mode's goal tolerance (4) and lookahead (16), or `how.tolerance`. A bot player keeps one path a life, laid to each move's mode as the move is laid |
| `BOT:StopMoving (me)` | Ends the kept move quietly and lets its drive go |
| `BOT:GetMove (me)` | **Returns** the kept move, or `nil` |
| `BOT:IsMoving (me)` | **Returns** whether the player is moving across the ground (a fall straight down is not) |
| `BOT:HasArrivedAt (me, goal, within)` | **Returns** whether it has come within `within` units of `goal` across the ground, `goal` no further under its feet than its hull's height: the rule both bodies arrive by (`nextbot2.locomotion.move.Arrived`) |
| `BOT:DistanceTo (me, target)` | **Returns** its distance to a Vector or an entity |
| `BOT:FaceTowards (me, target)` | Turns its body toward a Vector or an entity, at its next command, where it aims at nothing |
| `BOT:UpdateMove (me)` | Steps the kept move; called by NextBot2 each tick before `Think`. Gives the engine `GetBodyMeasures` once a life, searches by `ComputePath` (asked again the next tick where the budget is spent), drives the follower, and settles the move from `nextbot2.engine.PathOutcome` |
| `BOT.Routes` | `{ default = true }`: the route names its moves take. A move naming another is refused |
| `BOT:GetPathSpec (me, route)` | **Returns** the spec a move's path is priced by, for `route`: by default the walker's jump and drop and its clearance. Override to price a route your own way (a pricer's handle, rooms). `fit` is set after it |
| `BOT:NewPath (me)` | **Returns** the path follower its moves are laid on: `Path ("follow")` |
| `BOT:PathClearance (me)` | **Returns** its host's clearance handle for its hull (`nextbot2.host`) |
| `BOT.CHASE_REPLAN` | `0.5`: the fewest seconds between a chase's searches |
| `BOT.CHASE_DRIFT` | `64`: how far a chased target moves before the chase is laid again |
| `BOT.DrivePan` | `{ frequency = 2, damping = 1, pursuit = 1 }`: how its drive pans its eyes along its way, the `pan` that `engine.Drive` requires of its orders |

How near the engine's follower stands it, measured on GMod's linux64 dedicated server
(gm_construct, `run_srcds_smoke_linux.sh SERVER 150 precise_stand_smoke.lua`, 2026-12-17): a
`nextbot_walker` sent from a spawn point to three level goals, in three runs. As the move settled
it stood 1.5 to 2.7 units from a precise goal (tolerance 4), 12.8 to 17.3 from a followed one (20),
and 42.3 to 44.9 from a precise goal with `how.tolerance` 48. Its drive let go, it coasts on: a
second later it stood 5.7 to 8.2 units from the precise goal. With the follow mode's calibration
put in a precise move's place, it settled 12.8 to 17.3 units away.

## Enemies, sight and relations

The [core contract](contract.md)'s, as a `base_nextbot2` entity's with the player as `me`. A bot
player's vision is its class's choice. A class that sets `BOT.Vision` is given one at spawn through
[nextbot2.vision](vision.md)'s `Vision`, by the same defaults as an entity's (hostile by its
own relations, liking whoever shares a faction) with the class's keys over them. It is kept as the
input controller's `vision`, made once a bot and reset each life after; the class looks with it
(`vision:Look ()`) and reads its events (`vision:Events ()`) as it chooses. A class that sets no
sight, `nextbot_walker` among them, has no vision and pays nothing for one, so it has no enemy and
sees nothing. Its relations are its own, kept on the input controller across its lives, and its
vision joins and leaves the same factions.

| Name | |
|---|---|
| `BOT.Vision` | `nil`: the class's own vision, as `ENT.Vision`. A class that sets it (the keys of `nextbot2.vision.Vision`) is given a vision at spawn |
| `BOT:GetEnemy (me)` | **Returns** the enemy its vision has settled on while it is there; `nil` without a vision |
| `BOT:HasEnemy (me)` | **Returns** whether `GetEnemy` answers an enemy |
| `BOT:CanSeeEntity (me, ent)` | **Returns** whether `ent` was in sight at its vision's last look; `false` without a vision |
| `BOT:JoinFaction (me, faction)` | Puts it in a faction, once, and its vision too. Bots sharing a faction like each other |
| `BOT:LeaveFaction (me, faction)` | Takes it out of a faction it joined, and its vision too |
| `BOT:GetFactions (me)` | **Returns** the factions it is in: its mode's for a player (the host's `PlayerFactions`, where it has one), then those it joined, each once. Every vision reads this of it (`nextbot2.vision.Factions`) |
| `BOT:GetDisposition (me, other)` | **Returns** how it regards `other`, and a priority of 0: `D_LI` where they share a faction, else `NextBotDefaults.DefaultRelationship` (`D_NU` where unset) |

## Spatial queries

`base_nextbot2`'s ([Spatial queries](base-nextbot2.md#spatial-queries)) with the player as `me`,
priced by `GetPathSpec` for the route and the annotations binding the bot. The same limits hold
([in full](world.md#limits)): no ladders, and each query a walk of its own outside the path
budget.

| Name | |
|---|---|
| `BOT:CanReach (me, goal[, route])` | **Returns** whether it can walk to `goal` |
| `BOT:GetTravelDistance (me, goal[, route])` | **Returns** the walk's cost to `goal`, or `nil` |
| `BOT:GetReachableAreas (me, range[, route])` | **Returns** area id → cost, of every area within `range` |
| `BOT:GetNearestReachableArea (me, goal[, range[, route]])` | **Returns** the area it reaches nearest `goal`, its cost and how far; or `nil` |
| `BOT:GetTravelSpec (me[, route])` | **Returns** the spec its queries are priced by: `GetPathSpec`'s, with `annotations` |
| `BOT:GetPaths (me)` | **Returns** every path it follows, `{ path, owner }`s: its kept move's (`"locomotion"`), then each action's `self.path` on its stacks ([the convention](action.md#the-paths-a-bot-follows)) |

## Paths

| Name | |
|---|---|
| `BOT:ComputePath (me, path, goal, spec)` | Computes `path` (a `PathFollower`) to `goal` with the engine's search, priced by `spec`, under the budget every bot's searches share in a tick (`Path.ComputeBudgeted`). **Returns** whether it found the goal, or `nil` when the tick's budget is spent (ask again next tick). A search being watched by the debug layer is reported through the `OnPathComputed` hook |
| `BOT:GetBodyMeasures (me)` | **Returns** what the engine is told of the bot's legs and hull: `stepHeight`, `maxJumpHeight`, `deathDropHeight`, `hullWidth`, `standHeight`, `crouchHeight`, `solidMask`, `climbs`, `jumpsGaps`, read from the player and its profile. Given to `nextbot2.engine.SetBodyMeasures` |
| `BOT:GetPricedAnnotations (me)` | **Returns** the map's path annotations that apply to this bot, as a path's cost reads them, or `nil` where there are none |

See [nextbot2.locomotion](locomotion.md#walking-a-bot-player-with-the-engines-follower)
for how a bot player is walked along a path.

## Other hooks

Empty by default. Each is `base_nextbot2`'s hook of the same name, handed the player
first. Nothing in `base_nextbot_player` itself calls the enemy and sight hooks: they are
there for a class, or the code driving its vision, to call.

| Name | |
|---|---|
| `BOT:OnNewEnemy (me, enemy)` | It settled on an enemy, having had none |
| `BOT:OnEnemyChange (me, old, new)` | Its enemy changed |
| `BOT:OnLastEnemy (me, enemy)` | It lost its last enemy |
| `BOT:OnSpotted (me, ent)` | It caught sight of `ent` |
| `BOT:OnLost (me, ent)` | It lost sight of `ent` |
| `BOT:GetAnimation (me)` | Returns `nil` by default |
| `BOT:IsIgnoring (me, ent)` | Whether its vision pays `ent` no heed. `nil` leaves it to the component |

## Debugging

| Name | |
|---|---|
| `BOT:DebugStack (me)` | **Returns** the class name and the stack of actions the debug layer shows for the bot: the engine's own when it holds any, else one frame named by `self.DebugBehavior` or the class |
| `BOT:DebugWatch (me, log)` | Has the debug layer's `log` told each change to the bot's stack |
| `BOT:DebugBehaviorChanged (me, from, to)` | Tells a watching log that the class's own named behaviour changed from `from` to `to` |

## Notes

- `BOT:OnKilled` clears `self.state.loco.goal` and `self.state.body.aim`, so a bot does not
  resume its last errand when it respawns.
