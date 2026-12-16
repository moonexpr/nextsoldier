# action_registry

**Realm:** server · **Source:** `lua/includes/modules/action_registry.lua`

The registry of action classes, by name. It is a global module, loaded with
`require ("action_registry")` by NextBot2 on the server, in the way GMod's `player_manager`
holds player classes.

An entity or bot class names the actions it runs (`ENT.Behavior`, `ENT.Legs`), and the
registry makes instances of them. Registering by name is also what makes live reloading
work: registering a name again refills the same class table in place, so every class
deriving from it, and every bot running it, reads the new hooks.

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

<!-- reference: module action_registry lua/includes/modules/action_registry.lua -->

## Registering and making

### `action_registry.Register (name, class, base, owner)`

Registers `class` under `name`, deriving from the class named `base`.

| Parameter | Type | |
|---|---|---|
| `name` | string | Not empty. What the engine's stack shows |
| `class` | table | The class's hooks. May be empty: define the hooks on what is returned |
| `base` | string or `nil` | The class it derives from. `nil` means `"Action"`, the root |
| `owner` | string or `nil` | The file the name belongs to. Defaults to the calling file. A helper that registers on behalf of other files passes its caller's file |

**Returns** the class: the one table the name keeps. Always use the returned table, not the
one you passed in, since on a reload they differ.

**Errors** when:

- `name` is not a non-empty string, or `class` is not a table;
- the class would derive from itself;
- the name is already registered by another file ("`X` is `a.lua`'s, not `b.lua`'s");
- the name is already registered with a different base.

What registration does to the class: its `__index` is itself (so it is its instances'
metatable), it reads through to its base, it takes the base's metamethods it does not
define (`__tostring`, `__eq`, ...), and it gets `name` (unless it has one) and `ThisClass`,
both the registered name.

Classes can be registered in any order. One whose base is not registered yet waits for it:
`Register` still returns the table and hooks may be defined on it, but `Get` and `New`
refuse the name until the base arrives.

```lua
local Fight = action_registry.Register ("GuardFight", {})

function Fight:Update (me, interval) return self:Continue () end
```

### `action_registry.New (name, fields)`

Makes an instance of the class `name`.

| Parameter | Type | |
|---|---|---|
| `name` | string | A registered class |
| `fields` | table or `nil` | Becomes the instance (its metatable set to the class) |

**Returns** the instance.

**Errors** when the name is not registered, or the class leaves a required responder
unanswered (see `Responders`).

```lua
function ENT:InitialAction () return action_registry.New ("GuardFight", { target = self:GetEnemy () }) end
```

`New` uses `fields` itself as the instance and does not call the class's `Init`. The
class's own `Class:New (fields)`, which every class gets from
`nextbot2.behavior.action`, copies the fields into a new instance and does call `Init`.

### `action_registry.Get (name)`

**Returns** the class registered under `name`.

**Errors** when no such class is registered (including one still waiting for its base).

### `action_registry.Exists (name)`

**Returns** whether a class is registered under `name`. `false` for one still waiting for
its base.

### `action_registry.BaseOf (name)`

**Returns** the name of the class `name` derives from, or `nil` (for the root, or an
unknown name).

### `action_registry.GetAll ()`

**Returns** a new table of every registered class, name → class.

```lua
for name in pairs (action_registry.GetAll ()) do print (name, action_registry.BaseOf (name)) end
```

### `action_registry.Pending ()`

**Returns** a table of the classes waiting for a base that is not registered yet:
name → the base's name. Empty when everything is wired. Useful when a `New` fails with "no
action" for a name you did register.

### `action_registry.ROOT`

`"Action"`: the name of the class every action derives from. NextBot2 registers it
(`nextbot2.behavior.action`), and it carries the results and answers
(`Continue`, `ChangeTo`, ...).

## Responders: hooks a family must answer

Some events only mean something within a family of actions. The legs' actions, for
instance, must all handle `OnLegsHold` and `OnLegsRelease`, or a main-tree action that
holds the legs would be ignored by whichever legs action happened to be running. A family
declares such hooks as its **responders**, and the registry refuses any class in the family
that leaves one unanswered, at load instead of at the moment the event arrives.

### `action_registry.Responders (name, events, owner)`

Declares the events and queries that the class `name`, and every class deriving from it,
must answer.

| Parameter | Type | |
|---|---|---|
| `name` | string | The family's base class |
| `events` | list of strings | Hook names. Each must look like an event (`On...`) or a query (`Should...`, `Select...`) |
| `owner` | string or `nil` | The file declaring them; defaults to the calling file |

**Errors** when `name` is not a non-empty string, `events` is not a table, or a name in it
is not shaped like an event or a query.

Each file's declaration for a family replaces that file's previous one and adds to other
files'. Declaring `{}` takes a file's declaration back.

A class *answers* a responder when it defines the hook itself, or inherits it from a class
within the family (the declaring class or one deriving from it). A hook inherited from
above the family does not count. A family's base that defines no hook of its own for a
responder is *abstract*: instances of it cannot be made, and `Check ()` and `Unanswered ()`
leave it out.

```lua
local Action = nextbot2.behavior.action

local Drone = Action.Extend ("DroneBase")
action_registry.Responders ("DroneBase", { "ShouldFollow" })

local Idle = Action.Extend ("DroneIdle", "DroneBase")

-- without this hook, making a DroneIdle is an error naming ShouldFollow
function Idle:ShouldFollow (me) return Action.ANSWER_NO end
```

### `action_registry.Check (name)`

Checks that classes answer their families' responders.

- With a `name`: checks that one class. **Returns** the class. **Errors** when it is not
  registered or leaves a responder unanswered, naming each hook and the family requiring it.
- With no argument: checks every registered class (abstract family bases left out).
  **Errors** listing every class that falls short. Returns nothing.

`New` runs the one-class check the first time a class is made after any registration or
declaration. NextSoldier runs the whole check once its files have loaded. Run it yourself
at the end of your own load to hear about a missing hook early:

```lua
if SERVER then action_registry.Check () end
```

### `action_registry.Unanswered ()`

**Returns** a table of the registered classes that leave a responder unanswered:
name → a sorted list of the hook names. Empty when all answer. The same finding as
`Check ()`, as data.

## Notes

- A name belongs to the file that first registered it. This is what stops two addons from
  silently replacing each other's class. It also means a class moved to another file is
  refused when that file loads, for as long as the registry remembers the first file.
- The registry itself only does the wiring. What `Continue` or `ChangeTo` mean is the root
  class's, described under [nextbot2.behavior.action](action.md#results).
