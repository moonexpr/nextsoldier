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
| `BOT.LocomotionDefaults` | `WalkSpeed = 200`, `RunSpeed = 400`, `StepHeight = 18`, `MaxJumpHeight = 58`, `DeathDropHeight = 200` | Its two paces (`CalcDesiredSpeed` chooses between them) and what a path is planned by |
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
| `BOT.Legs` | `nil` | The name of the first action of its legs, the second tree that runs beside the main one, or `nil` for none |
| `BOT.ROOT` | the `"NextBotPlayer"` class | The root action class itself, for a class that wants to call its hooks through |

The root action `"NextBotPlayer"` does three things: each update it sets the bot's pace
(`CalcDesiredSpeed`, held to its walk while its battery is exhausted, a sprint drawing
`SprintCost` a second); it answers the `ShouldRetreat` query with yes while exhausted; and
it contains whatever `InitialAction` returns. It also passes the engine's `nb_command` text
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

### `BOT:InitialAction (me)`

A hook. **Returns** the first action the bot runs, contained under its root, or `nil` for
none (the default).

```lua
function BOT:InitialAction (me) return action_registry.New ("GuardPatrol") end
```

Not run on a server where the engine is not bound.

### `BOT:RootAction (me)`

**Returns** a new instance of the bot's root action (`action_registry.New (self.Behavior)`).
Override it when the root takes more than a name to make, or return `nil` when the
gamemode inserts each life's tree itself.

### `BOT:LegsAction (me)`

**Returns** a new instance of the legs' first action when `BOT.Legs` is set, else `nil`.
Override it when the legs take more than a name.

### `BOT:CalcDesiredSpeed (me)`

**Returns** how fast the bot wants to go now, in units a second. The default is `RunSpeed`
while `self.state.loco.running` is true (it is from each spawn), else `WalkSpeed`.

```lua
function BOT:CalcDesiredSpeed (me)
	local profile = self.LocomotionDefaults
	return me:Health () < 30 and profile.RunSpeed or profile.WalkSpeed
end
```

## Setup and life

### `BOT:Initialize (me)`

Called once, by [`nextbot2.player.Attach`](player.md#nextbot2playerattach-ply-name). It sets
up the profile (`SetupProfile`, `OnProfile`), makes `self.state`, begins a life (`Reset`),
connects its components to the engine (`ActorComponents`), and puts its root action and
legs in the engine's behaviour. A class with more to build calls this through first:

```lua
function BOT:Initialize (me)
	Base.Initialize (self, me)
	self.state.patrol = { index = 1 }
end
```

Where the engine is not bound, `self.state.unbound` is the reason and the root is kept in
`self.state.root` to be run from Lua.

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
| `self.state.actors` | Its component actors: `of [kind]`, `refused [kind]` |
| `self.state.unbound` | Why the engine does not run it, or `nil` |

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
| `BOT:Battery (me)` | **Returns** its battery ([nextbot2.behavior.battery](behavior.md#nextbot2behaviorbattery)) |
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
selects the weapon it names. You rarely override this.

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

### `BOT:LookTarget (me, now)`

**Returns** the point the bot looks at this tick and whether to look level, or `nil`: what
its body aims at while that has not expired, else the way its body was last turned.

## Components

A bot player's locomotion, body and vision components answer the engine from Lua tables
called *actors* ([nextbot2.player.actors](player-actors.md)).

| Name | |
|---|---|
| `BOT:Actor (me, kind)` | **Returns** the actor the class uses for `kind` (`"locomotion"`, `"body"` or `"vision"`), or `nil` to leave the component to itself. The base returns `nextbot2.player.actors.DEFAULTS [kind]` |
| `BOT:ActorOf (me, kind)` | **Returns** this bot's own actor of `kind`, or `nil` when its class has none |
| `BOT:ActorComponents (me, engine)` | Connects each kind's actor to the engine (`engine.Actor`). Where the binary cannot, `self.state.actors.refused [kind]` says why and the actor is driven from Lua alone. Called by `Initialize` |
| `BOT:UpdateUnbound (me, now)` | Where the engine is not bound: starts the root action at the first tick and updates it each tick after. Called from the module's `Think` hook |
| `BOT:Think (me)` | A hook, every tick. Empty by default |
| `BOT:BodyUpdate (me)` | A hook, every tick after `Think`. Empty by default |
| `BOT:BehaveStart (me)` | Kept for parity with `base_nextbot2`. Nothing calls it |
| `BOT:BehaveUpdate (me, interval)` | Kept for parity with `base_nextbot2`. Nothing calls it |

## Paths

| Name | |
|---|---|
| `BOT:ComputePath (me, path, goal, spec)` | Computes `path` (a `PathFollower`) to `goal` with the engine's search, priced by `spec`, under the budget every bot's searches share in a tick (`Path.ComputeBudgeted`). **Returns** whether it found the goal, or `nil` when the tick's budget is spent (ask again next tick). A search being watched by the debug layer is reported through the `OnPathComputed` hook |
| `BOT:BodyMeasures (me)` | **Returns** what the engine is told of the bot's legs and hull: `stepHeight`, `maxJumpHeight`, `deathDropHeight`, `hullWidth`, `standHeight`, `crouchHeight`, `solidMask`, `climbs`, `jumpsGaps`, read from the player and its profile. Given to `nextbot2.engine.Body` |
| `BOT:PricedAnnotations (me)` | **Returns** the map's path annotations that apply to this bot, as a path's cost reads them, or `nil` where there are none |
| `BOT:OnComputePath (me, from, to, ladder)` | A hook kept for parity with `base_nextbot2`; returns `nil` by default. Whether anything calls it for a bot player was not determined from the source |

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
| `BOT:OnUpdateAnimation (me)` | Returns `nil` by default |
| `BOT:IsIgnoring (me, ent)` | Whether its vision pays `ent` no heed. `nil` leaves it to the component |

## Debugging

| Name | |
|---|---|
| `BOT:DebugStack (me)` | **Returns** the class name and the stack of actions the debug layer shows for the bot: the engine's own when it holds any, else one frame named by `self.DebugBehavior` or the class |
| `BOT:DebugWatch (me, log)` | Has the debug layer's `log` told each change to the bot's stack |
| `BOT:DebugBehaviorChanged (me, from, to)` | Tells a watching log that the class's own named behaviour changed from `from` to `to` |

## Notes

- With the engine unbound, a bot is still created and its hooks still fire, but only its
  root action runs (`UpdateUnbound`); the engine's events, queries, legs and
  `InitialAction` are absent.
- `BOT:OnKilled` clears `self.state.loco.goal` and `self.state.body.aim`, so a bot does not
  resume its last errand when it respawns.
