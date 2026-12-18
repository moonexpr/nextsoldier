# nextbot2.engine

**Realm:** server, and only where the binary module `gmsv_nextbot2` is installed and bound ·
**Source:** `native/src/engine/`, `native/src/nb_player/`, `native/src/nb_locomotion/` (Rust)

The functions the binary module publishes for Lua, and the handles some of them give. They are
what the bases are built on: `base_nextbot2` and `base_nextbot_player` call them for you, and
most bot player classes never need to. Reach for them when you drive behaviour yourself, as in sending
an event to an actor's actions, asking them a query or walking a bot player along a path.

The contract of each function, field and handle method (its description, parameters and returns)
is written in the Rust source beside the code that registers it, and the site fills it in under
each section. Read on GitHub, this page holds only the overview and the examples.

Check that the engine is bound before calling it:

```lua
local engine = nextbot2.engine
if not (engine and engine.Insert) then
	print ("nextbot2.engine is not bound: " .. (engine and engine.refused or "gmsv_nextbot2 is not installed"))
	return
end
```

The binary binds win64 and linux64 servers, which are GMod's x86-64 branch. On any other it
loads, sets `engine.refused` to say why it did not bind, and publishes none of the functions
below. In the signatures, `bot` is a `base_nextbot2` entity or a bot player unless its contract
says otherwise.

<!-- reference: rust nextbot2.engine FUNCTIONS native/src/engine/binding.rs -->

## Running actions

A NextBot's behaviour is the engine's own `Behavior`, and an action of ours is a table of hooks
the engine runs as one of its `Action`s. `SetupNextBot2` puts one at a NextBot's root in place of
GMod's `CLuaBehaviour`, and `Insert` puts one under the root, or at the root of a bot player.
`InsertGroup` gives an actor its legs, a second tree beside its main one. Events and queries reach
the actions through `Event` and `Query`, besides those the engine sends and asks itself
([nextbot2.behavior.action](action.md#events) lists them).

```lua
local engine = nextbot2.engine

engine.Insert (bot, Action ("GuardPatrol"):New ())
engine.Event (bot, "OnHeard", noise)
local hurry = engine.Query (bot, "ShouldHurry")
```

### `nextbot2.engine.SetupNextBot2 (bot, action[, me])`

<!-- reference: entry nextbot2.engine.SetupNextBot2 -->

### `nextbot2.engine.IsNextBot2 (bot)`

<!-- reference: entry nextbot2.engine.IsNextBot2 -->

### `nextbot2.engine.Insert (bot, action[, me])`

<!-- reference: entry nextbot2.engine.Insert -->

### `nextbot2.engine.InsertGroup (bot, action[, me])`

<!-- reference: entry nextbot2.engine.InsertGroup -->

### `nextbot2.engine.EndGroup (bot)`

<!-- reference: entry nextbot2.engine.EndGroup -->

### `nextbot2.engine.End (bot)`

<!-- reference: entry nextbot2.engine.End -->

### `nextbot2.engine.Event (bot, name, ...)`

<!-- reference: entry nextbot2.engine.Event -->

### `nextbot2.engine.Query (bot, name, ...)`

<!-- reference: entry nextbot2.engine.Query -->

### `nextbot2.engine.Command (bot, text)`

<!-- reference: entry nextbot2.engine.Command -->

### `nextbot2.engine.ShouldHurry (bot)`

<!-- reference: entry nextbot2.engine.ShouldHurry -->

### `nextbot2.engine.SetManualUpdate (bot)`

<!-- reference: entry nextbot2.engine.SetManualUpdate -->

### `nextbot2.engine.Update (bot, interval)`

<!-- reference: entry nextbot2.engine.Update -->

### `nextbot2.engine.Stack (bot)`

<!-- reference: entry nextbot2.engine.Stack -->

### `nextbot2.engine.GroupStack (bot)`

<!-- reference: entry nextbot2.engine.GroupStack -->

### `nextbot2.engine.SetDefaultHooks (hooks)`

<!-- reference: entry nextbot2.engine.SetDefaultHooks -->

### `nextbot2.engine.SetActionObserver (fn)`

<!-- reference: entry nextbot2.engine.SetActionObserver -->

### `nextbot2.engine.GetActionCount ()`

<!-- reference: entry nextbot2.engine.GetActionCount -->

### `nextbot2.engine.DrainPanicPool ()`

<!-- reference: entry nextbot2.engine.DrainPanicPool -->

## A bot player's group

A bot player's legs push it apart from its teammates as it walks. `Separation` works out the same
push for anything that has no tree of the engine's to run it.

### `nextbot2.engine.GroupPush (bot)`

<!-- reference: entry nextbot2.engine.GroupPush -->

### `nextbot2.engine.GroupSpacing ()`

<!-- reference: entry nextbot2.engine.GroupSpacing -->

### `nextbot2.engine.Separation (me, others, tie)`

<!-- reference: entry nextbot2.engine.Separation -->

## The head

A bot player's head is the binary's once `SetupLook` configures it: the binary turns it every tick
and asks Lua nothing. The other three are for the debug layer's `LOOK_AT`.

### `nextbot2.engine.SetupLook (bot, config)`

<!-- reference: entry nextbot2.engine.SetupLook -->

### `nextbot2.engine.LookWatch (bot, on)`

<!-- reference: entry nextbot2.engine.LookWatch -->

### `nextbot2.engine.LookClock (bot)`

<!-- reference: entry nextbot2.engine.LookClock -->

### `nextbot2.engine.LookLines (bot, name, now)`

<!-- reference: entry nextbot2.engine.LookLines -->

## Components: vision, body, flight

The binary's own components take a NextBot's place in the engine: `SetupVision`, `SetupBody` and
`SetupFlight` each make one and give its handle, whose methods are listed with the handles
further down this page. The library's own modules call them:
[`nextbot2.vision.Vision`](vision.md#nextbot2vision) and
[`nextbot2.locomotion.flight`](locomotion.md#nextbot2locomotionflight). Every actor's vision looks at
the bodies the engine keeps a roster of, and reads the factions `SetFactions` sets.

### `nextbot2.engine.SetupVision (bot, host)`

<!-- reference: entry nextbot2.engine.SetupVision -->

### `nextbot2.engine.SetupBody (bot, host)`

<!-- reference: entry nextbot2.engine.SetupBody -->

### `nextbot2.engine.SetupFlight (bot, config)`

<!-- reference: entry nextbot2.engine.SetupFlight -->

### `nextbot2.engine.NodeRoutes (graph, medium, hull)`

<!-- reference: entry nextbot2.engine.NodeRoutes -->

### `nextbot2.engine.AddVisibleBody (entity, eyes, center, team)`

<!-- reference: entry nextbot2.engine.AddVisibleBody -->

### `nextbot2.engine.RemoveVisibleBody (entity)`

<!-- reference: entry nextbot2.engine.RemoveVisibleBody -->

### `nextbot2.engine.SetFactions (ent, factions)`

<!-- reference: entry nextbot2.engine.SetFactions -->

### `nextbot2.engine.SetCullByPVS (cull)`

<!-- reference: entry nextbot2.engine.SetCullByPVS -->

### `nextbot2.engine.TraceLine (from, to[, ignore[, mask]])`

<!-- reference: entry nextbot2.engine.TraceLine -->

### `nextbot2.engine.InPVS (from, to)`

<!-- reference: entry nextbot2.engine.InPVS -->

## Bot players

A bot player made by `player.CreateNextBot2` answers the engine through its own components, which
a Lua table may stand in for (`OverrideComponent`). Its keys are its class's own until
`DispatchVInputs` dispatches its virtual inputs (VInputs): the engine makes its keys every tick
from the commands it was given, along a path the engine's follower walks where the commands name
one. `StopDispatchingVInputs` gives the keys back. `base_nextbot_player` walks its kept move this
way.

A class on `base_nextbot_player` searches and dispatches through its base
([`BOT:ComputePath` and `BOT:DispatchVInputs`](base-nextbot-player.md#paths)), which gives the engine its
body's measures once a life, so it never calls `SetBodyMeasures` itself. The raw calls below are
for a bot player with no class, such as one `CreateBotPlayer` makes alone.

```lua
local nb = nextbot2.engine

-- measures: the bot's legs and hull, as base_nextbot_player's GetBodyMeasures reads them
nb.SetBodyMeasures (ply, measures)
nb.DispatchVInputs (ply, { now = CurTime (), interval = engine.TickInterval (), speed = 200, path = path })

-- in a later tick
if nb.PathOutcome (ply) == "arrived" then nb.StopDispatchingVInputs (ply) end
```

### `nextbot2.engine.IsNextBotPlayer (ply)`

<!-- reference: entry nextbot2.engine.IsNextBotPlayer -->

### `nextbot2.engine.OverrideComponent (ply, kind, table)`

<!-- reference: entry nextbot2.engine.OverrideComponent -->

### `nextbot2.engine.RestoreComponent (ply, kind)`

<!-- reference: entry nextbot2.engine.RestoreComponent -->

### `nextbot2.engine.OverriddenComponents (ply)`

<!-- reference: entry nextbot2.engine.OverriddenComponents -->

### `nextbot2.engine.SetBodyMeasures (ply, measures)`

<!-- reference: entry nextbot2.engine.SetBodyMeasures -->

### `nextbot2.engine.DispatchVInputs (ply, commands)`

<!-- reference: entry nextbot2.engine.DispatchVInputs -->

### `nextbot2.engine.StopDispatchingVInputs (ply)`

<!-- reference: entry nextbot2.engine.StopDispatchingVInputs -->

### `nextbot2.engine.LettingGoOfLadder (ply)`

<!-- reference: entry nextbot2.engine.LettingGoOfLadder -->

### `nextbot2.engine.VInputsReport (ply)`

<!-- reference: entry nextbot2.engine.VInputsReport -->

### `nextbot2.engine.PathOutcome (ply)`

<!-- reference: entry nextbot2.engine.PathOutcome -->

### `nextbot2.engine.VInputCmd (ply)`

<!-- reference: entry nextbot2.engine.VInputCmd -->

### `nextbot2.engine.SetButtonScale (ply, forward, right)`

<!-- reference: entry nextbot2.engine.SetButtonScale -->

## Debug builds only

The five functions below are present only in a binary built with its `probe` feature, and never
in a shipped build. They check live that what the engine sends and asks reaches the binary's
slots. `ShouldAttack` and `ShouldPickUp` were seen asked through `ProbeQuery` on linux64
(`.workbench/bin/srcds_smoke/query_smoke.lua`); the same check on win64 is still owed.

### `nextbot2.engine.ProbeResponder (bot, event)`

<!-- reference: entry nextbot2.engine.ProbeResponder -->

### `nextbot2.engine.ProbeQuery (bot, name, subject)`

<!-- reference: entry nextbot2.engine.ProbeQuery -->

### `nextbot2.engine.ProbeComponent (ply, kind[, null])`

<!-- reference: entry nextbot2.engine.ProbeComponent -->

### `nextbot2.engine.ProbeComponentTally ()`

<!-- reference: entry nextbot2.engine.ProbeComponentTally -->

### `nextbot2.engine.ProbeComponentsRelease ()`

<!-- reference: entry nextbot2.engine.ProbeComponentsRelease -->

<!-- reference: rest nextbot2.engine -->

<!-- reference: rust-fn nextbot2.engine native/src/engine/binding.rs -->

## A bot player's buttons

A bot player's buttons are pressed and released through its own `INextBotPlayerInput`, with two
functions for each button, one to press it and one to release it: `PressFireButton` and
`ReleaseFireButton`, and so on for each button below. A command written in Lua for the same tick takes the place of the keys pressed this way.

```lua
nextbot2.engine.PressJumpButton (ply)
nextbot2.engine.PressCrouchButton (ply, 0.5)
```

The two fields after the buttons say why the engine is not bound, and why `DispatchVInputs` takes no
path, where either is so.

<!-- reference: rest nextbot2.engine -->

<!-- reference: rust-fn nextbot2.engine native/src/nb_player/override_bind.rs -->

### Components that cannot be overridden

Where the binary cannot override a kind of component on this server, `OverrideComponent` refuses
it, and the field below says why.

<!-- reference: rest nextbot2.engine -->

<!-- reference: rust-fn nextbot2.engine native/src/nb_locomotion/path_compute_bind.rs -->

## Paths and walks

`ComputePath` lays a path with the engine's own search, priced by a spec of data with no call into
Lua for a link, and `Travel` walks the mesh by the same prices without laying one.
[nextbot2.locomotion.path_cost](locomotion.md#nextbot2locomotionpath_cost) describes the spec,
`base_nextbot_player`'s [`ComputePath`](base-nextbot-player.md#paths) computes a bot player's path
under the tick's shared budget, and [nextbot2.world.travel](world.md#nextbot2worldtravel) asks the
walk its questions.

<!-- reference: rest nextbot2.engine -->

<!-- reference: rust-fn nextbot2.engine native/src/debug/timers_bind.rs -->

## Timings

`FreePathClocks` times the binary's path work for a debug run, in four spans: `search`, the
engine's search for `ComputePath` and its walk for `Travel`, each whole; `fit`, a computed path
laid where its body fits, which is counted within the search as well; `clearance`, the hulls'
clearances measured within a tick's budget; and `follow`, the engine's follower run once on a bot player
player. Nothing is counted until a run turns it on, and while it is off a span reads no clock.

<!-- reference: rest nextbot2.engine -->

<!-- reference: rust-fn nextbot2.engine native/src/engine/actor_bind.rs -->

## An actor's engine components

`Components` sets an actor's `body`, `vision` and `intention`, the handles of its engine components
below, which are GMod's own `IBody` and `IVision` and the engine's `IIntention`. A bot player is
given them as it is made. On `base_nextbot2`, `vision` is then replaced by the binary's own
vision, a `CLuaNextBotVision`, so the `CLuaVision` handle is what a bot player and a NextBot that
calls `Components` itself carry.

<!-- reference: rest nextbot2.engine -->

### The engine's vision: `CLuaVision`

<!-- reference: handle CLuaVision native/src/engine/actor_bind.rs -->

`actor.vision` is the engine's own `IVision` of the actor, read for debugging and by the live smoke.
Its reads answer from whatever answers the engine's slots, the binary's vision among them. Five
of its methods change it: `AddKnownEntity`, `ForgetEntity` and `ForgetAllKnownEntities` write the
engine's known set, which the binary's vision does not read, and `SetFieldOfView` and
`SetMaxVisionRange` its sight. Nothing in this addon, Sandcastle or wartactics calls them outside
the smoke.

<!-- reference: rest CLuaVision -->

### The engine's body: `CLuaBody`

<!-- reference: handle CLuaBody native/src/engine/actor_bind.rs -->

`actor.body` is the engine's `IBody` of the actor. Its head is the binary's where `SetupLook`
configured it, so `AimHeadTowards` asks the head by the name of one of its sources.

<!-- reference: rest CLuaBody -->

### The actor's intention: `CLuaIntention`

<!-- reference: handle CLuaIntention native/src/engine/actor_bind.rs -->

`actor.intention` holds the actor's behaviour trees: each of its methods is one of the engine's
functions above, called on the actor, so `actor.intention:Insert (action)` is
`engine.Insert (actor, action)`.

<!-- reference: rest CLuaIntention -->

## A NextBot2's vision: `CLuaNextBotVision`

<!-- reference: handle CLuaNextBotVision native/src/engine/nextbot_bind.rs -->

The handle `SetupVision` gives, which [`nextbot2.vision.Vision`](vision.md#nextbot2vision) wraps.
It is the actor's whole vision: what it sees and hears, what it knows of others, its relations and
factions, and where its head is asked to look. The class drives it and hears what changed through
`Events`; it never calls into Lua.

<!-- reference: rest CLuaNextBotVision -->

## A NextBot2's body: `CLuaNextBotBody`

<!-- reference: handle CLuaNextBotBody native/src/engine/nextbot_bind.rs -->

The handle `SetupBody` gives. The body plays the actor's animation from its class's table each tick,
and its head turns to what is attended.

<!-- reference: rest CLuaNextBotBody -->

## A flyer: `CLuaNextBotFlight`

<!-- reference: handle CLuaNextBotFlight native/src/engine/flight_bind.rs -->

The handle `SetupFlight` gives, which [`nextbot2.locomotion.flight`](locomotion.md#nextbot2locomotionflight)
wraps. The engine steers it as it steers any locomotion, and its orders fly it where the engine
asks nothing.

<!-- reference: rest CLuaNextBotFlight -->

## A flyer's routes: `NodeRoutes`

<!-- reference: handle NodeRoutes native/src/engine/flight_bind.rs -->

The handle `NodeRoutes` gives, a body's routes over the map's air nodes, which a flyer takes by
`flight:SetRoutes`.

<!-- reference: rest NodeRoutes -->

<!-- reference: none -->

## Also from the binary

`engine.CreateBotPlayer (name)` makes a bot player of no class, whose behaviour the engine runs
once one is put in with `Insert`; it is the binary's own maker, kept by `nextbot2/sh_init.lua`
before [`player.CreateNextBot2`](player.md#playercreatenextbot2-botname-class) takes its name for
a bot player of a class. A hull's clearance on the mesh (`HullClearance`, `ReadNavAreas`,
`MeasureClearances`, `ForgetClearances`) is
[nextbot2.locomotion.clearance](locomotion.md#nextbot2locomotionclearance)'s to use. The binary
also publishes the native [`nextbot2.body.attention`](body.md#nextbot2bodyattention) and
[`nextbot2.locomotion.path_cost`](locomotion.md#nextbot2locomotionpath_cost).

The engine delivers `OnInjured`, `OnStuck`, `OnCommandString`, `OnMoveToSuccess`,
`OnMoveToFailure`, `OnPickUp` and `OnDrop` to Lua actions itself, and asks them `ShouldPickUp`,
`ShouldHurry`, `ShouldRetreat`, `ShouldAttack` and `IsHindrance`. Everything else goes through
`Event` and `Query`.
