# NextSoldier

NextSoldier is a soldier AI for Garry's Mod built on Source's NextBot. It
covers how a soldier moves (paths, doors, ladders, leaps, rappels), what it
senses (sight, hearing, attention), its body (aim, gaze, gestures, voice) and
its behaviours. It ships as a GMod addon (`addon.json`) and has an optional
Rust binary module, `gmsv_nextsoldier_win64.dll`. On a win64 server that
module runs a soldier's behaviours as the engine's own
`Action<CLuaNextBot>` objects, so they live inside the real `IIntention` and
`Behavior` and no Lua copy of the statechart is needed
([`native/src/lib.rs`](native/src/lib.rs#L1-L7)).

NextSoldier only describes the soldier. Strategy (fire teams, squads, lanes,
scenarios) is in the separate `wartactics` addon, and rounds and teams are
the job of whatever mode hosts the soldiers. The two addons meet only in
`wartactics.bridge`
([jaycemod `docs/ns-split.md`](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-split.md#L10-L20)).

For memory layout, FFI, concurrency, the per-tick costs and a feature
comparison with GMod's NextBot, the SDK 2013 `CTFBot` and Left 4 Dead 2's bots,
and the community
projects that push NextBot further (sigsegv-mvm, Actions, CBaseNPC, NavBot), see
**[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**.

## Layout

| Path | What |
|---|---|
| `lua/nextsoldier/sh_init.lua` | The loader. It `require`s the binary when it is installed and includes every file on a line of its own, in dependency order ([L13-L76](lua/nextsoldier/sh_init.lua#L13-L76)) |
| `lua/nextsoldier/` | The soldier's collections: `world`, `body`, `locomotion`, `senses`, `behavior`, `squad`, plus `host` (the port a mode implements) and `base` (the DrGBase interface the base entity reimplements) |
| `lua/entities/base_nextsoldier/` | The base entity, built as the composition root: `init.lua` builds `self.state.{body, intention, life, loco, senses}`, and each component's update lives in its own `sv_*.lua` ([init.lua L1-L9](lua/entities/base_nextsoldier/init.lua#L1-L9)) |
| `lua/includes/modules/responserules*.lua`, `scripts/responserules/` | Response rules: what a soldier says, and when |
| `native/` | The Rust crate (`cdylib` + `rlib`). It depends on foundation's crate by path at `../../foundation/native` ([Cargo.toml](native/Cargo.toml#L12)) |
| `native/src/layout.rs` | GMod's win64 NextBot object layout: slots, offsets and `#[repr(C)]` structs |
| `native/src/image.rs` | Reads PE32+ and MSVC RTTI to find classes and vtables in the running `server.dll` |
| `native/src/engine.rs` | The binding: cloned vtables, hooks that call Lua, and the `nextsoldier.engine` library |
| `native/src/behavior/` | `main_nextsoldier` (a bot player's intention), `main_nextlegs` (the tree that runs beside it), and the native `TacticalMonitor` and `ScenarioMonitor` |
| `native/src/body/` | `look` (IBody head aim, run every tick), `attention` (the focus model, which also has a Lua twin), `reach` (engine functions read from the Lua glue) |
| `native/src/{locomotion,vision,outcome,scenarios}.rs` | Plain-Rust models that the tests cover: group separation, closest known entity, action results, the scenario registry |
| `native/src/unbound.rs` | The entry point on any build other than win64. It publishes `nextsoldier.engine` as refused and gives the reason |

## How it loads

1. The hosting mode installs a host (`nextsoldier.host.Install`, a
   `core.port` with `Movement`, `PlayerFactions`, `FactionEnemy`,
   `PathClearance`, `PathDebug`, `GazeUpdate`, `Marksmanship` and
   `SolidMask`) before it makes any soldier
   ([host.lua](lua/nextsoldier/host.lua#L1-L40)).
2. `nextsoldier/sh_init.lua` runs. On a server where the binary is
   installed, it calls `require("nextsoldier")` first
   ([L15](lua/nextsoldier/sh_init.lua#L15)). `gmod13_open` then reads
   `server.dll` and checks the classes, slot counts, offsets and function
   bytes. If everything matches, it publishes `nextsoldier.engine` and
   `player.CreateNextSoldier`. Otherwise it publishes
   `nextsoldier.engine.refused` with the reason and leaves the engine
   untouched ([engine.rs L1583-L1622](native/src/engine.rs#L1583-L1622)).
   Either way it also publishes `wartactics.scenarios` and
   `nextsoldier.body.attention`.
3. The loader then includes the Lua collections. The native `attention`, if
   present, is used in place of its Lua twin
   ([sh_init.lua L36-L45](lua/nextsoldier/sh_init.lua#L36-L45)).

Clients always run Lua. The binary is server-only and win64-only. The Linux
build loads but does not bind ([unbound.rs](native/src/unbound.rs#L1-L7)).

## Using it

**An NPC.** Derive from `base_nextsoldier`. If the class's
`ENT:NSInitialAction()` returns a table of hooks, `BehaveStart` inserts that
table as the engine's own action under GMod's `CLuaBehaviour`
([init.lua L147-L158](lua/entities/base_nextsoldier/init.lua#L147-L158)).
The base's own Lua intention (sight, enemy choice, chase or back off, attack)
runs from `BehaveUpdate` in every case, beside any engine action
([init.lua L166-L174](lua/entities/base_nextsoldier/init.lua#L166-L174),
[sv_intention.lua L48-L82](lua/entities/base_nextsoldier/sv_intention.lua#L48-L82)).
Movement uses one of three tools:

| Tool | Use | Repaths when |
|---|---|---|
| `ENT:ChasePath(target)` | a moving entity | its goal moves more than 32 u, or its path is older than 0.5 s |
| `ENT:FollowPath(goal)` | a goal that stays put, or nearly | its goal moves more than 64 u, or its path is older than 2 s |
| `ENT:PrecisePath(goal)` | a spot to stand on exactly | its goal moves more than 8 u |

The thresholds are in
[`locomotion/pursuit.lua`](lua/nextsoldier/locomotion/pursuit.lua#L24-L47).

**A bot player.** `player.CreateNextSoldier(name)` creates a
`NextBotPlayer` and swaps its plain `IIntention` vtable for one that owns an
engine `Behavior`
([main_nextsoldier.rs L162-L206](native/src/behavior/main_nextsoldier.rs#L162-L206)).
Then:

```lua
local engine = nextsoldier.engine
local bot = player.CreateNextSoldier("Soldier")
-- the main tree: each config is checked by its constructor (engine.rs, behavior/*.rs)
engine.Insert(bot, engine.TacticalMonitor({
	scenario = engine.ScenarioMonitor({ scenarios = compiled, context = ContextOf, sides = SidesOf }),
	retreat = MakeRetreat,       -- function(me) -> an action table
}))
-- the tree beside it (NextLegs)
engine.InsertGroup(bot, engine.NextLegs({ initial = LegsAtEase }))
-- the head: configured once, then turned in Rust every tick
engine.Look(bot, { settle = ..., steady_rate = ..., turn_rate = ..., interval = ..., sources = { ... } })
```

`compiled`, `ContextOf`, `SidesOf`, `MakeRetreat` and `LegsAtEase` stand for
whatever the hosting mode provides. The config fields are documented on the
constructors
([tactical](native/src/behavior/monitor_nextsoldier_tactical.rs#L61-L82),
[scenario](native/src/behavior/monitor_nextsoldier_scenario.rs#L70-L93),
[NextLegs](native/src/behavior/main_nextlegs.rs#L32-L45),
[Look](native/src/engine.rs#L1331-L1361)).

### `nextsoldier.engine` (bound servers only)

| Function | What |
|---|---|
| `Insert(bot, action[, me])` | Make `action` the bot's running action: under `CLuaBehaviour` on a NextBot, or as the root on a NextSoldier |
| `InsertGroup` / `UpdateGroup` / `EndGroup` / `GroupStack` | The second tree that runs beside the main one (NextLegs) |
| `Event(bot, name, ...)` | Deliver an event through the engine's own `OnCommandString`, so the engine's priorities and pending results apply |
| `Query(bot, name, ...)` | Ask from the innermost action outward; returns the first answer |
| `Command(bot, text)` | The same as `nb_command` |
| `End(bot)` | Run every `OnEnd` while the bot still exists |
| `Pace(soldier)` / `Update(soldier, dt)` | Take the main tree off the engine's schedule and run it when Lua says |
| `Look`, `LookWatch`, `LookClock`, `LookLines` | Configure the head once. After that, Rust turns it every tick |
| `GroupPush`, `GroupSpacing`, `Separation` | The boids separation push |
| `Stack(bot)`, `Live()`, `ShouldHurry(bot)` | Debugging: the engine's own stack, the live action count, the engine's query walk |
| `TacticalMonitor{}`, `ScenarioMonitor{}`, `NextLegs{}` | Configs for the native action kinds |

The function table is at
[engine.rs L1401-L1423](native/src/engine.rs#L1401-L1423).

## Building and testing

```sh
cd native
cargo test                                          # pure models, layout offsets, PE/RTTI reader
cargo build --release --target x86_64-pc-windows-msvc  # gmsv_nextsoldier_win64.dll
```

The crate needs foundation's crate checked out next to this repository
(`../foundation/native`, relative to the repository root). Two tests read a
real `server.dll` from a CrossOver bottle under `$HOME` and pass silently
when it is not there
([image.rs](native/src/image.rs#L345-L385), [reach.rs](native/src/body/reach.rs#L94-L111)).
The Lua is tested by the host monorepo's LuaJIT harness (jaycemod:
`.devtools/bin/check_lua.sh nextsoldier`).

## Status

- Only win64 binds. A GMod update can move a checked offset, and the binding
  then refuses at load
  ([layout.rs L1-L5](native/src/layout.rs#L1-L5)).
- The engine delivers `OnInjured`, `OnStuck` and `OnCommandString` to Lua
  actions. Of the queries, only `ShouldHurry` and `ShouldRetreat` are wired
  ([engine.rs L1533-L1544](native/src/engine.rs#L1533-L1544)). Other events
  go through `engine.Event`.
- The per-update cost of the engine-run trees has not been measured against
  the Lua chart
  ([jaycemod `docs/nextsoldier-engine-behaviors.md` L149-L151, L265](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L149-L151)).
  [docs/ARCHITECTURE.md § Hot surfaces](docs/ARCHITECTURE.md#5-hot-surfaces)
  lists where to look.
