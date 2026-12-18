# action_registry

**Realm:** server · **Source:** `lua/includes/modules/action_registry.lua`

The registry of action classes, by name. It is a global module, loaded with
`require ("action_registry")` by NextBot2 on the server, in the way GMod's `player_manager`
holds player classes.

An entity or actor class names the actions it runs (`ENT.Behavior`, `BOT.Behavior`), and the
registry makes instances of them. Registering by name is also what makes live reloading
work: registering a name again refills the same class table in place, so every class
deriving from it, and every actor running it, reads the new hooks.

Most code registers through
[`nextbot2.behavior.action.Extend`](action.md#nextbot2behavioractionextend-name-base), which
calls `Register` for you. Use the registry directly to derive from a base's root action, to
make an instance by name, or to declare a family's required hooks.

```lua
-- derive from base_nextbot2's root action, and name the result as this entity's root
local Base = action_registry.Get ("NextBot2")
local Root = action_registry.Register ("GuardRoot", {}, "NextBot2")

function Root:Update (me, interval)
	Base.Update (self, me, interval)
	return self:Continue ()
end

ENT.Behavior = "GuardRoot"
```

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the page
shows only the overview and the examples.

<!-- reference: module action_registry lua/includes/modules/action_registry.lua -->

## Registering and making

### `action_registry.Register (name, class, base, owner)`

<!-- reference: entry action_registry.Register -->

Classes can be registered in any order. Register first, then define the hooks on the table it
returns, and keep using that table rather than the one passed in:

```lua
local Fight = action_registry.Register ("GuardFight", {})

function Fight:Update (me, interval) return self:Continue () end
```

### `action_registry.New (name, fields)`

<!-- reference: entry action_registry.New -->

```lua
function ENT:GetInitialAction () return action_registry.New ("GuardFight", { target = self:GetEnemy () }) end
```

### `action_registry.Get (name)`

<!-- reference: entry action_registry.Get -->

### `action_registry.Exists (name)`

<!-- reference: entry action_registry.Exists -->

### `action_registry.BaseOf (name)`

<!-- reference: entry action_registry.BaseOf -->

### `action_registry.GetAll ()`

<!-- reference: entry action_registry.GetAll -->

```lua
for name in pairs (action_registry.GetAll ()) do print (name, action_registry.BaseOf (name)) end
```

### `action_registry.Pending ()`

<!-- reference: entry action_registry.Pending -->

### `action_registry.ROOT`

<!-- reference: entry action_registry.ROOT -->

## Responders: hooks a family must answer

Some events mean something only within a family of actions. The legs' actions, for instance,
must all handle `OnLegsHold` and `OnLegsRelease`, or whichever legs' action happened to be running
would ignore a main-tree action that holds the legs. A family declares such hooks as its
**responders**, and the registry refuses any class in the family that leaves one unanswered, at
load and not at the moment the event arrives.

A class *answers* a responder when it defines the hook itself, or inherits it from a class within
the family: the declaring class, or one deriving from it. A hook inherited from above the family
does not count, as that class knows nothing of the family's state. A family's base that defines no
hook of its own for a responder is *abstract*: instances of it cannot be made, and `Check ()` and
`Unanswered ()` leave it out.

### `action_registry.Responders (name, events, owner)`

<!-- reference: entry action_registry.Responders -->

```lua
local Drone = Action ("DroneBase", "Action")
action_registry.Responders ("DroneBase", { "ShouldFollow" })

local Idle = Action ("DroneIdle", "DroneBase")

-- without this hook, making a DroneIdle is an error naming ShouldFollow
function Idle:ShouldFollow (me) return Action.ANSWER_NO end
```

### `action_registry.Check (name)`

<!-- reference: entry action_registry.Check -->

`New` runs the one-class check the first time a class is made after any registration or
declaration, and NextSoldier runs the whole check once its files have loaded. Running it at the
end of your own load reports a missing hook early:

```lua
if SERVER then action_registry.Check () end
```

### `action_registry.Unanswered ()`

<!-- reference: entry action_registry.Unanswered -->

<!-- reference: rest action_registry -->

## Notes

- A name belongs to the file that first registered it. This is what stops two addons from
  replacing each other's class without a word. It also means a class moved to another file is
  refused when that file loads, for as long as the registry remembers the first file.
- The registry only does the wiring. What `Continue` or `ChangeTo` mean is the root class's,
  described under [nextbot2.behavior.action](action.md#results).
