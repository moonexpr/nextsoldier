# NextSoldier

NextSoldier is a soldier AI for Garry's Mod built on Source's NextBot. It
covers how a soldier moves (paths, doors, ladders, leaps, rappels), what it
senses (sight, hearing, attention), its body (aim, gaze, gestures, voice) and
its behaviours. It ships as a GMod addon (`addon.json`) and has two
Rust binary modules: `gmsv_nextbot2_win64.dll`, NextBot2's engine, which every bot needs, and
`gmsv_nextsoldier_win64.dll`, the soldier's kinds of action on it, which it
reaches only through the engine's versioned C interface
([`docs/nextbot2-split-plan.md`](docs/nextbot2-split-plan.md) §4). On a win64
or linux64 server they run a soldier's behaviours as the engine's own
`Action<CLuaNextBot>` objects, so they live inside the real `IIntention` and
`Behavior` and no Lua copy of the statechart is needed
([`native/src/lib.rs`](native/src/lib.rs)).

NextSoldier only describes the soldier. Strategy (fire teams, squads, lanes,
scenarios) is in the separate `wartactics` addon, and rounds and teams are
the job of whatever mode hosts the soldiers. The two addons meet only in
`wartactics.bridge`
([jaycemod `docs/ns-split.md`](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-split.md#L10-L20)).

For memory layout, FFI, concurrency, a feature comparison with GMod's NextBot,
the SDK 2013 `CTFBot` and Left 4 Dead 2's bots, and the community projects that
push NextBot further (sigsegv-mvm, Actions, CBaseNPC, NavBot), see
**[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)**. For what a soldier costs per
tick, what many-agent NextBot work elsewhere does about it, and what has been
done here, measured against 32 active agents, see
**[docs/PERFORMANCE.md](docs/PERFORMANCE.md)**.
What the native side has replaced of the Lua, module by module, is
[docs/lua-audit.md](docs/lua-audit.md); a CTFBot-like consumer of GMod's bot
player, [docs/gmod-player-bot.md](docs/gmod-player-bot.md); the actor, squad and team
batteries, [docs/batteries.md](docs/batteries.md).

## Layout

| Path | What |
|---|---|
| `lua/nextsoldier/sh_init.lua` | The loader. It `require`s the binary when it is installed and includes every file on a line of its own, in dependency order ([L13-L82](lua/nextsoldier/sh_init.lua#L13-L82)) |
| `lua/nextsoldier/` | The soldier's collections: `world`, `body`, `locomotion`, `senses`, `behavior`, `squad`, `player`, plus `host` (the port a mode implements) and `base` (the DrGBase interface the base entity reimplements) |
| `lua/entities/base_nextbot2/` | The NextBot base: GMod's `base_nextbot` remade on NextSoldier, TF2-shaped (no coroutine, no `MoveToPos`). `init.lua` builds `self.state.{body, life, loco, senses, net, cache}` and adopts its behaviour (`ENT.Behavior`, an engine `Action` registered by name) at its root in place of `CLuaBehaviour`, (`sv_main.lua`); legs are no part of it, a bot equips them itself (`engine.InsertGroup`); each component's update lives in its own `sv_*.lua` ([init.lua L1-L10](lua/entities/base_nextbot2/init.lua#L1-L10)). Needs the binary |
| `lua/entities/base_nextsoldier/` | The soldier on it: relations and factions, its intention, weapons and aim (`sv_intention`, `sv_weapons`, `sv_aim`) ([init.lua L1-L5](lua/entities/base_nextsoldier/init.lua#L1-L5)) |
| `lua/nextbot2/player.lua`, `lua/nextbot2/player/`, `lua/nextbots/` | The CLuaNextBotPlayer: a bot player run by a Lua class, as a CLuaNextBot is by its ENT. `nextbot2.player` registers classes (`Register`, `Get`), loads them from the `nextbots/` folders on the server (`LoadFolders`; clients simulate no input controller, so nothing of it is sent), and makes bots of them (`Create`, `Attach`), each with an input controller of its own (`InputController(ply)`; every input controller method takes the player as `me`). Needs the binary: without it none is made, and `Refused` says why; `base_nextbot_player` (in `lua/nextbots/`) is `base_nextbot2`'s interface on a player, plus console commands (`RunCommand`, `commands`) and a user command it is given (`SetUserCmd`, `usercmd`); `actors` are what its locomotion, body and vision answer the engine |
| `lua/includes/modules/responserules*.lua`, `scripts/responserules/` | Response rules: what a soldier says, and when |
| `native/` | The Rust crate (`cdylib` + `rlib`). It depends on foundation's crate by path at `../../foundation/native` ([Cargo.toml](native/Cargo.toml#L12)) |
| `native/src/memory/layout.rs` | GMod's win64 NextBot object layout: slots, offsets and `#[repr(C)]` structs |
| `native/src/memory/image.rs` | Reads PE32+ and MSVC RTTI to find classes and vtables in the running `server.dll` |
| `native/src/engine/binding.rs` | The binding: cloned vtables, hooks that call Lua, and the `nextbot2.engine` library |
| `lua/includes/modules/action_registry.lua` | The actions a NextBot runs, registered by name as player classes are (`Register`, `Get`, `New`): a global, loaded with `require("action_registry")` |
| `native/src/nb_intention/root.rs` | The root a NextBot adopts in `CLuaBehaviour`'s place: which of `CLuaBehaviour`'s slots it keeps (the `NEXTBOT` hooks' handlers) and which are ours, checked slot by slot against the running binary |
| `native/src/behavior/` | `main_nextsoldier` (a bot player's intention), `main_nextbot` (a NextBot's intention with legs), `main_nextlegs` (the tree that runs beside them), and the native `TacticalMonitor` and `ScenarioMonitor`. These three are pure `Act`s (`act.rs`): decisions only, no vtable, pointer or Lua stack. An `Act` may answer any of Action's own hooks (InitialContainedAction, OnStart, Update, OnEnd, OnSuspend, OnResume), all nineteen `INextBotEventResponder` events, and the `ShouldHurry`/`ShouldRetreat` queries; `native/nextsoldier/src/engine/act_bind.rs` binds every `Act` to the engine, at the slots `native/api/src/memory/action_layout.rs` holds |
| `native/src/body/` | `look` (IBody head aim, run every tick), `attention` (the focus model, which also has a Lua twin), `reach` (engine functions read from the Lua glue) |
| `native/src/{locomotion,vision,outcome,scenarios}.rs` | Plain-Rust models that the tests cover: group separation, closest known entity, action results, the scenario registry |
| `native/src/engine/unbound.rs` | The entry point on any build other than win64 and linux64. It publishes `nextbot2.engine` as refused and gives the reason |
| `native/src/nb_player/component.rs`, `native/src/nb_player/component_slots.rs`, `native/src/nb_player/override_bind.rs` | A bot player's `ILocomotion`, `IBody` and `IVision` answering from an implementation, a Lua table or a component in Rust (`engine.OverrideComponent`). `component.rs` is the pure interface: the `Locomotion`, `Body` and `Vision` traits, a typed method per slot, made from the one table of the slots an override may take (`component_slots.rs`, as MSVC lays out the SDK's interfaces). `override_bind.rs` is the lifting: a hook per slot that dispatches to the implementation (a Lua table is one, `LuaComponent`) and otherwise falls back to the component's own slot |

## How it loads

1. The hosting mode installs a host (`nextsoldier.host.Install`, a
   `core.port` with `Movement`, `PlayerFactions`, `FactionEnemy`,
   `PathClearance`, `PathDebug`, `GazeUpdate`, `Marksmanship` and
   `SolidMask`) before it makes any soldier
   ([host.lua](lua/nextsoldier/host.lua#L1-L40)).
2. `nextbot2/sh_init.lua` runs, then `nextsoldier/sh_init.lua`. On a server
   where the binaries are installed, each requires its own first:
   `require("nextbot2")`, whose `gmod13_open` reads `server.dll` and checks
   the classes, slot counts, offsets and function bytes. If everything
   matches, it publishes `nextbot2.engine`, `player.CreateNextBot2` and its
   interface in Lua's registry (`NextBot2Interface001`). Otherwise it
   publishes `nextbot2.engine.refused` with the reason and leaves the engine
   untouched (`engine.rs`, `gmod13_open`). Either way it also publishes
   `nextbot2.body.attention` and `nextbot2.locomotion.path_cost`. Then
   `require("nextsoldier")` finds the interface, registers `TacticalMonitor`,
   `ScenarioMonitor` and `NextLegs` with the engine and publishes their
   constructors at `nextsoldier.engine`, or that table refused, saying why
   (`native/nextsoldier/src/engine/open.rs`).
3. The loader then includes the Lua collections. The native `attention`, if
   present, is used in place of its Lua twin
   ([sh_init.lua L42-L51](lua/nextsoldier/sh_init.lua#L42-L51)). Most files
   load by `LoadServer`, on the server alone: clients simulate no bot's input controller.
   Only what a client's own files read loads by `Load`, sent to clients and run
   there: the two hosts, gaze, noise, `nextbot2.behavior`'s queries and the
   nb2_* view's model and wire. `action_registry` and its check are the
   server's too.

Clients always run Lua. The binary is server-only: win64 binds whole, and
linux64 (GMod's x86-64 branch, `bin/linux64/server.so`) binds the engine's
statechart (actions, the root, legs, native kinds), a bot's vision and body, a
flyer's physics, a bot player's keys, and the engine's path search and follower
(what has been checked live is under [Status](#status)). On both, a part the
running server does not hold as read refuses by name. Each engine's layout is one value of
each row in [layout.toml](native/layout.toml) and [api/layout.toml](native/api/layout.toml),
which `build.rs` makes the constants of [layout.rs](native/src/memory/layout.rs) and its calling
convention is [platform.rs](native/api/src/memory/platform.rs)'s. Any other
build (32-bit Linux) loads but does not bind
([unbound.rs](native/src/engine/unbound.rs#L1-L7)).

## Using it

**An NPC.** Derive from `base_nextbot2` (any NextBot) or `base_nextsoldier`
(a soldier), and name what it runs, by name in `action_registry`, as a
player class is named:

```lua
-- its behaviour, the root of its Behavior in CLuaBehaviour's place
local Mine = action_registry.Register("Mine", {}, "NextSoldier")   -- or "NextBot2"
function Mine:Update(me, interval)
	action_registry.Get("NextSoldier").Update(self, me, interval)
	-- ...
	return self:Continue()
end
ENT.Behavior = "Mine"
function ENT:GetInitialAction() return action_registry.New("FirstThing") end  -- what its behaviour contains
-- optional legs, the tree beside it, which its intention runs after it: equipped by the bot itself
function ENT:Initialize()
	BaseClass.Initialize(self)
	nextbot2.engine.InsertGroup(self, action_registry.New("MyLegs"), self)
end
```

The `NEXTBOT` hooks (`ENT:OnInjured`, `ENT:OnKilled`, ...) still fire: the
binary keeps `CLuaBehaviour`'s handlers on the root. `BehaveStart` and
`BehaveUpdate` do not run. `NextBot2`'s update keeps the bot's pace;
`NextSoldier`'s runs the soldier's Lua intention (sight, enemy choice, chase
or back off, attack) and contains the class's `ENT:GetInitialAction()`
([base_nextbot2 init.lua L57-L107](lua/entities/base_nextbot2/init.lua#L57-L107);
[sv_main.lua](lua/entities/base_nextbot2/behavior/sv_main.lua#L1-L35);
[base_nextsoldier init.lua L61-L80](lua/entities/base_nextsoldier/init.lua#L61-L80)).
`action_registry` keeps the classes' metatables: a class reads through to
its base, takes its base's metamethods, and is refilled in place when its
file is loaded again; `Action.Extend(name)` registers through it
([action_registry.lua](lua/includes/modules/action_registry.lua#L1-L26)).
Movement is one of three intents, each a move its locomotion keeps and walks every tick:

| Intent | Use | Repaths when |
|---|---|---|
| `ENT:ChasePath(target[, how])` | a moving entity | its path is at least 0.5 s old, and its goal moved more than 32 u or a third of the distance, or the path is older than 0.5 s |
| `ENT:FollowPath(goal[, how])` | a goal that stays put, or nearly | its goal moves more than 64 u, or its path is older than 2 s |
| `ENT:PrecisePath(goal[, how])` | a spot to stand on exactly | its goal moves more than 8 u |

In every mode a path that finds no way holds its goal for `0.005 × distance`
seconds (at most 2) before trying again, unless the goal moves away; and the
same goal asked by another tool keeps its path, retuned
(`Pursuit.Decide`).

The thresholds are in
[`locomotion/pursuit.lua`](lua/nextbot2/locomotion/pursuit.lua#L24-L53).

**A bot player.** `nextbot2.engine.CreateBotPlayer(name)` creates a
`NextBotPlayer` and swaps its plain `IIntention` vtable for one that owns an
engine `Behavior`
([main_nextbotplayer.rs](native/src/nb_intention/main_nextbotplayer.rs)).
Then:

```lua
local engine, kinds = nextbot2.engine, nextsoldier.engine
local bot = engine.CreateBotPlayer("Soldier")
-- the main tree: each config is checked by its constructor (native/nextsoldier/src/engine/act_bind.rs)
engine.Insert(bot, kinds.TacticalMonitor({
	scenario = kinds.ScenarioMonitor({ choose = Choose, monitors = MONITORS, behaviors = BEHAVIORS }),
	retreat = MakeRetreat,       -- function(me) -> an action table
}))
-- the tree beside it (NextLegs)
engine.InsertGroup(bot, kinds.NextLegs({ initial = LegsAtEase }))
-- the head: configured once, then turned in Rust every tick
engine.SetupLook(bot, { settle = ..., steady_rate = ..., turn_rate = ..., interval = ..., sources = { ... } })
```

`compiled`, `ContextOf`, `SidesOf`, `MakeRetreat` and `LegsAtEase` stand for
whatever the hosting mode provides. The config fields are documented on the
constructors
([tactical](native/nextsoldier/src/engine/act_bind.rs#L255-L257),
[scenario](native/nextsoldier/src/engine/act_bind.rs#L380-L385),
[NextLegs](native/nextsoldier/src/engine/act_bind.rs#L435-L436),
[SetupLook](native/src/engine/binding.rs#L1476-L1506)).

### `nextbot2.engine` (bound servers only)

| Function | What |
|---|---|
| `SetupNextBot2(bot, action[, me])` / `IsNextBot2(bot)` | Put `action` at a NextBot's root in `CLuaBehaviour`'s place, keeping its `NEXTBOT` hooks' handlers (from `Initialize`); whether it still is |
| `Insert(bot, action[, me])` | Make `action` the bot's running action: under its root on a NextBot (`CLuaBehaviour`, or the one it adopted), or as the root on a NextSoldier |
| `InsertGroup` / `EndGroup` / `GroupStack` | The legs, the second tree beside the main one (NextLegs): its intention runs them after the main tree and tells them the engine's events after it, on a NextBot as on a NextSoldier |
| `Event(bot, name, ...)` | Deliver an event through the engine's own `OnCommandString`, so the engine's priorities and pending results apply |
| `Query(bot, name, ...)` | Ask from the innermost action outward; returns the first answer |
| `Command(bot, text)` | The same as `nb_command` |
| `End(bot)` | Run every `OnEnd` while the bot still exists (an adopted root is not ended, only what it holds) |
| `SetManualUpdate(soldier)` / `Update(soldier, dt)` | Take the main tree off the engine's schedule and run it when Lua says |
| `SetupLook`, `LookWatch`, `LookClock`, `LookLines` | Configure the head once. After that, Rust turns it every tick |
| `GroupPush`, `GroupSpacing`, `Separation` | The boids separation push |
| `Stack(bot)`, `GetActionCount()`, `ShouldHurry(bot)` | Debugging: the engine's own stack, the count of live actions across every bot, the engine's query walk |
| `SetActionObserver(fn)` / `SetActionObserver(nil)` | Debugging: `fn(me, event, name, reason, other)` is told each Lua action's `"start"`, `"end"`, `"suspend"` and `"resume"` as the engine applies it, with the reason its result gave (why it was started; why it ended or was suspended; for a resume, why what covered it is done) and the other action of it. Nothing is called into Lua while none is set. NextSoldier's `nb2_track` sets it (`debug/sv_trace.lua`) |
| `OverrideComponent(ply, kind, table)` / `RestoreComponent(ply, kind)` / `OverriddenComponents(ply)` | A bot player's `"locomotion"`, `"body"` or `"vision"` answers the engine from `table`: each method it defines (`component_slots.rs`'s `SLOTS`) takes its slot in a copy of the component's vtable and is called `(table, ply, ...)`; answering nil leaves the call to the component. `OverrideComponentRefused[kind]` says why a kind cannot be overridden on this binary |
| `TacticalMonitor{}`, `ScenarioMonitor{}`, `NextLegs{}` | Configs for the native action kinds |

The function table is at
[engine.rs L1546-L1580](native/src/engine/binding.rs#L1546-L1580).

## Building and testing

```sh
cd native
cargo test --workspace                              # pure models, layout offsets, PE/RTTI reader
NEXTSOLDIER_SERVER_DLL=.../garrysmod/bin/win64/server.dll cargo test --workspace  # and against a real server.dll
cargo build --release --workspace --target x86_64-pc-windows-msvc  # nextbot2.dll, nextsoldier.dll
# installed as gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll
```

The crate needs foundation's crate checked out next to this repository
(`../foundation/native`, relative to the repository root). Three tests read a
real `server.dll`: the one `NEXTSOLDIER_SERVER_DLL` names (steamcmd's app
4020, `+@sSteamCmdForcePlatformType windows`), else one in a CrossOver bottle
under `$HOME`; they pass silently when there is none, so run them with one:
`NEXTSOLDIER_SERVER_DLL="$(.workbench/bin/fetch_server_dll.sh DIR)" cargo test` fetches it with
SteamCMD in Docker
([image.rs](native/src/memory/image.rs#L257-L274), [reach.rs](native/src/nb_body/reach.rs#L93-L104), [root.rs](native/src/nb_intention/root.rs#L158-L179)).
A live run: `.workbench/bin/run_srcds_smoke.sh DIR` builds both DLLs, the engine with the `probe` feature
(EventProbe, an act that notes every hook it hears; never in a shipped build), runs GMod's win64
server from `DIR` under Wine in Docker on gm_construct, and prints what
`.workbench/bin/srcds_smoke/ns_smoke.lua` saw: the native acts' stacks, each hook the probe heard,
and `engine.DrainPanicPool()`.
The Lua is tested by the host monorepo's LuaJIT harness (jaycemod:
`.workbench/bin/check/check_lua.sh nextsoldier`). The pure Lua models with tests of their own here run
under plain LuaJIT from the repository root: `luajit tests/lua/components_test.lua` and
`luajit tests/lua/architecture_test.lua`.

## Status

- `engine.OverrideComponent` answers a bot player's `IBody` and `IVision` from Lua, their slots held
  by a test to those `actor.rs` reads from the binary. Its `ILocomotion` answers too:
  the class's slot order (103 slots under MSVC, the SDK's 102 and GMod's one extra) is read
  from the binary and held by a test on both engines. On linux64 a plain bot player's three
  components have answered from Lua on a live server (the smoke run), and CLuaNextBotPlayers
  with their own intentions have fought an 8v8 war on one, walked by the engine's
  `PathFollower` as on win64, on `ctf_2fort` alone ([ARCHITECTURE §1.1](docs/ARCHITECTURE.md#11-adopting-the-cluanextbotplayer)).
- On linux64 a NextBot's vision and body bind (`engine.Components`, `SetupVision`,
  `SetupBody`, a bot player's `"locomotion"`, `"body"` and `"vision"` actors), and a flyer's
  physics (`engine.SetupFlight`'s reads of and pushes on `vphysics.so`'s `CPhysicsObject`, held
  on a live server to GMod's own `PhysObj` methods, an order flown; `nextbot_cscanner` itself
  has not run there), and a bot player's keys (`engine.Press<X>Button`,
  `Release<X>Button`, `SetButtonScale`: pressed on a live server, carried by its commands,
  and walked on where its locomotion answers a run speed), and the native path cost reads a
  nav area directly (`path_cost.Direct`: 8691 links of a live search priced as the areas' own
  Lua methods price them). `engine.ComputePath` binds there another way: GCC inlined
  `Path::Compute` into GMod's Lua method, which builds its own cost, so the binding writes an
  operator of ours into the one slot of that cost's vtable (a word of server.so's read-only
  data, put back as the module closes) and calls GMod's method; a live search ends where
  `Path:Compute` with the native cost does, and GMod's own generators run as before. Its offsets are read
  from one build (27328237), and the live smoke run
  (`.workbench/bin/run_srcds_smoke_linux.sh`) has run on that build alone.
- A GMod update can move a checked offset, and the binding
  then refuses at load
  ([layout.rs L1-L5](native/src/memory/layout.rs#L1-L5)).
- The engine delivers `OnInjured`, `OnStuck` and `OnCommandString` to Lua
  actions. Of the queries, only `ShouldHurry` and `ShouldRetreat` are wired
  ([engine.rs L1710-L1735](native/src/engine/binding.rs#L1710-L1735)). Other events
  go through `engine.Event`. An adopted root keeps `CLuaBehaviour`'s
  handlers, so its own `OnInjured` and `OnStuck` are the bot's `NEXTBOT`
  hooks, not its table's; the actions under it hear them as above.
- `engine.SetupNextBot2` and `base_nextbot2` are checked against the binary's slots
  and by an offline run of the bases through a life, not yet on a live
  server.
- The per-update cost of the engine-run trees has not been measured against
  the Lua chart
  ([jaycemod `docs/nextsoldier-engine-behaviors.md` L149-L151, L265](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L149-L151)).
  [docs/PERFORMANCE.md § Hot surfaces](docs/PERFORMANCE.md#1-hot-surfaces)
  lists where to look.
