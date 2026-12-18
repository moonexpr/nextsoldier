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
([jaycemod `docs/ns-split.md`](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-split.md)).

## The reference

The Lua API is documented on the reference site,
**[moonexpr.github.io/nextsoldier](https://moonexpr.github.io/nextsoldier/)**, built from
`docs/reference/` and the source's own descriptions (`mkdocs.yml`). Every function, its parameters
and its realm are there, and the site is checked against the source on every push. This README
points to it and cites no line of the source. Start with
[What NextBot2 and NextSoldier are](https://moonexpr.github.io/nextsoldier/getting-started/overview/),
[How they load](https://moonexpr.github.io/nextsoldier/getting-started/loading/) and
[The host a gamemode installs](https://moonexpr.github.io/nextsoldier/getting-started/host/).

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
| `addon.json`, `lua/autorun/nextsoldier.lua` | The addon. Its autorun loads foundation, then `nextbot2/sh_init.lua` and `nextsoldier/sh_init.lua`, and installs GMod's own answers as the host until the gamemode installs its own |
| `lua/nextbot2/` | NextBot2, the NextBot base, which reads nothing of NextSoldier. Its loader `sh_init.lua` requires the binary where it is installed and includes every file on a line of its own. Its collections are `world`, `body`, `locomotion`, `vision`, `behavior`, `components`, `player` and `debug`, with `host`, `contract` and `npc` beside them and `extensions` (GMod's `navmesh`, nav areas, nav ladders and `Path`, taken further) |
| `lua/nextsoldier/` | NextSoldier, the soldier on NextBot2. Its loader `sh_init.lua` requires its own binary where it is installed. Its collections are `body`, `locomotion`, `behavior` and `squad`, with `host` beside them |
| `lua/entities/` | `base_nextbot2`, the NextBot base entity, a composition root whose components each keep their own `sv_*.lua`; `base_nextsoldier`, the soldier on it; `nextbot_cscanner`, HL2's city scanner as a flyer on `base_nextbot2`; `npc_pathfollower`, the path follower's bench; and the map entities `info_annotator` and `func_nav_prerequisite` |
| `lua/nextbots/` | The bot player classes: `base_nextbot_player` (`base_nextbot2`'s interface on a player), `player_walker` (a bot player any gamemode can put in the game) and `player_nextsoldier` |
| `lua/includes/modules/` | The global libraries: `action_registry` (the actions a NextBot runs, registered by name as player classes are), `nav_notes` (the annotations dropped on the nav mesh), and `responserules` with `responserules_script` |
| `lua/weapons/gmod_tool/stools/ns_pathfollower.lua` | The Path Follower tool, which drives `npc_pathfollower` |
| `scripts/responserules/`, `lua/autorun/server/responserules.lua` | The response rules: what a soldier says, and when |
| `nextbot2.fgd` | Hammer's FGD for the map entities `info_annotator` and `func_nav_prerequisite` |
| `examples/` | Three small addons on NextBot2, each with its own `addon.json`: `nextbot2_haunted_doll` (an NPC, `npc_haunted_doll`), `nextbot2_route_courier` (an NPC, `npc_route_courier`) and `nextbot2_troublebot` (a bot player class, `player_troublebot`). The reference site quotes them, and its check holds each quote to the file it names |
| `native/` | A Cargo workspace of three crates. The root crate, `nextbot2` (`native/src/`), builds `gmsv_nextbot2`, the engine binding; `native/api/` is `nextbot2_api`, the C interface it publishes; `native/nextsoldier/` builds `gmsv_nextsoldier`, the soldier's kinds of action. The root crate depends on foundation's crate by path at `../../foundation/native` |
| `native/src/memory/` | GMod's object layouts (`layout.rs`, whose constants `build.rs` makes from `layout.toml`), the PE32+ and MSVC RTTI reader (`image.rs`), the ELF reader (`elf.rs`), x86 and the hook kit |
| `native/src/engine/` | The binding to the server and to Lua: `binding.rs` (cloned vtables, hooks that call Lua, and the `nextbot2.engine` library) and `unbound.rs`, the entry point on any build other than win64 and linux64, which publishes `nextbot2.engine` as refused and gives the reason |
| `native/src/nb_intention/` | `root.rs` (the root a NextBot adopts in `CLuaBehaviour`'s place, keeping the `NEXTBOT` hooks' handlers), `main_nextbotplayer.rs` (a bot player's intention), `main_nextbot.rs` (a NextBot's intention with legs) and `kinds.rs` (the registry of native kinds) |
| `native/src/nb_body/`, `native/src/nb_attention/` | `look` (the head's aim, turned every tick), `reach` and a NextBot's body; the attention model, which has a Lua twin |
| `native/src/nb_locomotion/`, `native/src/nb_vision/` | Path cost, compute, fit and follow, the path pricers other binaries register, a group's spacing and the flyer; a NextBot's vision, what it knows and its relations |
| `native/src/nb_player/` | A bot player: its input and keys, its locomotion and body by its measures, the path the engine's follower walks it along, and its components answering the engine from Lua (`component.rs`, `component_slots.rs`, `override_bind.rs`) |
| `native/api/src/` | The interface the binaries share: the `Act` (`nb_intention/act.rs`: decisions only, no vtable, pointer or Lua stack), the slots of an engine `Action` (`memory/action_layout.rs`) and the path pricers' registration (`nb_locomotion/path_pricer.rs`) |
| `native/nextsoldier/src/` | NextLegs and the native `TacticalMonitor` and `ScenarioMonitor` (`nb_intention/`), the binding of every `Act` to the engine with its config checked (`engine/act_bind.rs`), and a strategy's walker as a path pricer (`nb_locomotion/`) |
| `docs/reference/`, `mkdocs.yml` | The reference site's pages |
| `docs/` | Design notes and plans |
| `tests/lua/` | The tests of the pure Lua models, run under plain LuaJIT |
| `.workbench/bin/` | The project's tools: the reference checks, the server DLL fetch and the smoke runs |

## How it loads

1. The hosting mode installs a host (`nextsoldier.host.Install`, a
   `core.port` with `Movement`, `PlayerFactions`, `FactionEnemy`,
   `PathClearance`, `PathDebug`, `GazeUpdate`, `Marksmanship` and
   `SolidMask`) before it makes any soldier
   ([The host a gamemode installs](https://moonexpr.github.io/nextsoldier/getting-started/host/)).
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
   ([How they load](https://moonexpr.github.io/nextsoldier/getting-started/loading/)). Most files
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
([unbound.rs](native/src/engine/unbound.rs)).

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
([base_nextbot2](https://moonexpr.github.io/nextsoldier/nextbot2/base-nextbot2/),
[base_nextsoldier](https://moonexpr.github.io/nextsoldier/nextsoldier/base-nextsoldier/)).
`action_registry` keeps the classes' metatables: a class reads through to
its base, takes its base's metamethods, and is refilled in place when its
file is loaded again; `Action.Extend(name)` registers through it
([action_registry](https://moonexpr.github.io/nextsoldier/nextbot2/action-registry/)).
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
[`extensions/pursuit.lua`](lua/nextbot2/extensions/pursuit.lua), and each intent is described
under [base_nextbot2's movement](https://moonexpr.github.io/nextsoldier/nextbot2/base-nextbot2/).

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
whatever the hosting mode provides. The config fields are documented with the
constructors on [nextsoldier.engine](https://moonexpr.github.io/nextsoldier/nextsoldier/engine/),
and `SetupLook` and the rest of the engine's functions on
[nextbot2.engine](https://moonexpr.github.io/nextsoldier/nextbot2/engine/).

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
([image.rs](native/src/memory/image.rs), [reach.rs](native/src/nb_body/reach.rs), [root.rs](native/src/nb_intention/root.rs)).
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
  `SetupBody`, a bot player's `"locomotion"`, `"body"` and `"vision"` components), and a flyer's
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
  ([How they load](https://moonexpr.github.io/nextsoldier/getting-started/loading/)).
- The engine delivers `OnInjured`, `OnStuck` and `OnCommandString` to Lua
  actions. Of the queries, `ShouldHurry`, `ShouldRetreat` and `IsHindrance` are wired to
  the engine's slots
  ([nextbot2.engine](https://moonexpr.github.io/nextsoldier/nextbot2/engine/)). Other events
  go through `engine.Event`. An adopted root keeps `CLuaBehaviour`'s
  handlers, so its own `OnInjured` and `OnStuck` are the bot's `NEXTBOT`
  hooks, not its table's; the actions under it hear them as above.
- `engine.SetupNextBot2` and `base_nextbot2` are checked against the binary's slots
  and by an offline run of the bases through a life. An adopted root has also run on a
  live server, srcds under Wine (the live checks recorded on issue #2).
- The per-update cost of the engine-run trees has not been measured against
  the Lua chart
  ([jaycemod `docs/nextsoldier-engine-behaviors.md`](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md)).
  [docs/PERFORMANCE.md § Hot surfaces](docs/PERFORMANCE.md#1-hot-surfaces)
  lists where to look.
