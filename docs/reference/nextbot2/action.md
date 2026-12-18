# nextbot2.behavior.action

**Realm:** server · **Source:** `lua/nextbot2/behavior/action.lua`

An **action** is one behaviour of an actor: a class of hooks the engine calls. Actions are
TF2's and Left 4 Dead 2's NextBot `Action<Actor>`: the engine starts an action, updates it,
suspends it for another, resumes it, and ends it, and it walks events and queries through
the actions an actor is running.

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
is whatever the action was inserted for: the entity on a `base_nextbot2` NPC, the player on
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
working out why an actor changed its mind.

```lua
function Patrol:Update (me, interval)
	if me:HasEnemy () then return self:SuspendFor (Fight:New (), "Saw an enemy") end
	return self:Continue ()
end
```

### Events

An event is something that happened to the actor. An action hears one by defining a hook of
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
| `OnMoveToSuccess` | `move` | the actor's locomotion, its move settled; the engine, `move` nil |
| `OnMoveToFailure` | `move`, `reason` (number, `FAIL_*`) | the actor's locomotion, its move settled; the engine, `move` nil |
| `OnPickUp` | `item`, `giver` | the engine |
| `OnDrop` | `item` | the engine |
| any name | whatever was sent | Lua: `nextbot2.engine.Event (bot, name, ...)` |

A move event carries the move it settles, the value its intent returned
([`nextbot2.locomotion.move`](locomotion.md#nextbot2locomotionmove)), so an action can tell its own
move from one asked before it. Where the engine's own follower sends it, the move is nil.

The names in [`nextbot2.behavior.EVENTS`](behavior.md#nextbot2behavior) (`OnSight`,
`OnLostSight`, `OnContact`, `OnOtherKilled`, ...) are a vocabulary for the last row: the
engine does not send them to actions, and `base_nextbot2` does not either. The gamemode or
the actor's class sends them, with whatever arguments it chooses:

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

A query is a question asked of an actor's actions. It is walked from the innermost running
action outward, and the first action that answers decides. A query hook returns
`Action.ANSWER_YES` or `Action.ANSWER_NO`; returning nothing leaves the question to the next
action out.

```lua
function TakeCover:ShouldRetreat (me) return Action.ANSWER_YES end
```

Ask one with `nextbot2.engine.Query (bot, name, ...)`, which returns the first answer or
`nil`. The engine itself asks `ShouldPickUp (me, item)`, `ShouldHurry`, `ShouldRetreat`,
`ShouldAttack (me, them, pos)` and `IsHindrance (me, blocker)` of Lua actions. `ShouldAttack`
is given the entity the actor knows (`nil` once it is gone) and where it was last known. Only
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

`Action` is a global, and it is this module itself: `Action.ANSWER_YES` is
`nextbot2.behavior.action.ANSWER_YES`. Called with a name alone, it finds the class registered by
that name, and a name no action has is an error. Called with a second name, it makes a class
deriving from the class of that name, as [`Extend`](#nextbot2behavioractionextend-name-base)
does, with the base always named: `"Action"` is the root.

```lua
local Patrol = Action ("GuardPatrol", "Action")        -- a new action
local Night  = Action ("GuardNightPatrol", "GuardPatrol") -- one deriving from it

function ENT:GetInitialAction ()
	return Action ("GuardPatrol"):New ()               -- the one registered by that name
end
```

A class found is kept by its name, so a lookup after the first is one table read, and it may be
called wherever the class is needed. A file loaded again refills the same class, so what was kept
is never out of date.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the page
shows only the overview and the examples.

<!-- reference: module nextbot2.behavior.action lua/nextbot2/behavior/action.lua -->

## Making classes

### `nextbot2.behavior.action.Extend (name, base)`

<!-- reference: entry nextbot2.behavior.action.Extend -->

[`Action (name, derived)`](#action-name-derived) is the short way to call it. Hooks are defined on
the class it returns:

```lua
local Fight = Action.Extend ("GuardFight")
local Melee = Action.Extend ("GuardMelee", "GuardFight")
```

### `nextbot2.behavior.action.Monitor (name, contains)`

<!-- reference: entry nextbot2.behavior.action.Monitor -->

A monitor is the shape of TF2's `CTFBot...Monitor` actions. Its state is whatever it watches, here
a table the entity keeps:

```lua
local Watch = Action.Monitor ("GuardWatch", function (state)
	return state.alarmed and Search:New () or Patrol:New ({ points = state.points })
end)

function ENT:GetInitialAction () return Watch:New (self.GuardState) end
```

### `nextbot2.behavior.action.Passthrough (name, contains)`

<!-- reference: entry nextbot2.behavior.action.Passthrough -->

### `nextbot2.behavior.action.HoldsLegs (class)`

<!-- reference: entry nextbot2.behavior.action.HoldsLegs -->

It is for an actor that has a legs' tree beside its main one. It works by sending the events named
in `LEGS_HOLD` and `LEGS_RELEASE` through `nextbot2.engine.Event`, and a class can send them itself
with `self:HoldLegs (me)` and `self:ReleaseLegs (me)`.

```lua
local Taunt = Action.HoldsLegs (Action.Extend ("GuardTaunt"))
```

### `nextbot2.behavior.action.Registered ()`

<!-- reference: entry nextbot2.behavior.action.Registered -->

## For code that runs behaviours

The bases use these, and so does gamemode code that drives an actor's behaviour. A class of actor
rarely needs them.

### `nextbot2.behavior.action.DebugNpc (ent, stack, groupStack)`

<!-- reference: entry nextbot2.behavior.action.DebugNpc -->

### The paths an actor follows

By convention, an action that follows a path of its own, apart from its locomotion's move, keeps
it in `self.path`. Nothing enforces it. It is how the bodies' `GetPaths` and the debug layer find
the path, since each frame of `nextbot2.engine.Stack` carries its action's Lua table. A path is
a Lua table or the engine's `PathFollower`, which GMod's `type` names `"PathFollower"`. Any other
value is left out.

```lua
function Flank:OnStart (me)
	self.path = Path ("Follow")
	self.path:Compute (me, self.spot)
end
```

### `nextbot2.behavior.action.Paths (frames, own)`

<!-- reference: entry nextbot2.behavior.action.Paths -->

### `nextbot2.behavior.action.PathsOf (bot, own)`

<!-- reference: entry nextbot2.behavior.action.PathsOf -->

### `nextbot2.behavior.action.EngineBehavior (ent, initial, me, kind, engine, paced)`

<!-- reference: entry nextbot2.behavior.action.EngineBehavior -->

### `nextbot2.behavior.action.EngineBehaviorFor (ent, me, engine, paced)`

<!-- reference: entry nextbot2.behavior.action.EngineBehaviorFor -->

## Constants

<!-- reference: rest nextbot2.behavior.action -->

## The root class

<!-- reference: class nextbot2.behavior.action.Action lua/nextbot2/behavior/action.lua -->

Every action class derives from it, and so every action has its results, its Try results, its
answers and the stack's readers above, which come from foundation's `generator.state_chart`, and
the methods below. A class makes its instances with `Class:New (fields)`:

```lua
local fight = Action ("GuardFight"):New ({ target = enemy })
```

<!-- reference: rest nextbot2.behavior.action.Action -->

## The registered actions

<!-- reference: class nextbot2.behavior.action.Registered lua/nextbot2/behavior/action.lua -->

<!-- reference: rest nextbot2.behavior.action.Registered -->

## The engine's behaviour

<!-- reference: class nextbot2.behavior.action.EngineBehavior lua/nextbot2/behavior/action.lua -->

<!-- reference: rest nextbot2.behavior.action.EngineBehavior -->

## Notes

- Action names are global. `Extend` refuses a name another file already registered, so prefix
  names with your addon or entity.
- A registered class that leaves one of its family's required hooks unanswered is refused when an
  instance is made. See
  [`action_registry.Responders`](action-registry.md#action_registryresponders-name-events-owner).
- The same classes run without the engine on foundation's `generator.state_chart` `Behavior`,
  which is how they are tested outside the game.
