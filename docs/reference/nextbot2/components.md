# nextbot2.components

**Realm:** server · **Source:** `lua/nextbot2/components.lua`, `lua/nextbot2/components/standins.lua`

A `base_nextbot2` NPC is built of four components: its **behavior** (the root action in the
engine), its **locomotion**, its **body** and its **vision**. Each of the last three is an
object the NPC holds and asks through a fixed interface, so any implementation that answers
the interface can stand in:

- **native**: the base's own;
- **stand-in**: what a component the class turned off is built as
  (`ENT.NextBotFeatures = { vision = false }`):
  it answers every method and does nothing;
- **given**: a class's own (`ENT.NextBotOverrideComponents = { vision = { make = MyVision.New } }`).

Behaviour has no object: it is the root action the NPC adopts, or not when that is off, and a class
swaps it by name (`ENT.Behavior`). No component calls another. Each asks the NPC, which asks the
other, so an implementation answers only its own interface.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextbot2.components

<!-- reference: module nextbot2.components lua/nextbot2/components.lua -->

`base_nextbot2` works out what an NPC is built of as it spawns, and a class seldom calls this
module itself. A test of a class's declarations asks it the same way:

```lua
local Components = nextbot2.components
local Standins = nextbot2.components.standins

local parts, why = Components.Parts (
	{
		features = { vision = false },
		needed = {},
		native = Standins.SPECS,
		standin = Standins.SPECS
	}
)
print (parts and parts:Kept (Components.VISION), why) -- false nil
```

An implementation is a spec, `{ make = function (bot), needs = { ... } }`: `make` returns the
component's object for an NPC, and `needs` names the components it cannot run without.

<!-- reference: rest nextbot2.components -->

### The parts

<!-- reference: class nextbot2.components.BotParts lua/nextbot2/components.lua -->

The parts do not change once built: setting a key on them is an error.

<!-- reference: rest nextbot2.components.BotParts -->

<!-- reference: none -->

## Turning a component off

`ENT.NextBotFeatures` says which components a class has. `base_nextbot2` has all four:

```lua
ENT.NextBotFeatures = { behavior = true, locomotion = true, body = true, vision = true }
```

Name only the ones you change. The rest stay as the base class has them, since GMod merges a
class's tables with its base's:

```lua
ENT.NextBotFeatures = { vision = false }
```

| Off | The NPC then |
|---|---|
| `behavior` | Adopts no root: GMod's own behaviour stays and calls `BehaveStart` and `BehaveUpdate`, where the class drives it. No legs |
| `locomotion` | Follows no path and makes no climb; asking for one is an error. GMod's own `self.loco` is still set from the profile and paced |
| `body` | Keeps its model, blood and hull, but the engine's own body calls `BodyUpdate`, where the class animates it. It never crouches |
| `vision` | Sees and hears no one, so it has no enemy and its class is told of none; its head turns to nothing |

A spawn is refused where a kept implementation needs one that is off (the native locomotion
needs a body), where the class needs one that is off (`ENT:NeededComponents`), where one is both
off and given, or where what an implementation makes does not answer its interface.

## nextbot2.components.standins

<!-- reference: module nextbot2.components.standins lua/nextbot2/components/standins.lua -->

Each stand-in answers its component's whole interface and does nothing, so the NPC asks it as it
asks any other and never checks whether it is there. Its methods are the interface's, listed in
`INTERFACES` under [nextbot2.components](#nextbot2components):

```lua
local Components = nextbot2.components
local Standins = nextbot2.components.standins

print (Components.Conforms (Components.VISION, Standins.BLIND)) -- true
print (Standins.BLIND:Enemy ()) -- nil
```

<!-- reference: rest nextbot2.components.standins -->
