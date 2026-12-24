# What the native side replaced: an audit of `lua/nextsoldier`

**Carried out (noted 2026-12-24):** every "deprecate" and "move" verdict below has been carried out,
and those files are gone; `docs/nextbot2-split-plan.md` §2 and §8 hold the layout as it is now. Kept
as the record of the audit.

As of `8f0ee6a` (nextsoldier) and `e406e88` (sandcastle). For each Lua module this
records whether the binary already does its work, who still runs the Lua, and a
verdict: **keep** (no native counterpart, or the Lua is the only realm that can
run it), **twin** (keep as the native module's Lua twin: what clients and
servers without the binary run, and the oracle the tests hold the native code
to), **deprecate** (the native path replaces it on every server
`base_nextbot2` runs on), or **move** (it does not belong in NextSoldier at
all).

`base_nextbot2` requires the binary. A Lua path whose only purpose is to run
a NextBot *without* the binary is therefore dead for NPCs. It is not dead for
the AI war's bot players or the gamemode's actor-model NPCs until those
require the binary too. That decision is the operator's. Where a verdict
depends on it, the table says so.

Counts are files that mention the module, from a `grep` over each repository.
They are not call graphs.

## The behaviour layer

| Module | Native counterpart | Who still runs the Lua | Verdict |
|---|---|---|---|
| `behavior/action.lua` (123 lines) | none: it is the Lua contract the engine's `LuaAction` hooks call into (`Continue`, `ChangeTo`, `Extend`), now registering through `action_registry` | every engine action | **keep** |
| `includes/modules/action_registry.lua` | none | every named action | **keep**. A native twin would only move a table of names into Rust: the classes are Lua tables either way |
| `behavior.lua` (293: `CHART`, `PORT`, `EVENTS`, `QUERIES`, a Lua port of `NextBotBehavior.h` on `generator.state_chart`) | the engine's own `Behavior`/`Action` (the binding) | (1) `action.EngineBehaviorFor` returns nil without the binary, and the chart runs the tree; (2) the AI war's orders are written as chart states (`features/aiwar/ns_behaviors.lua`) and `wartactics.bridge` builds its monitors on `CHART` | **deprecate** for NPCs now. For the war, only once the war requires the binary; until then it is the no-binary fallback |
| `behavior/monitor.lua`, `behavior/registry.lua` | `monitor_nextsoldier_tactical.rs`, `monitor_nextsoldier_scenario.rs` | chart-only, as above: `registry.Shared` is the set the war's scenarios compile against | **deprecate with the chart**. `registry.lua` is not `action_registry`: it holds a compiled, immutable set of a mode's behaviours, while `action_registry` is the open name table. When the chart goes, its one job (checking a scenario's behaviour names) can read `action_registry.Exists` |
| `behavior/intention.lua` (51: `Ranges`, `Stage`, `Better`) | none | `base_nextsoldier`'s intention | **keep** (port candidate: pure arithmetic) |
| `behavior/group_identity.lua` (827), `gib_behaviors.lua` (437), `squad/*` | `main_nextlegs.rs` is the legs' **root** only (`engine.NextLegs`) | the legs' actions and orders themselves | **keep**. They are behaviour content on the native root, not a twin of anything |
| `behavior/ctfbot.lua` | the native monitors it configures | its tree | **keep**. (`behavior/pathfollower.lua` moved into `npc_pathfollower/behavior/sv_behavior.lua`, its errand now a task: `PathTask`) |
| `base.lua` (197: the DrGBase interface catalogue, `COMPONENTS`, `HOOKS`, `FIELDS`, `REPLACED`) | none needed: `base_nextbot2` is the interface, and the native components (`actor_bind`) are its objects | jaycemod's `nextsoldier_base_test` and `drg_interface.py` (retired, jaycemod 35834471) | **deprecate**. It exists to keep DrGBase's names in check, and nothing on `base_nextbot2` is DrGBase's any more. **Retired**, with jaycemod's test and tool |

## The senses and the body

| Module | Native counterpart | Who still runs the Lua | Verdict |
|---|---|---|---|
| `body/attention.lua` (84) | `body/attention.rs`, published at the same global (`sh_init` loads the Lua only where the binary did not) | servers without the binary. No client loads it, though `sh_init` sends it to them | **twin**. Stop sending it to clients: nothing there reads it |
| `senses/vision.lua` (seen, recognized, remembered, ranked, the contact) | **Retired.** Ported to `native/src/nb_vision/known.rs` and run by `CLuaNextBotVision` (`nextbot/vision.rs`), which is `base_nextbot2`'s `self.vision`; the file is deleted | `base_nextbot2`'s `self.vision`; the war's bot players still keep their own sight (`sv_bots.lua`, `sv_bot_soldier.lua`) | Done for NPCs. The traces and the PVS are the engine's own, called from Rust (`engine_world.rs`) and held to `util.TraceLine` live: 1.7 µs a trace against 5.2. A bot's look reads one body snapshot a tick, shared by every bot. Not yet measured with 32 bots looking |
| `body/gaze.lua` | `body/look.rs` turns a **bot player's** head in `Upkeep` | NPC heads, turned on the **client** (`cl_init`) | **keep**. It is the client side of an NPC's head; `look.rs` is a player's, on the server |
| `body/player_body.lua` (290: a bot player's moves, aim and fire as keys) | none today, but see [gmod-player-bot.md](gmod-player-bot.md): the engine's `INextBotPlayerInput` is live in GMod's binary | the war's bot players (`StartCommand`) | **keep for now**. It becomes the override layer, or goes, if a native `PlayerLocomotion` lands |
| `body/jump.lua`, `gestures.lua`, `noise.lua`, `responserules.lua`, `weapons.lua` | none | the bases and the war | **keep** |

## Locomotion and the world

| Module | Native counterpart | Who still runs the Lua | Verdict |
|---|---|---|---|
| `locomotion.lua` (261: detours, corners, rappels, stand points) | `locomotion.rs` has only the group separation push | the bases, the war's routes | **keep** (port candidate; the geometry is pure) |
| `locomotion/pursuit.lua` (120) | none | `base_nextbot2`'s `Loco:Plan` | **keep** (port candidate: `Decide` is pure and tested) |
| `locomotion/ladder.lua`, `leap.lua`, `probe.lua`, `reach_memo.lua`, `route_record.lua`, `route_walk.lua` | none | the bases, the war, the dev tools | **keep** |
| `world/*` (doors, portal, nav_gaps, nav_stairs) | none | map analysis at load, the bases | **keep**. One-off map work, not a hot surface |

## What does not belong here

| What | Where it is | Verdict |
|---|---|---|
| `wartactics.scenarios` | **published by NextSoldier's binary** (`scenarios.rs`, `scenarios_bind.rs`, `gmod13_open`), for the native `ScenarioMonitor` | **move.** It breaks the layering the operator set: no wartactics at NextSoldier's level. The registry is generic (entries by priority, indexed by mode, `Choose(context)`) and fits foundation as a formalism; the scenario semantics belong to wartactics. The native `ScenarioMonitor` should take a plain chooser, not wartactics' registry |
| `nextsoldier.host`'s `PlayerFactions`, `FactionEnemy`, `Marksmanship` | the host port | **keep, but split**: `base_nextbot2` reads only `Movement`, `PathClearance`, `PathDebug`, `SolidMask` and `Marksmanship().track`. The soldier needs the rest. A generic NextBot host is the first four |

## In short

- **Retired:** `behavior.lua`'s chart, `monitor.lua`, `registry.lua`. The war
  requires the binary (a server whose binding was refused starts no war), its
  NPC soldiers run on the engine as its bot players do, and its states are
  registered actions (`Action.Extend`, `Action.Monitor`); the registered root
  derives from foundation's `generator.state_chart` Action, so where there is
  no engine at all (the tests) its `Behavior` runs the same classes. The
  engine skips the hooks a class inherits from it (`engine.SetDefaultHooks`).
- **Deprecate in steps, measured:** `senses/vision.lua`, onto the engine's
  `IVision` (`actor.vision`). This is the largest win: it removes both Lua code
  and the costliest per-update Lua work.
- **Retired:** `base.lua`, the DrGBase catalogue.
- **Twin, kept:** `body/attention.lua`, no longer sent to clients.
- **Moved:** `wartactics.scenarios` out of NextSoldier's binary: the native `ScenarioMonitor` takes a plain chooser (`choose(me)`, `monitors[place]`), CTFBot has its own, and the war's Lua module is the one implementation.
- **Keep:** behaviour content (legs, squads, CTFBot, the path follower), the
  pure models (`pursuit`, `intention`, `locomotion` geometry, port candidates
  each, one at a time with a measurement), the world analysis and the
  client-side gaze.

Most of `lua/nextsoldier` is behaviour content, not a twin of anything. The
native side replaced the *engine*, meaning the statechart, the monitors and
the head, not the soldier's decisions. Shrinking the Lua further means
porting decisions, which is a different job from deleting twins.
