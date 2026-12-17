# nextsoldier.engine

**Realm:** server, and only where the binary module `gmsv_nextsoldier` is installed ·
**Source:** `native/nextsoldier/src/` (Rust)

What NextSoldier's binary module publishes: constructors for three kinds of action that run
natively inside the engine's behaviour, two constructors for native path walkers, and a field
for each part it could not publish, saying why.

The contract of each function and field (its description, parameters and returns) is written in
the Rust source beside the code that registers it, and the site fills it in under each section.
Read on GitHub, this page holds only the overview and the examples.

<!-- reference: rust-fn nextsoldier.engine native/nextsoldier/src -->

## Native action kinds

Each constructor takes a config table and returns the same table, marked as the config of its
kind. A TacticalMonitor's marked config is handed to
[`nextbot2.engine.Insert`](../nextbot2/engine.md#running-actions). NextLegs' marked config is
handed to `InsertGroup`. A ScenarioMonitor's marked config is named as `scenario` in a
TacticalMonitor's config.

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

### `nextsoldier.engine.TacticalMonitor (config)`

<!-- reference: entry nextsoldier.engine.TacticalMonitor -->

### `nextsoldier.engine.ScenarioMonitor (config)`

<!-- reference: entry nextsoldier.engine.ScenarioMonitor -->

### `nextsoldier.engine.NextLegs (config)`

<!-- reference: entry nextsoldier.engine.NextLegs -->

## Native path walkers

[`nextsoldier.locomotion.path_walker`](locomotion.md#nextsoldierlocomotionpath_walker) wraps both
constructors: its `New` calls `CreatePathWalker`, and its `NewPricer` calls `CreateSearchWalker`.

### `nextsoldier.engine.CreatePathWalker (model)`

<!-- reference: entry nextsoldier.engine.CreatePathWalker -->

### `nextsoldier.engine.CreateSearchWalker (model)`

<!-- reference: entry nextsoldier.engine.CreateSearchWalker -->

## Refusals

A field below is set only where its part of the module could not be published. A gamemode reads
it to say why a constructor is missing.

```lua
if nextsoldier.engine.refused then print ("No native kinds: " .. nextsoldier.engine.refused) end
```

<!-- reference: rest nextsoldier.engine -->
