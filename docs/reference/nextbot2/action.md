# nextbot2.behavior.action

**Realm:** server · **Source:** `lua/nextbot2/behavior/action.lua`

An **action** is one behaviour of a bot: a class of hooks the engine calls. Actions are
TF2's and Left 4 Dead 2's NextBot `Action<Actor>`: the engine starts an action, updates it,
suspends it for another, resumes it, and ends it, and it walks events and queries through
the actions a bot is running.

This module makes action classes, and holds the results and answers their hooks return.

## Writing an action

```lua
local Patrol = Action ("GuardPatrol", "Action")

-- fields given to New are the instance's own
function Patrol:OnStart (me, priorAction)
	self.at = 1
	return self:Continue ()
end

function Patrol:Update (me, interval)
	-- the move its locomotion keeps: asked again for the same point, the move under way
	me:FollowPath (self.points [self.at])
	return self:Continue ()
end

function Patrol:OnMoveToSuccess (me, move)
	self.at = self.at % #self.points + 1
	return self:TryContinue ()
end

function Patrol:OnEnd (me, nextAction) end

-- made with its fields, and handed to the bot as its first behaviour
function ENT:GetInitialAction ()
	return Patrol:New ({ points = { Vector (0, 0, 0), Vector (512, 0, 0) } })
end
```

Each hook is called with the action as `self`, then `me`, then what the hook is told. `me`
is whatever the action was inserted for: the entity on a `base_nextbot2` bot, the player on
a bot player.

### The life of an action

| Hook | Called | Returns |
|---|---|---|
| `OnStart (me, priorAction)` | Once, when the action becomes the running one | a result |
| `Update (me, interval)` | Every update while it is the running one; `interval` is the seconds since the last | a result |
| `OnEnd (me, nextAction)` | Once, when it is over | nothing |
| `OnSuspend (me, interruptingAction)` | When another action is put on top of it | a result |
| `OnResume (me, interruptingAction)` | When the action on top of it is done | a result |
| `InitialContainedAction (me)` | Once, as it starts: the child action it contains | an action, or `nil` |

Every hook has a default (continue; no child), so define only the ones you need.

### Results

`OnStart`, `Update`, `OnSuspend` and `OnResume` return one of these, made by a method of
the action:

| Result | Meaning |
|---|---|
| `self:Continue ()` | Keep running |
| `self:ChangeTo (action, reason)` | End this action and start `action` in its place |
| `self:SuspendFor (action, reason)` | Put `action` on top of this one; this one resumes when `action` is done |
| `self:Done (reason)` | This action is over; the one buried under it resumes |

`reason` is a short string shown by the debug layer. Give one: it is what you read when
working out why a bot changed its mind.

```lua
function Patrol:Update (me, interval)
	if me:HasEnemy () then return self:SuspendFor (Fight:New (), "Saw an enemy") end
	return self:Continue ()
end
```

### Events

An event is something that happened to the bot. An action hears one by defining a hook of
its name, and returns a **Try result**: the same four outcomes, as a request with a
priority, which the engine applies at the next update. The innermost running action hears
an event first; actions buried under it hear it after.

| Try result | |
|---|---|
| `self:TryContinue (priority)` | No change |
| `self:TryChangeTo (action, priority, reason)` | Ask to change to `action` |
| `self:TrySuspendFor (action, priority, reason)` | Ask to suspend for `action` |
| `self:TryDone (priority, reason)` | Ask to be done |
| `self:TryToSustain (priority, reason)` | Ask that nothing replace this action |

`priority` is `RESULT_TRY` (the default), `RESULT_IMPORTANT` or `RESULT_CRITICAL`. When
several actions answer one event, the higher priority wins.

```lua
function Patrol:OnInjured (me)
	return self:TrySuspendFor (TakeCover:New (), Action.RESULT_IMPORTANT, "Hit")
end
```

Which events arrive:

| Event | Hook arguments after `me` | Sent by |
|---|---|---|
| `OnInjured` | none | the engine |
| `OnStuck` | none | the engine |
| `OnCommandString` | `command` (string) | the engine (`nb_command`, `nextbot2.engine.Command`) |
| `OnMoveToSuccess` | none | the engine |
| `OnMoveToFailure` | `reason` (number) | the engine |
| `OnPickUp` | `item`, `giver` | the engine |
| `OnDrop` | `item` | the engine |
| any name | whatever was sent | Lua: `nextbot2.engine.Event (bot, name, ...)` |

The names in [`nextbot2.behavior.EVENTS`](behavior.md#nextbot2behavior) (`OnSight`,
`OnLostSight`, `OnContact`, `OnOtherKilled`, ...) are a vocabulary for the last row: the
engine does not send them to actions, and `base_nextbot2` does not either. The gamemode or
the bot's class sends them, with whatever arguments it chooses:

```lua
function ENT:OnSpotted (ent)
	nextbot2.engine.Event (self, "OnSight", ent)
end

function Patrol:OnSight (me, ent)
	return self:TrySuspendFor (Investigate:New ({ target = ent }), Action.RESULT_TRY, "Saw something")
end
```

!!! note "An entity's own hooks are separate"
    On a `base_nextbot2` entity the `NEXTBOT` hooks (`ENT:OnInjured (dmg)`,
    `ENT:OnKilled (dmg)`, `ENT:OnContact (ent)`, ...) still fire on the entity, with their
    usual arguments. The action hooks above are in addition to them, and the action's
    `OnInjured` is not given the damage info.

### Queries

A query is a question asked of a bot's actions. It is walked from the innermost running
action outward, and the first action that answers decides. A query hook returns
`Action.ANSWER_YES` or `Action.ANSWER_NO`; returning nothing leaves the question to the next
action out.

```lua
function TakeCover:ShouldRetreat (me) return Action.ANSWER_YES end
```

Ask one with `nextbot2.engine.Query (bot, name, ...)`, which returns the first answer or
`nil`. The engine itself asks `ShouldPickUp (me, item)`, `ShouldHurry`, `ShouldRetreat`,
`ShouldAttack (me, them, pos)` and `IsHindrance (me, blocker)` of Lua actions. `ShouldAttack`
is given the entity the bot knows (`nil` once it is gone) and where it was last known. Only
`ANSWER_YES` and `ANSWER_NO` count as answers to the engine: any other value is no opinion. The names NextBot2 uses are in
[`nextbot2.behavior.QUERIES`](behavior.md#nextbot2behavior). Inside an action,
`self:QueryBelow (me, name, ...)` asks the actions buried under this one.

### Reading the stack

| Method | Returns |
|---|---|
| `self:GetName ()` | The action's name |
| `self:GetActiveChildAction ()` | The action it contains, if any |
| `self:GetParentAction ()` | The action containing it |
| `self:GetActionBuriedUnderMe ()` | The action it is suspended over |
| `self:IsSuspended ()` | Whether something is on top of it |

These, the results and the Try results come from foundation's `generator.state_chart`,
which every action class derives from.

## `Action (name, derived)`

Finds a class of action by its name, or makes one. `Action` is a global, and this module
itself: `Action.ANSWER_YES` is `nextbot2.behavior.action.ANSWER_YES`.

| Parameter | Type | |
|---|---|---|
| `name` | string | The class's name |
| `derived` | string or `nil` | The name of the class a new one derives from: `"Action"`, the root, or any registered action's. Without it nothing is made: the class called `name` is looked up |

**Returns** the class.

**Errors** when `name` is looked up and no action has it; and, making a class, where
[`Extend`](#nextbot2behavioractionextend-name-base) does.

```lua
local Patrol = Action ("GuardPatrol", "Action")        -- a new action
local Night  = Action ("GuardNightPatrol", "GuardPatrol") -- one deriving from it

function ENT:GetInitialAction ()
	return Action ("GuardPatrol"):New ()               -- the one registered by that name
end
```

A class found is kept by its name, so a lookup after the first is one table read: call it
where you need the class. A file loaded again refills the same class, so what was kept is
never out of date.

<!-- reference: module nextbot2.behavior.action lua/nextbot2/behavior/action.lua -->

## Making classes

### `nextbot2.behavior.action.Extend (name, base)`

Makes a class of action and registers it in [`action_registry`](action-registry.md).
[`Action (name, derived)`](#action-name-derived) is the short way to call it.

| Parameter | Type | |
|---|---|---|
| `name` | string | The class's name: what the engine's stack and the debug layer show. One name is one class, server-wide |
| `base` | string or `nil` | The name of the class it derives from; `nil` derives from the root, `"Action"` |

**Returns** the class. Define its hooks on what is returned.

**Errors** when the name is already registered from another file or with another base.

The class is recorded as belonging to the file that called `Extend`. Loading that file
again refills the same class in place, so live bots pick up the new hooks.

```lua
local Fight = Action.Extend ("GuardFight")
local Melee = Action.Extend ("GuardMelee", "GuardFight")
```

Make an instance with `Class:New (fields)`: `fields`, a table, becomes the instance's own
fields. A class may define `Init (fields)` to do more.

### `nextbot2.behavior.action.Monitor (name, contains)`

Makes a *monitor*: an action that holds a state and contains one child action, chosen from
that state. It is the shape of TF2's `CTFBot...Monitor` actions.

| Parameter | Type | |
|---|---|---|
| `name` | string | |
| `contains` | function | `contains (state)` → the action it contains |

**Returns** the class. Make one with `Class:New (state)`; the state is `self.state`. Its own
`Update` is where it changes what it contains when the state changes.

A monitor class is **not registered** in `action_registry`. Register it yourself with
`action_registry.Register (name, class)` when something must find it by name.

```lua
local Watch = Action.Monitor ("GuardWatch", function (state)
	return state.alarmed and Search:New () or Patrol:New ({ points = state.points })
end)

-- state is whatever the monitor watches; here a table the entity keeps
function ENT:GetInitialAction () return Watch:New (self.GuardState) end
```

### `nextbot2.behavior.action.Passthrough (name, contains)`

The same as `Monitor`, with the class's `passthrough` field set to `true`, which the debug
layer reads to leave it out of its display.

### `nextbot2.behavior.action.HoldsLegs (class)`

Wraps a class so that it holds the bot's legs still while it runs. Use it for a main-tree
action that moves or poses the body itself (a taunt, working on something) on a bot that
has a legs tree, so the legs do not walk the body away.

**Returns** `class`, with its `OnStart`, `OnEnd`, `OnSuspend` and `OnResume` wrapped: it
holds the legs from its start to its end, lets them go while something suspends it, and
holds them again as it resumes. The class's own four hooks run after.

```lua
local Taunt = Action.HoldsLegs (Action.Extend ("GuardTaunt"))
```

It works by sending the events named in `LEGS_HOLD` and `LEGS_RELEASE` (below) through
`nextbot2.engine.Event`. A class can send them itself with `self:HoldLegs (me)` and
`self:ReleaseLegs (me)`.

### `nextbot2.behavior.action.Registered ()`

**Returns** an object over `action_registry` with three methods: `Get (name)` (an unknown
name is an error), `Has (name)` and `Names ()` (sorted). It exists for code that wants to
be handed "the set of registered behaviours" as one value.

## Constants

| Name | Value | |
|---|---|---|
| `CONTINUE` | `0` | The kinds of result, as numbers. Prefer the methods (`self:Continue ()`) |
| `CHANGE_TO` | `1` | |
| `SUSPEND_FOR` | `2` | |
| `DONE` | `3` | |
| `SUSTAIN` | `4` | |
| `RESULT_TRY` | `1` | The priorities of a Try result |
| `RESULT_IMPORTANT` | `2` | |
| `RESULT_CRITICAL` | `3` | |
| `ANSWER_NO` | `0` | A query's answers |
| `ANSWER_YES` | `1` | |
| `ANSWER_UNDEFINED` | `2` | "No answer": the same as returning nothing |
| `INHERITED_HOOKS` | a list | The hooks every action inherits without defining them (`OnStart`, `Update`, `OnEnd`, `OnSuspend`, `OnResume`, `InitialContainedAction`). The engine is told these defaults, so a class that defines no `Update` costs no call into Lua each update |
| `LEGS_HOLD` | `"OnLegsHold"` | The event a main-tree action sends to hold the legs |
| `LEGS_RELEASE` | `"OnLegsRelease"` | The event that lets them go |

## For code that runs behaviours

These are used by the bases and by gamemode code that drives a bot's behaviour. A class of
bot rarely needs them.

### `nextbot2.behavior.action.DebugNpc (ent, stack, groupStack)`

Makes the object the debug layer reads a bot's running actions through.

| Parameter | Type | |
|---|---|---|
| `ent` | Entity | The bot |
| `stack` | function | `stack (ent)` → its actions (`nextbot2.engine.Stack`) |
| `groupStack` | function or `nil` | `groupStack (ent)` → the actions of its legs tree (`nextbot2.engine.GroupStack`) |

**Returns** an object with `Stack ()` (the bot's class name and its frames) and
`Watch (log)` (has `log:Event (text)` told each time the stack's shape changes; the engine
announces nothing, so a change is noticed when `Stack` is next called).

### The paths a bot follows

By convention an action that follows a path of its own, apart from its locomotion's move, keeps it
in `self.path`. Nothing enforces it; it is how the bodies' `GetPaths` and the debug layer find
it: each frame of `nextbot2.engine.Stack` carries its action's Lua table. A path is a Lua table or
the engine's `PathFollower`, which GMod's `type` names `"PathFollower"`; any other value is left
out.

```lua
function Flank:OnStart (me)
	self.path = Path ("Follow")
	self.path:Compute (me, self.spot)
end
```

### `nextbot2.behavior.action.Paths (frames[, own])`

**Returns** the paths over `frames` (as `nextbot2.engine.Stack` gives them), each
`{ path, owner }`: `own` first, as `"locomotion"`, then each frame's `action.path` under its
frame's name, outermost first. A path not valid, not a table, or already listed is left out.

### `nextbot2.behavior.action.PathsOf (bot[, own])`

`Paths` over the bot's main stack and its legs' (`Stack`, `GroupStack`); with no engine bound,
`own` alone. What `ENT:GetPaths` and `BOT:GetPaths` return.

### `nextbot2.behavior.action.EngineBehavior (ent, initial, me, kind, engine, paced)`

Makes an object that runs `initial` on the engine for `ent` and answers the methods
foundation's statechart root does, so code written for that chart runs on the engine
unchanged: `Start ()`, `Update (_, interval)`, `Event (_, name, ...)`, `Query (_, name, ...)`,
`Destroy ()`, `Watch (log)`, `Stack ()`, `IsEmpty ()` and `Describe ()`.

| Parameter | Type | |
|---|---|---|
| `ent` | Entity | The bot |
| `initial` | action | Its first action |
| `me` | any | What its actions are handed as `me` |
| `kind` | string | A name for it |
| `engine` | table | `nextbot2.engine` |
| `paced` | boolean | Whether its main tree runs only when `Update` is called (`engine.SetManualUpdate`), not on the engine's own turn |

### `nextbot2.behavior.action.EngineBehaviorFor (ent, me, engine, paced)`

**Returns** a function `(initial, kind)` that makes an `EngineBehavior` for `ent`, or `nil`
where the engine is not bound.

## Notes

- Action names are global. `Extend` refuses a name another file already registered, so
  prefix names with your addon or entity.
- A registered class that leaves one of its family's required hooks unanswered is refused
  when an instance is made; see
  [`action_registry.Responders`](action-registry.md#action_registryresponders-name-events-owner).
- The same classes run without the engine on foundation's `generator.state_chart`
  `Behavior`, which is how they are tested outside the game.
