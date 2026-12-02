# NextBot2 apart from NextSoldier

**Status: §4 approved (2026-12-02); phases 0–2 done (Lua: `lua/nextbot2/`, `nextbot2.*`, held by
`tests/nextbot2_stands_alone_test.lua` and the layers test); phase 3 next. The debug layer's
console commands become `nb2_*` (the operator): `nb2_debug_select` (since
`nb2_select` is the trace layer's), `nb2_debug`, `nb2_debug_filter`,
`nb2_dump`, `nb2_behavior_print`.**

**Goal (the operator, 2026-12-02):** "an architecture which permits running a
plain NextBot2 set-up without needing any NextSoldier code." A server with
foundation, `lua/nextbot2/`, `base_nextbot2` and `gmsv_nextbot2` alone spawns a
class on `base_nextbot2` that walks, sees, and runs its behaviour. NextSoldier
is a library on NextBot2, as `CTFBot` is on NextBot.

**Decided:** NextBot2 becomes a layer inside this addon first (`lua/nextbot2/`,
the globals `nextbot2.*`), held by a layers test; its own addon and repository
is a later, mechanical step (§5, phase 6). Natively, two binary modules:
`gmsv_nextbot2` and `gmsv_nextsoldier` on it.

## 1. What couples them today

**Lua.** `base_nextbot2` reads 17 `nextsoldier.*` modules, nearly all of them
NextBot2's own work filed under NextSoldier's name:

| `base_nextbot2` file | reads |
|---|---|
| `init.lua` | `behavior.action`, `behavior.battery`, `components`, `components.standins`, `host`, `bots`, `engine` |
| `shared.lua` | `engine`, `host`, `behavior.battery` |
| `behavior/sv_main.lua` | `behavior.action`, `engine` |
| `locomotion/sv_locomotion.lua` | `host`, `components`, `engine`, `locomotion.path_cost`, `debug.route_record` |
| `locomotion/sv_model.lua` | `body.noise`, `locomotion.path_delegate`, `player.actors` (comments) |
| `locomotion/sv_jumps.lua` | `host`, `world.nav_gaps` |
| `body/sv_body.lua` | `components`, `engine`, `senses.sight` |
| `body/sv_melee.lua`, `sv_speech.lua` | `body.melee_interval`, `body.sentences` |
| `vision/sv_vision.lua` | `body.gaze`, `body.watching`, `behavior.action`, `host`, `senses.sight`, `engine` |

Outside the addon, 56 files (the gamemode, wartactics, the dev workbench,
tests) read these modules by their `nextsoldier.*` names.

**Native.** One crate, `gmsv_nextsoldier`, is NextBot2's engine but for two
files: `monitor_nextsoldier_tactical.rs` and `monitor_nextsoldier_scenario.rs`
(the soldier's `TacticalMonitor` and `ScenarioMonitor`), and their bindings in
`act_bind.rs`. The engine names them in a static list
(`engine.rs`, `KINDS`), so it cannot run without them, and their bindings
reach into the engine's internals (`engine::with_config`, `action_from_top`,
`intention_answer`, `made_by`, `interned`, `tail`, `call_with_config`,
`call_with_me`, `binding().action`). `main_nextsoldier.rs` is a bot player's
intention (main tree, legs, head) and nothing a soldier owns: it is
NextBot2's, renamed.

## 2. The split

**NextBot2** (`lua/nextbot2/`, `nextbot2.*`; `gmsv_nextbot2`):

| Collection | Modules |
|---|---|
| root | `engine` (the binary's table), `host` (the `NEXTBOT` port), `bots`, `components` (+ `standins`), `action_registry` (stays a global) |
| `behavior` | `action`, `battery`, `intention`; the contract's events and queries (`EVENTS`, `QUERIES`, `YES_NO_QUERIES`, `Responder`) |
| `body` | `attention`, `gaze`, `watching`, `noise`, `player_body`, `sentences`, `melee_interval` |
| `senses` | `sight` |
| `locomotion` | `path_cost` (native), `path_delegate` |
| `world` | `doors`, `portal`, `nav_gaps`, `nav_stairs`, `ClipFor`, `BrushSweep` |
| `extensions` | `nav_ladder`, `nav_area`, `navmesh`, `pursuit`, `path` |
| `player` | the CLuaNextBotPlayer: `usercmd`, `commands`, `actors`, `base_nextbot_player` |
| `debug` | the `nb2_*` layer (`model`, `wire`, `sv`, `cl`, `cl_menu`, `trace`, `route_record`, `sv_trace`) |
| entities | `base_nextbot2` |
| native | everything but the two monitors; `main_nextsoldier.rs` renamed `main_nextbotplayer.rs`; `player.CreateNextSoldier` becomes `player.CreateNextBot2` |

**NextSoldier** (`lua/nextsoldier/`, `nextsoldier.*`; `gmsv_nextsoldier`):
`host` (the `SOLDIER` port: `PlayerFactions`, `FactionEnemy`, `GazeUpdate`),
`behavior.group_identity`, `gib_behaviors`, `ctfbot`, `squad/*`,
`body.gestures`, `body.responserules`, `body.weapons`, the soldier's port
methods (`Announce`, `Gesture`), the response rules (modules, autorun,
`scripts/responserules/`), `base_nextsoldier`, `npc_pathfollower` (it is
driven by the soldier's legs); natively, the two monitors.

Two to settle as they move, by the rule "does a plain NextBot2 need it?":
`body.weapons` and `body.sentences` (a plain bot may hold a weapon and speak;
if `sv_melee`/`sv_speech` stay in `base_nextbot2`, their modules come with
them), and `main_nextlegs.rs` (a second stack is NextBot2's mechanism,
`ENT.Legs`; NextLegs's soldier content is Lua, so it goes to NextBot2).

## 3. The rule that holds it

One test, written first: `nextbot2.*`, `base_nextbot2` and `gmsv_nextbot2`
read nothing of `nextsoldier`. In Lua, an extension of
`tests/foundation_layers_test.lua`: a `nextbot2` rank below `nextsoldier` and
`wartactics`, listing today's crossings as PENDING with their destination, as
foundation's bound-out modules are, so a new crossing fails and each phase
empties the list. Natively, Cargo's own graph: `gmsv_nextbot2`'s crate does
not depend on `nextsoldier`'s, and `nextsoldier`'s depends only on the
interface crate (§4).

## 4. The native interface (for approval)

Two DLLs share no Rust: Rust has no stable ABI, and a library crate linked
into both would give each its own copy of the engine's statics (`BINDING`,
the trees, the registry), which must exist once. So they meet over a C ABI,
the way Source's modules meet (`CreateInterface("VEngineServer023")`): one
versioned table of function pointers that `gmsv_nextbot2` owns and hands
over.

**Three crates, one workspace** (`native/`):

| Crate | Builds | Holds |
|---|---|---|
| `nextbot2_api` | rlib | The interface: `#[repr(C)]` types and the `Act` trait, the act-lifting generics (`act_bind`'s `kind::<B>()` and hook trampolines) written against the interface, not `crate::engine`. No statics, no `#[no_mangle]`: safe to link into both |
| `nextbot2` | `gmsv_nextbot2` | The engine (today's crate but the monitors): it fills the interface and publishes it |
| `nextsoldier` | `gmsv_nextsoldier` | The two monitors as `Act`s; depends on `nextbot2_api` and foundation, never on `nextbot2` |

**The interface**, everything the monitors' bindings reach for today and no
more:

```rust
pub const VERSION: u32 = 1; // bumped on any change to the struct

#[repr(C)]
pub struct Kind {                 // an action kind, as engine.rs's Kind is today
    pub name: *const c_char,
    pub slots: *const Slot,       // (slot of the primary or query vtable, what answers it)
    pub slot_count: usize,
    pub constructor: lua_CFunction,
}

#[repr(C)]
pub struct NextBot2 {
    pub version: u32,
    pub size: u32,                       // a newer engine may append; a consumer reads only its own
    pub action: *const ActionLayout,     // the slots read from server.dll, read once, by the engine
    pub register_kind: unsafe extern "C-unwind" fn(*const Kind) -> c_int,
    pub action_from_top: unsafe extern "C-unwind" fn(L, *mut LuaAction) -> ...,
    pub push_config: unsafe extern "C-unwind" fn(L, *mut LuaAction) -> bool,
    pub call_with_config: ...,
    pub call_with_me: ...,
    pub intention_answer: ...,
    pub made_by: ...,
    pub intern: ...,
    pub tail_id: ...,
}
```

**Handed over through Lua**, not the loader: `require("nextbot2")` puts a
light userdata to its static `NextBot2` in the registry under
`"NextBot2Interface001"`; `gmsv_nextsoldier`'s `luaopen` requires
`nextbot2` first, reads the key, refuses a missing one or another version
with an error naming both, and calls `register_kind` for each monitor. Load
order is then Lua's, explicit in `sh_init.lua`, and no DLL looks another up
by file name. The engine's `KINDS` becomes a registry filled at runtime: its
own (`NextLegs`, the probe) at open, others' through `register_kind`, each
refused by name if taken, all of them cleared at close.

**Lifetime.** `gmsv_nextsoldier`'s vtables and functions live in its DLL, so
the engine must not call them after it unloads: on close, NextSoldier ends
its kinds' live actions (`engine.End` on their bots) and unregisters them
before Lua unloads it; the engine refuses an unload while a registered kind
has live actions. Both DLLs close at `lua_close` in reverse order of opening,
which this holds to.

Alternatives weighed:

- **One DLL, NextSoldier's monitors behind a Cargo feature.** Simplest, and a
  plain NextBot2 build has no NextSoldier code in it. But NextSoldier is no
  longer a module a server adds: each set-up is its own build. Kept as the
  fallback if the interface proves costly.
- **The symbol table** (`GetProcAddress(gmsv_nextbot2, "CreateInterface")`, as
  Source does): no Lua in the handshake, but ties NextSoldier to the other
  DLL's file name and platform loader, and to GMod having loaded it first.
- **A Rust `dylib`**: no stable ABI; both must be built by the same compiler
  in one go. Rejected.
- **The monitors in Lua**: no second DLL at all, but puts Lua back in the
  tick ("Lua configures, Rust decides"). Rejected.

## 5. Phases

Each ships alone, its tests first, `check_lua.sh --changed` green in both
passes, and the bots on the dev server unchanged (`dev.reload`, the war's
soldiers fighting as before).

0. **The boundary test** (§3), PENDING holding today's crossings.
1. **The Lua namespace.** `lua/nextbot2/sh_init.lua` loads NextBot2's modules
   (§2) as `nextbot2.*`; `nextsoldier/sh_init.lua` runs after it. Files move
   with `git mv`, so history follows. The 56 readers outside the addon, the
   CLAUDE.md indexes, `tests/suites.lua` (a `nextbot2` group under
   `nextsoldier`) and the harness (`T.NEXTBOT2_INIT`) change in the same
   phase: no aliases. The host splits: `nextbot2.host` holds `NEXTBOT`,
   `nextsoldier.host` `SOLDIER`; the gamemode's host installs on both.
2. **`base_nextbot2` on NextBot2 alone.** Its last readings of NextSoldier
   go (the comments' too); PENDING empty for it. A LuaJIT test loads
   `nextbot2/sh_init.lua` and `base_nextbot2` with `lua/nextsoldier/` out of
   reach and builds a bot of a minimal class.
3. **The kinds registry, in the one crate.** `KINDS` becomes the runtime
   registry; the monitors register through the interface's `register_kind`,
   their bindings use only the interface's functions. Still one DLL: the
   seam is proved before anything is split. Tests: the registry (register,
   refuse a taken name, clear) and a monitor bound through the interface.
4. **The workspace.** `nextbot2_api`, `nextbot2`, `nextsoldier` (§4);
   `gmsv_nextbot2` publishes `nextbot2.engine` and `player.CreateNextBot2`;
   `gmsv_nextsoldier` holds the monitors. `.workbench/gmod.toml`'s native
   modules, `server_root.py`, `check_lua.sh` and the harness's `CRATES` name
   both; the parity and native-pass tests load both.
5. **A plain NextBot2, live.** A server on `base` with foundation and
   NextBot2 alone (no `addons/nextsoldier` mounted, no `gmsv_nextsoldier`):
   a minimal class walks a route, sees a player, runs its behaviour, and is
   removed with no error; then the full set-up on the dev server, the war
   unchanged. This is the phase's acceptance.
6. **Later: its own addon.** `addons/nextbot2` (a `moonexpr/nextbot2`
   repository) holding `lua/nextbot2/`, `base_nextbot2` and the
   `nextbot2_api`/`nextbot2` crates; NextSoldier depends on it as it does
   on foundation.

## 6. Nav annotations (the operator, 2026-12-02)

"Ephemeral navigation mesh annotations with an entity filter ... so nb2
entities can drop in world annotations using Lua to help guide nextbots ...
generic instead of assault, ambush, etc.: `no_pass`, `avoid_pass`,
`prefer_pass`, `must_pass`."

And: "ephemeral annotations are logical entities with a radius, type, and
filter for entities, players, and teams (for sandcastle)."

NextBot2 keeps the war's marks' mechanism (`features.aiwar.marks`: an
`avoid` mark closes areas as a disabled hazard) but none of their nouns: an
annotation is a logical (point) entity, made by Lua and never by the map's
brushes, with a radius (the nav areas it covers), a type (the four kinds
below) and a filter naming whom it binds: entities (classes or instances),
players, and teams (Sandcastle's). It has a life in seconds and despawns once
it expires ("they despawn once they expire"), or sooner when removed. It is Source's own
design, generalised: `nav_entities.cpp`'s `func_nav_avoid` and
`func_nav_prefer` (`CFuncNavCost`: a cost on the areas a brush covers, for
the bots its `tags` and team name), `func_nav_blocker`, and TF2's
`func_nav_prerequisite` (a place a bot must go first). Wetsands' handling of
them (`features/npc/sv_blockers.lua`) is the first caller to fold onto it.

| Kind | Path cost (`wetsands.navsearch`'s told) | Source's |
|---|---|---|
| `no_pass` | the areas closed | `func_nav_blocker` |
| `avoid_pass` | the areas' cost multiplied up | `func_nav_avoid` |
| `prefer_pass` | the areas' cost multiplied down | `func_nav_prefer` |
| `must_pass` | not a cost: the route goes through the area first, a waypoint the search is split at | `func_nav_prerequisite` |

The filter is parsed once as the annotation is made, into sets the search
reads without asking Lua: entity classes and entities, players (a bot player
is one), teams. A NextBot2 entity (or any Lua) drops one as it would spawn
any logical entity; the told a team's searches hold (`navsearch.Told`) is
rebuilt from the live annotations when one changes, never per search.
Scheduled after phase 2, its own plan and tests; the war's marks then become
annotations of these kinds plus the war's own meaning.

## 7. Open questions

1. **The interface** (§4): approve, or take the one-DLL feature build instead.
2. **Console names.** The debug layer's commands are already `nb2_*`; its
   convars are `nextsoldier_nb_*`. Rename them `nextbot2_*` with phase 1, or
   leave them?
3. **The monitors' home.** `TacticalMonitor` and `ScenarioMonitor` are the
   tactics engine's (`wartactics.bridge` builds them). Their native halves
   could live in a wartactics binary instead of NextSoldier's. Out of scope
   here; noted because §4's interface would serve it unchanged.
