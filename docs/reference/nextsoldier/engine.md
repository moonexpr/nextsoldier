# nextsoldier.engine

**Realm:** server, and only where the binary module `gmsv_nextsoldier` is installed ·
**Source:** `native/nextsoldier/src/engine/` (Rust)

What NextSoldier's binary module publishes: constructors for three kinds of action that run
natively inside the engine's behaviour, and two constructors for native path walkers. Where
the module did not bind, the table has a `refused` field saying why.

!!! warning "Stub"
    This page lists each function with a one-line description from the Rust source's own
    comments. The config tables' fields are named but not described in full, and there are
    no examples yet. These functions are registered one by one in Rust, not from a table
    the reference check can read, so this page is **not covered by the check**.

<!-- reference: none -->

## Native action kinds

Each constructor takes a config table and returns an action to hand to
[`nextbot2.engine.Insert`](../nextbot2/engine.md#running-actions) or `InsertGroup`.

| Function | What |
|---|---|
| `nextsoldier.engine.TacticalMonitor (config)` | The top of a soldier's main tree. `config`: `scenario` (the action it runs), `never_retreats`, `retreat` (a function of the soldier making the action it suspends for when retreating), `commands` (functions of the soldier, each making what it suspends for on a command), `health` and `ammo` (each `{ when, action }`: `when (me)` whether the soldier is hurt, or low on ammo; `action (me, where)` the action it suspends for to fetch it from `where`, the place the host's `NearestHealth` or `NearestAmmo` answered). It looks to health, then ammo, about every 0.4 s and not while its actions say it is in a hurry, as TF2's CTFBotTacticalMonitor does; a config with neither seeks neither |
| `nextsoldier.engine.ScenarioMonitor (config)` | Runs the behaviour of the scenario a soldier plays. `config`: `choose (me)` → the place chosen (a whole number) or `nil`; `monitors` (place → the name of the behaviour it runs); `behaviors` (name → a function of the soldier making it); `sides (me)` (what it runs for a place naming none); `interrupts` (a list, in order, of `{ when (me), action (me), reason }`); `rechoose` (seconds between its choices) |
| `nextsoldier.engine.NextLegs (config)` | The root of the legs tree, for `nextbot2.engine.InsertGroup`. `config`: `initial`, the action it runs first |

```lua
local engine, kinds = nextbot2.engine, nextsoldier.engine
local bot = engine.CreateBotPlayer ("Soldier")

engine.Insert (bot, kinds.TacticalMonitor (
	{
		scenario = kinds.ScenarioMonitor ({ choose = Choose, monitors = MONITORS, behaviors = BEHAVIORS }),
		retreat = MakeRetreat
	}
))
engine.InsertGroup (bot, kinds.NextLegs ({ initial = LegsAtEase }))
```

`Choose`, `MONITORS`, `BEHAVIORS`, `MakeRetreat` and `LegsAtEase` stand for what the hosting
gamemode provides. [`nextsoldier.behavior.ctfbot`](behavior.md#nextsoldierbehaviorctfbot)
and [`nextsoldier.behavior.group_identity`](behavior.md#nextsoldierbehaviorgroup_identity)
are worked uses of them.

## Native path walkers

| Function | What |
|---|---|
| `nextsoldier.engine.CreatePathWalker (model)` | Registers a walker model with NextBot2's path pricers and returns its handle, so that a path search prices each link natively. [`nextsoldier.locomotion.path_walker.New`](locomotion.md#nextsoldierlocomotionpath_walker) wraps it |
| `nextsoldier.engine.CreateSearchWalker (model)` | Registers a walker model with foundation's pricers and returns its handle. `path_walker.NewPricer` wraps it |

## Notes

- `nextsoldier.engine.refused`, when set, is the reason the module did not bind (for
  instance, NextBot2's engine was not bound first).
- Whether other functions are published on this table was not determined.
