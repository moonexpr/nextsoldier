# nextbot2.components

**Realm:** server · **Source:** `lua/nextbot2/components.lua`, `lua/nextbot2/components/standins.lua`

A `base_nextbot2` bot is built of four components: its **behavior** (the root action in the
engine), its **locomotion**, its **body** and its **vision**. Each of the last three is an
object the bot holds and asks through a fixed interface, so any implementation that answers
the interface can stand in:

- **native**: the base's own;
- **stand-in**: what a component the class *cut* is built as (`ENT.Cut = { vision = true }`):
  it answers every method and does nothing;
- **given**: a class's own (`ENT.Components = { vision = { make = MyVision.New } }`).

Behaviour has no object: it is the root action the bot adopts, or not when cut, and a class
swaps it by name (`ENT.Behavior`).

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextbot2.components

<!-- reference: module nextbot2.components lua/nextbot2/components.lua -->

| Name | What |
|---|---|
| `BEHAVIOR` | `"behavior"` |
| `LOCOMOTION` | `"locomotion"` |
| `BODY` | `"body"` |
| `VISION` | `"vision"` |
| `NAMES` | Every component's name, in the order a refusal lists them |
| `INTERFACES` | By component, the methods the bot asks of it (`self.state.loco`, `self.body`, `self.vision`), and the only ones |
| `Conforms (name, object)` | Whether `object` answers every method of `name`'s interface: `true`, or `nil` and the first method it lacks |
| `Parts (declared)` | Works out what a bot is built of from `{ cut, given, needed, native, standin }`. Returns the parts (with `Kept (name)` and `Make (name, bot)`), or `nil` and why they are refused |

## What cutting a component means

| Cut | The bot then |
|---|---|
| `behavior` | Adopts no root: GMod's own behaviour stays and calls `BehaveStart` and `BehaveUpdate`, where the class drives it. No legs |
| `locomotion` | Follows no path and makes no climb; asking for one is an error. GMod's own `self.loco` is still set from the profile and paced |
| `body` | Keeps its model, blood and hull, but the engine's own body calls `BodyUpdate`, where the class animates it. It never crouches |
| `vision` | Sees and hears no one, so it has no enemy and its class is told of none; its head turns to nothing |

A spawn is refused where a kept implementation needs a cut component (the native locomotion
needs a body), where the class needs a cut one (`ENT:NeededComponents`), where one is both
cut and given, or where what an implementation makes does not answer its interface.

## nextbot2.components.standins

<!-- reference: module nextbot2.components.standins lua/nextbot2/components/standins.lua -->

| Name | What |
|---|---|
| `BLIND` | The vision stand-in: sees and hears no one, holds no relations, regards everyone as neutral |
| `HEADLESS` | The body stand-in: plays nothing and never crouches |
| `Still` | The locomotion stand-in: follows no path and makes no climb; asked to, it raises an error |
| `SPECS` | The stand-ins' implementations by component, as `Parts` takes them |
