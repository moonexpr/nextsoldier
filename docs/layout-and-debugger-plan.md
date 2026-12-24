# Plan: base_nextbot2 by component, library extensions, and a NextSoldier debugger

**Carried out (noted 2026-12-24):** all seven phases are in the tree, and the reference site's pages on
the debugger, the console, the extensions, `npc_pathfollower` and the developer tools describe what
was built. The status below is as it stood on 2026-11-26; the live checks it owes are not recorded
as made. Kept as the record of the design.

Status: in progress, 2026-11-26. Phases 1 and 2 are done; Phases 3 to 6 are
written, unit-tested and wired in, but not yet checked live. See "Progress and
hand-off" at the end. Work happens in this repo (nextsoldier), and
Phase 2 in foundation. Each phase ends with a commit in its submodule, then the
submodule pointer in Club Random (`nextsoldier: ...`, `foundation: ...`). Tests
run from Club Random's root with its harness
(`luajit .workbench/tests/lua/harness.lua ...`).

Seven phases, in this order:

1. base_nextbot2 by component
2. Leap's mathematics into foundation (`math.curve`, `math.trajectory`)
3. GMod library extensions: `navmesh` (nav gaps, ladders) and `Path` (pursuit)
4. Locomotion on foundation's formalisms
5. The pathfollower bench
6. Debug operations: select, track, watch, report
7. Probe and route-record extensions, and the dead modules

The layout comes first so later phases add code to files that already sit
where they will stay. Leap moves before the extensions because `nav_gaps`
reads it.

## Rules every phase keeps

- Write the test first and watch it fail. Pure rules are tested under LuaJIT;
  GMod-facing code is checked on the live server.
- Code goes where it belongs by what it works on:
  - pure mathematics that knows nothing of bots or GMod goes to foundation;
  - code that works on a GMod library's objects (the nav mesh, ladders,
    areas, path followers) extends that library;
  - what is about this walker (its hull, reach, gait, animations) stays in
    the entity, in the component that uses it.
- In the entity, rules stay local to the component that uses them. A pure
  file returns its table (`local _M = {}`, `setfenv (1, _M)`, ...,
  `return _M`), and the component's realm file holds it as a local:
  `local Jump = include ("sv_jump.lua")`. No module globals and no `ENT`
  fields for library code.
- What another component needs is a method on that component's object, not a
  shared table: `self.state.loco:Recovering (now)`. The component objects are
  `self.state.loco` (locomotion), `self.state.body` (body), `self.vision`
  (vision) and the bot's behaviour. `self.loco` and `self.body` are the
  engine's and native objects, so new methods go on the Lua objects beside them.
- A part that keeps state is included once, by its component's root realm
  file, so its state never exists twice.
- An entity's files are named for their realm (`sv_`, `cl_`, `sh_`) and sorted
  into `behavior/`, `body/`, `vision/` and `locomotion/`.
- A library module that `base_nextsoldier`, the library itself, or Club
  Random's gamemode reads stays in the library: those load before entities.
- An extension to a GMod library keeps its rules in a pure file (tested under
  LuaJIT on plain `{ x, y, z }` points and tables) and installs them in a
  few lines that call the GMod objects. One test installs them on a stub.
- Run the formatter (`.workbench/bin/check/lua_format.py`) on the Lua you change.
- A console command or convar this plan adds is named `nb2_...`
  (`nb2_select`, `nb2_track`, `nb2_watch`, `nb2_report`, `nb2_probe`,
  `nb2_routes`). The debug layer's existing `nextsoldier_nb_*` commands keep
  their names.

## Phase 1: base_nextbot2 by component

`base_nextbot2` takes its rules from library globals. The two that are about
this walker move into its components, as locals. The others move in Phases 2
and 3.

| Library module | Becomes | Held by | Reached from elsewhere as |
|---|---|---|---|
| `body/jump.lua` | `body/sv_jump.lua` | `sv_body.lua` | none |
| `locomotion.lua` | `locomotion/sv_model.lua` | `sv_locomotion.lua` | `sv_main`'s `Locomotion.Recovering (...)` becomes `self.state.loco:Recovering (now)` |

These stay in the library because other code reads them: `body/sentences`
(`responserules`), `body/gaze` (Club Random's `core/sh_nextsoldier.lua`),
`body/melee_interval` (Club Random), `vision`, `behavior/intention`
(`base_nextsoldier`, `host`), and `host`.

Target layout:

```
base_nextbot2/
  init.lua  cl_init.lua  shared.lua  sh_helpers.lua
  behavior/    sv_main.lua
  body/        sv_body.lua  sv_jump.lua  sv_melee.lua  sv_speech.lua
  vision/      sv_vision.lua
  locomotion/  sv_model.lua  sv_locomotion.lua  sv_jumps.lua
```

Steps:

1. **Harness.** `T.entity` and `T.behavior` also find entities under
   `addons/nextsoldier/lua/entities/`, and `T.entity` returns what a file
   returns (Club Random's files that put a field on `ENT` keep working).
   Write a test that loads `T.entity ("base_nextbot2", "body/sv_jump")` and
   watch it fail.
2. **The two pure files.** Move each module in the table above. Swap its
   `module (...)` line for `local _M = {}`, `setfenv (1, _M)` and a closing
   `return _M`, include it from the realm file in the "Held by" column, add
   the method in the last column, and drop its `Load` line from `sh_init.lua`.
3. **The realm files.** Move them into their folders and update `init.lua`'s
   includes.
4. **"Scramble" becomes "climb".** A climb is any move along a curve while
   the path waits: onto a ledge, a vault, a gap or sprint jump, a ladder, a
   rappel, a hop. This matches the engine's own word (`OnStartClimbing`,
   `CustomClimbing`, `IsClimbingOrJumping`).

   | Now | Becomes |
   |---|---|
   | `ENT:Scramble (spec)`, `bot:Scramble`, `BodyHost.Scramble` | `ENT:PerformClimb (spec)` |
   | `ENT:IsScrambling ()`, `me:IsScrambling ()` | `ENT:IsClimbing ()` |
   | `ENT:ScrambleUpdate ()`, `Loco:ScrambleUpdate (now)` | `ENT:ClimbUpdate ()`, `Loco:ClimbUpdate (now)` |
   | `self.state.loco.scramble` | `self.state.loco.climb` |
   | `ScrambleCost`, `scrambling`, `scrambles` | `ClimbCost`, `climbing`, `climbs` |

   The verb is `StartClimb`, not `Climb`, because `npc_civzombie` (a
   `base_nextbot2` class) already has `me:Climb ()` and `me:ClimbDown ()` for
   climbing to a ceiling and hanging there, and a base `ENT:Climb` would
   collide with them. Two existing names stay as they are:
   - `traits.climb` in `Loco:Traits` (the path has a ledge or gap) is already
     a kind of climb;
   - `sense.climb` in `body/player_body.lua` is a vertical speed, not a move.

   The rename crosses into Club Random: `npc_civilian` (`init.lua`,
   `behavior/sv_behavior.lua`, `locomotion/sv_world.lua`, `body/sv_body.lua`),
   `base_nextbot2_humanoid`, `base_nextbot2_combine`, `npc_civzombie`, and
   `test_npc_civilian_behavior.lua` and `test_npc_civzombie_behavior.lua`.
   It goes in one Club Random commit with the submodule pointer, so neither
   side runs against the other's old names. Later, the zombie's ceiling climb
   could become one more climb along a curve (Phase 4).
5. **Docs.** Update `sh_init.lua`'s header, `ARCHITECTURE.md`, and Club
   Random's CLAUDE.md where they describe `base_nextbot2`.

Done when:

- Every LuaJIT test, `addon_check.py` and the Python tests pass.
- `boot_check` reports ALIVE.
- `reload_entity base_nextbot2` raises no Lua errors.
- `check_trip` passes.
- No file under `base_nextbot2/` reads `nextsoldier.body.jump` or
  `nextbot2.locomotion`, and none puts library code on `ENT`.
- No identifier in nextsoldier or Club Random contains "scramble", except
  the SDK's own `ILocomotion::IsScrambling` (vtable slot 54, named in the
  native `component.rs` and `layout.rs` and in ARCHITECTURE.md's table of
  what `CLuaLocomotion` leaves out): Valve's name for a move that must not be
  interrupted, a fact of the binary. The native body asks its host for
  `Climb` (was `Scramble`), so the rename ships with a rebuilt DLL.

## Phase 2: Leap's mathematics into foundation, as `math.curve` and `math.trajectory`

`locomotion/leap.lua` holds two kinds of mathematics, and neither needs a new
collection: both fit foundation's existing `math` namespace, one `Twin` line
each in `math/sh_index.lua`.

**Curves.** `Arc (from, ledge, t)` and `Vault (from, top, land, t)` are
parametric curves: maps from `t` in [0, 1] to points. So is
`math.polyline` (by distance along it), and so are the ladder climb, the
rappel line and the rounded corners in this plan. `math.curve` gives them one
contract, `curve:At (t)` and `curve:Length ()`, with constructors for the
shapes leap uses: a rise-then-across arc and a vault over a top.
`math.polyline` gains `At (t)` so it is one curve among them.

**Trajectories.** `SprintFlight`, `SprintArc` and `SprintReach` are projectile
motion under constant gravity: solving `z0 + vz·t − g·t²/2 = z1` for the
flight time (a quadratic, so `math.polynomial.Roots`), the point at a time,
and the farthest reach for a launch speed. `math.trajectory` holds them as
`FlightTime (from, to, speed, launch, gravity)`,
`New (from, to, flight, gravity)` (a curve, so it has `At (t)`), and
`Reach (speed, launch, gravity, rise)`.

Why these names: foundation's math modules are nouns for the object they
model (`geometry`, `polyline`, `polynomial`, `interval`, `box`, `matrix`),
never for a use. "Leap" names what a bot does, so in foundation it becomes
the objects it is made of, and "leap" stays a verb on the walker
(`self.state.loco:Leap (...)`). "Curve" is the general class (a polyline, an
arc and a trajectory are all curves). "Trajectory" is the curve a body traces
under forces, which is what the sprint functions compute. "Motion" or
"kinematics" would name a whole discipline, which invites anything that moves;
and `Arc` and `Vault` are parametrised by a share, not by time, so they are
not kinematics.

What stays with the walker, in `base_nextbot2/locomotion/`:

- the tunables `CLEARANCE`, `OVER`, `DURATION`, `VAULT_DURATION` and
  `VAULT_CROSS`, passed to the curves as arguments;
- `VaultFits` (its reach and the drop it survives) and `Landing` (where on a
  ledge it stands);
- the duration a curve is walked over (Phase 4's timed climb).

Steps:

1. Write `math.curve`'s and `math.trajectory`'s tests from leap's current
   tests and behaviour, in foundation, and watch them fail.
2. Add the two modules, and `At (t)` on `math.polyline`.
3. `sv_jumps.lua` and `nav_gaps.lua` use them, the walker's parts of leap go
   to `base_nextbot2/locomotion/`, `leap.lua` is deleted, and its `Load` line
   leaves `sh_init.lua`. (`body/noise.lua` only names leap in a comment.)

The vendored `jazztronauts/sh_mathutils.lua` in Sandcastle has quadratic and
cubic Bézier and cubic Hermite curves, and GMod has `math.BSplinePoint`. None
is needed now; if a smoothed path is wanted later, it is another
`math.curve` constructor.

Done when foundation's tests and Club Random's harness pass, and a citizen
on the live server still jumps onto a ledge, vaults and makes a sprint jump.

## Phase 3: GMod library extensions

These two extensions sit in the nextsoldier library, in
`lua/nextbot2/extensions/`, loaded by `sh_init.lua` before the
entities: `navmesh.lua` (with its pure `nav_gaps.lua` and `nav_ladder.lua`)
and `path.lua` (with its pure `pursuit.lua`).

### navmesh: nav gaps

`world/nav_gaps.lua` works on the nav mesh: the seams GMod's generator leaves
between areas, and the sprint jumps that cross wider gaps. It has two halves:

- pure rules: `Candidates`, `CrossingLines`, `FitLines`, `SprintCandidates`,
  which take areas, a height function and a link test;
- a registry of laid sprint jumps: `Lay`, `SprintOf`, `SprintLinks`,
  `SprintGeneration`, `ClearSprints`.

Nothing in nextsoldier or Club Random calls `Candidates`, `SprintCandidates`
or `Lay` any more, so the registry may always be empty and bots may never take
a sprint jump. Check this on the live server first
(`#nextbot2.world.nav_gaps.SprintLinks ()`).

As an extension:

| Now | Becomes |
|---|---|
| The pure rules | `extensions/nav_gaps.lua`, pure, tests unchanged |
| Nothing (the lost caller) | `navmesh.FindGaps ()` and `navmesh.LaySprintJumps (limits)`, reading `navmesh.GetAllNavAreas`, each area's height and links. They run when the mesh loads (`InitPostEntity`, and again after the mesh changes). |
| `SprintOf (fromId, toId)` | `navmesh.GetSprintJump (from, to)` |
| `SprintLinks ()`, `SprintGeneration ()` | `navmesh.GetSprintJumps ()`, `navmesh.GetSprintGeneration ()` |
| `ClearSprints ()` | `navmesh.ClearSprintJumps ()` |

A sprint jump's `limits` (run speed, jump height, gravity) are a walker's, so
the caller passes them in. One set for every walker of the same profile.

### navmesh: ladders and areas

The geometry in `locomotion/ladder.lua` is about the ladder and the area, not
the walker. It works on numbers GMod's `CNavLadder` and `CNavArea` already
give Lua, and it runs once per climb, so it stays Lua (not the Rust module).

| Now | Becomes |
|---|---|
| `Out`, the line held off the wall | `ladder:GetStandoff (distance, z)`, unless GMod's `CNavLadder:GetPosAtHeight` already covers it |
| `Climb`'s foot, lip and head points | `ladder:GetClimbPoints (from, standoff, landing, down)` |
| `Landing` | `area:GetLandingNear (point, inset)` |
| `CanMount`, which depends on the walker | `base_nextbot2/locomotion/sv_ladder.lua`, local to `sv_locomotion.lua` |
| `Animation`, which depends on the body | `self.state.body:LadderAnimation (down)`, in `base_nextbot2/body/` |
| The timed climb at `SPEED` | `base_nextbot2/locomotion/sv_ladder.lua`, local to `sv_locomotion.lua` |

`ladder.lua` is deleted once `ClimbPathLadder` calls the new methods.

### Path: pursuit

`locomotion/pursuit.lua` decides how a path is kept to its goal, by mode
(chase a moving target, follow one that stands, place precisely), and holds
the shared search budget. It is a factory and policy for GMod's
`PathFollower`, so our implementation supersedes the global `Path (...)`:

- `Path ("chase")`, `Path ("follow")` and `Path ("precise")` return a
  follower calibrated for that mode: its goal tolerance, look-ahead and the
  rest of pursuit's options.
- The engine's own types, `Path ("Follow")` and `Path ("Chase")`, are passed to
  the engine's `Path` unchanged, so code that asks for them still gets them.
- Methods on the `PathFollower` metatable carry pursuit's rules:
  `path:Decide (goal, now)` (keep, retune or recompute; today's
  `Pursuit.Decide`), `path:FailWait (distance)`, `path:SearchBound (distance)`.
  `Lead`, `Away` and `Direct` work on positions, not on a path, so they stay
  plain functions of the extension.
- The per-tick search budget (`Pursuit.NewBudget`, `PATH_BUDGET`) belongs to the
  extension: one budget for every bot's searches.

`sv_locomotion.lua`'s `Plan` and `Move` call `Path (mode)` and the follower's
methods, in place of `Pursuit.*` and `Path ("Follow")`. `test_pursuit.lua`
keeps testing the pure rules, and gains tests for the factory on a stub
`Path` and `PathFollower` metatable: each mode's calibration, and the
engine's types passed through.

Done when:

- The extensions' tests pass under LuaJIT.
- On the live server, `navmesh.GetSprintJumps ()` lists the sprint jumps
  laid on a map that has gaps.
- A citizen still climbs and descends a ladder.
- Bots chase, follow and stand precisely as before (`check_trip` passes).
- `nav_gaps`, `ladder` and `pursuit` are gone from `lua/nextsoldier/` outside
  `extensions/`.

## Phase 4: Locomotion on foundation's formalisms

The locomotion object (`self.state.loco`, from `sv_locomotion.lua`'s
`Loco.New`) keeps a dozen timestamps and flags, and `Loco:Update` decides
each tick, by its own order of `if`s, whether it climbs, approaches, follows
or holds still. Foundation already has the tools to model this:

| Now | Foundation |
|---|---|
| `failUntil`, `stillUntil`, `impactUntil`, `leapRetry` | `timer.countdown` on the bot's clock |
| `followedAt`, `followed` | `timer.interval` |
| The order of `if`s in `Update`: holding still, climbing, approaching, following | `generator.state_machine`, with declared states and `transitions` so an illegal move is refused. Its `changing` hook is where Phase 6's locomotion steps come from. |
| A climb (onto a ledge, a vault, a gap or sprint jump, a ladder, a rappel, a hop) | One `Climbing` state, carrying the climb's `math.curve` |
| The stuck remedies in turn (repath, sidestep, hop, give up) | A small state machine of its own, its states the debug model's `MARK_*` kinds |
| The locomotion object calls `self.loco`, the path follower and traces directly | A `core.port` naming every engine method it uses, so the model runs under LuaJIT against a fake |

This phase starts with a design step: list the states and transitions from
today's `Update`, `ClimbUpdate`, `Plan` and `Move`, and agree on them
before writing code.

Foundation is open for extension. Where locomotion needs a formalism
foundation lacks, add it to foundation, with its own tests there, rather than
writing it inline in the entity. The design step lists these candidates as it
finds them, for example:

- a set of named countdowns on one clock (a cooldown table), in place of a
  `Countdown` per field;
- a timed state: a state machine state that leaves on its own after a
  duration, which a climb or a hold-still is;
- a climb as any `math.curve` (Phase 2) walked over a duration: the curve
  is foundation's, the duration and the timed state are locomotion's, so
  climbs, ledge jumps, vaults, sprint jumps, ladders and rappels are one
  state with different curves.

Each one proposed is agreed before it is written, like the states. The state machine's tests come from today's behaviour:
each test is one tick's situation and the state it should end in.

Done when:

- The locomotion model's tests pass under LuaJIT, with no GMod calls.
- `sv_locomotion.lua` only connects the model to the engine.
- `check_trip` and a ladder climb pass on the live server.

## Phase 5: The pathfollower bench

Port `npc_pathfollower` and the `ns_pathfollower` stool from Sandcastle
(`moonexpr/jaycemod` at `3f4b7e0`,
`addons/sandcastle/gamemodes/sandcastle/entities/entities/npc_pathfollower.lua`
and `.../weapons/gmod_tool/stools/ns_pathfollower.lua`).

The entity's actions are already here: `lua/nextsoldier/behavior/pathfollower.lua`
(`PathIdle`, `PathTravel`, `PathErrand`). They expect `MayAct`,
`WantedBehavior`, `UpdateToolBehavior` and `UpdateErrand`. The port renames the
source's `NS*` methods to match the actions.

What the port drops or replaces:

| In the source | Here |
|---|---|
| `ENT.Base = "base_nextsoldier"`, `WS.WarSoldier (ENT)` | `base_nextbot2` |
| Lane following (`WS.Feature ("aiwar")`, `wartactics.lanes`) | Dropped. Phase 7's probe gives the points to walk. |
| `WS.Events.Fire ("game_ns_pathfollower_debug", ...)` | Steps from Phase 6 |
| `NSRepath`, `NSHop`, `NSDebugBehaviorChanged` | `self.state.loco:Repath ()`, `Plan`/`Move`, `DebugBehaviorChanged` |
| `ENT.Category = "Sandcastle"` | `"NextSoldier"` |

Layout:

```
lua/entities/npc_pathfollower/
  init.lua  cl_init.lua  shared.lua
  behavior/sv_behavior.lua      the actions, from nextsoldier/behavior/pathfollower.lua
  vision/cl_vision.lua          the path and movement drawn (the source's ENT:Draw)
lua/weapons/gmod_tool/stools/ns_pathfollower.lua
```

The stool keeps its one library dependency (`nextbot2.behavior.YES_NO_QUERIES`)
and gets a `language.Add` for `#tool.ns_pathfollower.name` and its
information lines.

Done when:

- On the live server, the stool spawns a follower, sends it to a clicked
  point, and draws its path.
- `ns_pathfollower_send` runs an errand that reports its route and removes
  the follower.
- `addon_check.py` passes.

## Phase 6: Debug operations: select, track, watch, report

### Steps

A step is one thing a bot did: `{ t, bot, component, kind, detail }`.
`base_nextbot2` gets one method, `ENT:DebugStep (component, kind, detail)`.
It returns at once unless the bot is tracked or watched, and each component
calls it at seams that already exist:

| Component | Seam | Steps |
|---|---|---|
| behavior | `DebugWatch`, `DebugBehaviorChanged`, with the action's reason | an action entered, suspended, resumed or done |
| vision | `VisionTell` (`OnSight`, `OnLostSight`, `OnContact`, `OnContactLost`), `OnNewEnemy`, `OnEnemyChange`, `OnLastEnemy` | something seen or lost, the enemy changed |
| locomotion | `OnPathComputed`; the locomotion state machine's transitions (Phase 4); the stuck remedies (the debug model's `MARK_*` kinds) | a path made, a stall, a hop, a repath, giving up |
| body | a change of act or pose, crouching, the held weapon, a spoken line | what it plays, holds and says |

The `MARK_*` kinds already exist, but nothing in nextsoldier raises
`NextBot2DebugMark` any more. `DebugStep` replaces that hook.

Every class reports through `base_nextbot2`, so Club Random's classes
(`FightBack`, the lurker, the enforcers) need no code of their own.

### The four operations

1. **Select**: `nb2_select`, on `nb2_debug_select`'s code and the debug model's
   `Pick`/`BotAt`: the bot under the crosshair, a bot by index, every bot of a
   class, or `all`. A selection made over `rcon` belongs to the server console.
2. **Track**: `nb2_track start [COMPONENT...] | stop | clear` records
   the selected bots' steps into a capped buffer per bot (5000 steps by
   default; the oldest are dropped past the cap). It records every component
   by default.
3. **Watch**: an alert when a step matches or a state changes.
   - `nb2_watch add COMPONENT KIND [PATTERN]`, e.g.
     `behavior enter FightBack`, `vision enemy *`.
   - `nb2_watch state PATH`, e.g. `loco.climb`, compares
     `self.state.<PATH>` each tick and alerts on a change.
   - `nb2_watch list`, `nb2_watch clear [ID]`.

   An alert prints to the server console (`console_messages` and the MCP see
   it), tells the selecting admin in chat, and keeps the bot's last 20 steps
   with it. Watches work without tracking. An alert never pauses the server:
   that stays the breakpoints' job.
4. **Report**: `nb2_report [print | file] [SECONDS] [json]` turns the
   recorded steps into a play-by-play for a person or an LLM to read.
   - `print` (the default) writes it to the console. `file` writes
     `data/nextbot2/reports/<map>-<time>.txt` (GMod writes only under `data/`).
   - `SECONDS` keeps only the last that many seconds.
   - `json` writes one step per line instead, for scripts.

The play-by-play opens with the map, the bots, the time span and a key. Then it
gives one line per step, with times in seconds since tracking started. A step
repeated without a break folds into one line with a count, and alerts are
listed in place:

```
map gm_mobenix_v3_final · 12.0 s · bots: [41] npc_civilian "Ada", [57] npc_enforcer
 0.00 [41] behavior   Wander -> Seat ("a free bench 300u away")
 0.02 [41] locomotion path to bench: 6 areas, 0.8 ms
 3.40 [41] vision     sees player 2 (hostile, 340u)
 3.41 [41] behavior   CitizenLimbic -> FightBack ("hit by player 2")
 3.41 [41] body       draws pistol (cosmetic)
 4.10 [41] locomotion moving -> obstacle ×3, then hop
 ALERT 3.41 watch #1 behavior enter FightBack, [41]
```

### Where it goes

- `lua/nextbot2/debug/trace.lua`, pure: the step buffer and its cap,
  parsing selections and watches, matching steps and comparing state, and
  rendering and folding reports. Tested under LuaJIT before any of it is
  written.
- `lua/nextbot2/debug/sv.lua`: the console commands, one tracking session
  per admin plus one for the console, and writing report files.
- `base_nextbot2`: `DebugStep` and the calls at each seam (in the Phase 1
  layout).
- Later, not in this plan: C-menu entries for Track, Watch this bot's
  transitions, and Report.

Done when:

- The `trace.lua` tests pass.
- On the live server, tracking a citizen that a player hits prints a report
  with its sight, its `FightBack` transition and its body's change, and a
  watch on `behavior enter FightBack` alerts once.
- `nb2_report file` writes a file under `data/nextbot2/reports/`.

## Phase 7: Probe and route-record extensions, and the dead modules

| Module | What happens |
|---|---|
| `locomotion/probe.lua` | Its rules become the pathfollower's probe, a task: `npc_pathfollower/behavior/sv_probe.lua`, beside `sv_task.lua`. `nb2_probe` walks a list of points (or the selected bots' paths) and reports where it stuck, crawled, or fell off the mesh, and what fixed it, as steps a report can show. |
| `locomotion/route_record.lua` | Replaced by `lua/nextbot2/debug/route_record.lua`, a pure part of the library (the offline replayer needs it outside any entity), recording base_nextbot2's engine searches. `nb2_routes record | stop | dump` records the selected bots' searches into `data/nextbot2/routes/`, and `.workbench/bin/route_replay` replays them under LuaJIT. |
| `locomotion/reach_memo.lua` | Deprecated, then deleted by 2026-12-01. It is a performance cache, not a debugging tool. |
| `locomotion/route_walk.lua` | Deprecated, then deleted by 2026-12-01. It was the AI war's waypoint walker. |

Sandcastle's WetSands still reads all four, so they stay loaded until 2026-12-01
and warn on their first call (moonexpr/jaycemod#25).

Before moving either file, check what `route_record` and `probe` read from
foundation (`foundation.graph.pathfinder`; the path strategies, once `foundation.wetsands.path.*`, are
NextSoldier's own `nextsoldier.locomotion.path_*`). The
old tests and devtools scripts they name (`record_routes.lua`,
`route_replay.lua`) are gone and will be written new.

Done when:

- The probe's tests and the route record's replay test pass under LuaJIT.
- On the live server, a probe across `gm_mobenix_v3_final` reports its
  findings.
- A recorded search replays offline to the same route.

## Decisions still open

- The locomotion state machine's states and transitions, and any formalisms
  added to foundation for it (Phase 4's design step).

## Assumptions to confirm

- `locomotion.lua` goes to the entity's `locomotion/` component and `jump.lua`
  to `body/`.
- The pathfollower is built on `base_nextbot2`, not `base_nextsoldier`, and lane
  following is dropped.
- Alerts report and carry on; they never pause the server.
- The step cap is 5000 per bot.
- Reports and route records go under the server's `data/nextsoldier/`.
- `reach_memo` and `route_walk` are deleted, not kept (by 2026-12-01: WetSands reads them
  until then; moonexpr/jaycemod#25).

## Later, not in this plan

- `base_nextsoldier` by component. It shares `sight`, `player_body`, `weapons`
  and `intention` with the library, so those need a common home first.
- Inspect and trace operations: a bounded dump of any expression, and a
  recording of calls to a named function.

## Progress and hand-off

State on 2026-11-27, for whoever continues (the repos are pushed: NextSoldier
to `origin clubrandom/popctrl`, foundation to `origin main`, Club Random to
`origin sandcastle-base`; pushing needs no confirmation, these repos are
private).

**Phase 1: done.** base_nextbot2 by component; "scramble" is "climb" (the SDK's
own `ILocomotion::IsScrambling` keeps its name in the native layout). Live:
`boot_check` ALIVE, `check_trip` PASS, `reload_entity base_nextbot2` works.
Club Random's `core/sv_reload.lua` was fixed on the way: it finds NextSoldier's
entities, resolves includes as GMod does and returns their values, and merges
each table once when it refreshes live entities (an action class's `__index` is
itself, which overflowed GMod's `table.Merge`).

**Phase 2: done.** `math.curve` and `math.trajectory` in foundation;
`base_nextbot2/locomotion/sv_leap.lua` holds the walker's tunables, `VaultFits`
and `Landing`; `leap.lua` is gone. Checked numerically against the old
`leap.lua` (agreeing to 6e-14), which showed the old `SprintReach` returned NaN
for a landing exactly at its apex; `Reach` gives the apex. Live: a citizen's
leap and hop ran with no Lua errors, and `check_trip` passed (6 of 6). Not done from the plan: `At (t)` on
`math.polyline`, which has a native twin and nothing yet needs it.

**Phase 3: written, unit-tested, not yet live-checked.** In
`lua/nextbot2/extensions/`: `nav_gaps.lua` (moved, still published as
`nextbot2.world.nav_gaps`, because Sandcastle's WetSands `sv_nav.lua` and
`includes/nav_clearance.lua` read it), `nav_ladder.lua`
(`ladder:GetClimbPoints`), `nav_area.lua` (`area:GetLandingNear`, and Phase 7's
`GetSearchNeighbors`), `navmesh.lua` (`navmesh.GetSprintJump`, `GetSprintJumps`,
`GetSprintLinks`, `GetSprintGeneration`, `ClearSprintJumps`), each inserted into GMod's
object as it loads (see "Extensions are insertions" below), `pursuit.lua` (moved; each mode knows its `name`) and
`path.lua` (the global `Path` is a callable table: `Path ("chase"|"follow"|
"precise", tolerance)` makes a calibrated follower, `Path ("Follow"|"Chase")`
is the engine's, `Path.Calibrate` retunes, and pursuit's rules are on it).
base_nextbot2: `locomotion/sv_ladder.lua` (mounting, the timed climb as a
`math.curve`), `self.state.body:LadderAnimation (down)`. Next:
1. Fast-forward Sandcastle's copies (`~/Repositories/jaycemod/addons/nextsoldier`
   and `.../foundation`, which the server mounts) and restart instance 2.
   `relaunch 2 gm_mobenix_v3_final` boots on gm_construct and may not change
   map: send `INSTANCE=2 .workbench/bin/server rcon 'changelevel gm_mobenix_v3_final'`.
2. Check: no Lua errors; `navmesh.GetSprintJumps ()` answers; a ladder climb
   (find a map with nav ladders); `check_trip` passes.
Finding: nothing in Club Random lays sprint jumps. Only WetSands' `sv_nav.lua`
does (with a hull sweep along each arc), so Club Random's bots never take one.
Porting that sweep as `navmesh.LaySprintJumps (limits)` is a feature for the
user to decide on, not part of this restructure.

**Phase 4: wired in, unit-tested, not yet live-checked.**
- foundation `timer.cooldowns` (named deadlines on one clock: `Start`,
  `Extend`, `Active`, `Until`, `Clear`) replaces `failUntil`, `stillUntil`,
  `impactUntil` and `leapRetry`: `self.state.loco.cooldowns`, on a clock that
  reads `CurTime ()`, holding `fail`, `still`, `impact` and sv_jumps' `leap`.
- `base_nextbot2/locomotion/sv_motion.lua`: the per-tick state machine
  (`idle`, `climbing`, `approaching`, `following`) on
  `generator.state_machine`, reaching the engine through a `core.port`
  (`Motion.ENGINE`: Stop, Place, Approach, Follow, ClimbsLadder, Valid,
  VisibleEnemy, Face); a climb carries a `math.curve` (or `at`, wrapped).
- `base_nextbot2/locomotion/sv_motion_engine.lua` (new): that port over a bot
  (`MotionEngine.New (bot, loco)`), each method one call on the bot, its
  engine locomotion, its vision or its path; `Place` turns a curve's
  `{ x, y, z }` into a Vector. Tested on a stub bot, its GMod globals
  stubbed while it loads.
- `sv_locomotion.lua`: `Loco.New` makes `motion = Motion.New (nil)`, the
  cooldowns, and `engine`, checked once a life with `Motion.ENGINE:Check`;
  `Loco:Update` copies `self.path` onto the motion and calls `Motion.Tick`.
  `Move` and `Chase` set the motion's `approach`, `followedAt` and `followed`.
  `Loco:ClimbUpdate` and `ENT:ClimbUpdate` are gone (nothing in NextSoldier or
  Club Random called the ENT one); the climb under way is read through
  `self.state.loco:Climb ()` (body's `BodyHost.Climb`) and dropped with
  `:EndClimb ()` (`OnKilled`). `StartClimb` accepts `curve` or `at` and makes
  the curve once; the ladder climb passes its curve straight through.
- The `changing` hook is passed nil for now: Phase 6's locomotion steps hang
  there.
Live checks still owed (instance 2, after fast-forwarding Sandcastle's
`addons/nextsoldier` and `addons/foundation` to these commits):
1. No Lua errors at boot or as bots spawn (`lua_errors`); in particular
   nothing calling `ClimbUpdate` or reading `loco.climb`, `loco.leapRetry`
   or the other removed fields (WetSands in Sandcastle was not searched from
   the cloud session).
2. `check_trip` passes.
3. A ladder climb: a citizen on a map with nav ladders climbs one, facing it,
   and walks on from its top (`Loco:Climb ()` set during it, nil after).
4. A taunt (`HoldStill`) holds a bot still for its length, a hard landing
   slows it (`impact`), and a ledge jump with no way up waits a second before
   it is tried again (`leap`).
Left out of Phase 4 on purpose: the stuck-remedy machine (the remedies live in
WetSands' AI war; here a stuck bot only reports "obstacle"), and rewriting
`Plan`/`Move`, whose decision is already pure (`Path.Decide`).

**Phase 5: written, unit-tested, not yet live-checked.** The source's "errand"
is called a task here (`PathTask`, `GiveTask`, `UpdateTask`, `behavior/sv_task.lua`).
- `lua/entities/npc_pathfollower/` on `base_nextbot2`, category "NextSoldier":
  `shared.lua` (its profile, its networked fields beside the base's: `overlay`,
  `behavior`, `goal`, `heading`, `query<Name>`), `init.lua`, `cl_init.lua`,
  `behavior/sv_behavior.lua` (the actions, moved from
  `nextsoldier/behavior/pathfollower.lua`, which `sh_init.lua` no longer loads),
  `behavior/sv_task.lua` (a task's rules, pure: headway, recoveries, nudges,
  marks, the report) and `vision/cl_vision.lua` (the overlay: the path in cyan,
  sent on `nextsoldier.pathfollower.path` as each is planned; the heading in
  magenta; the goal in green; drawn in `PostDrawTranslucentRenderables`).
- `lua/weapons/gmod_tool/stools/ns_pathfollower.lua`: the stool, its lane team
  dropped; `ToolManaged`, `ToolModel`, `ToolBounds` set before spawn
  (`OnProfile` takes the model and hull); `SetGoal`, `Respond`.
- Replaced: `NSRepath` by `self.state.loco:Repath ()`; `NSSteer` by
  `FollowPath`; `NSHop` by base_nextbot2's `Hop`, taken next update
  (`TakeHop`); the arrival check by a new `self.state.loco:Arrived (goal,
  within)` over `sv_model`'s `Arrived` (now tested). Lane following and the
  WetSands debug event are dropped, rappel marks too (base_nextbot2 does not
  rappel). Reports go to `data/nextsoldier/pathfollower/`; the hook stays
  `NSPathFollowerDone`.
- Sandcastle's `tests/nextsoldier_pathfollower_test.lua` reads
  `nextsoldier.behavior.pathfollower`, which is gone: delete it there (its cases
  are in Club Random's `test_npc_pathfollower.lua`).
Live checks still owed (instance 2, after fast-forwarding Sandcastle's copies):
1. No Lua errors at boot, on both realms; the stool is listed under NextSoldier.
2. Left-click spawns a follower (Chell, the default, ships with GMod; the TF2
   models need TF2 mounted); right-click sends it; it walks there, the overlay drawing its
   path, heading and goal; it stops on arrival. "Should hurry?" makes it run.
3. `ns_pathfollower_send` with two points on the map: the follower walks, prints
   its report, writes it under `data/nextsoldier/pathfollower/`, and is removed.
   Unreachable goal: a "no path to the goal" failure, then "timed out".

**Phase 6: written, unit-tested, not yet live-checked; the binary needs a rebuild.**
- `lua/nextbot2/debug/trace.lua` (pure, `test_nextsoldier_trace.lua`):
  selections, components, watches (component, kind or `*`, a glob found in the
  detail), state paths, sessions (a ring of 5000 steps a bot, the last 20 kept
  for alerts whether tracking or not, alerts, state compared each look), the
  behaviour step for each engine event (`ObservedStep`) and, for an older
  binary, from two stacks (`StackSteps`), and the report (text, folded
  repeats, alerts in place; or JSON, one step a line).
- `lua/nextbot2/debug/sv_trace.lua`: `nb2_select`, `nb2_track`,
  `nb2_watch`, `nb2_report`; one session a superadmin and one for the server
  console (rcon); bots any session traces get `DebugTraced`, so no other bot
  pays more than a field read; reports go to
  `data/nextbot2/reports/<map>-<time>.txt`. A separate file from `sv.lua`
  (the drawing layer), one concern each.
- `base_nextbot2`: `ENT:DebugStep (component, kind, detail)` (raises
  `NextBot2DebugStep` while traced). Seams: locomotion (`state` from
  sv_motion's `changing`, now passed; `path` with its mode, points and ms;
  `obstacle`, `repath`, `leap`, `vault`, `hop`, `ladder`, `landed hard`),
  vision (`sees`, `loses sight of`, `enemy`, `enemy lost`, with whom and how
  far), body (`plays` an act, `crouches`/`stands`, `says`), behaviour
  (`DebugBehaviorChanged` as `changes`).
- Behaviour with reasons (native): each Lua action's tail keeps why it was
  entered and why it last answered to leave (`remember_reasons` in
  `decode`); `engine.SetActionObserver (fn)` has `fn (me, event, name, reason, other)`
  told each `start`, `end`, `suspend` and `resume` from our vtable's hooks
  (nothing called while none is set). Steps read
  `enter Wander -> FightBack: "hit by player 2"`. Native kinds' own actions
  (the tactical and scenario monitors, NextLegs) are not observed; the Lua
  actions under them are. Without `engine.SetActionObserver` (the binary not yet
  rebuilt), sv_trace compares each traced bot's stack per tick instead, with
  no reasons.
- Not reported yet: the held weapon (Club Random's humanoid holds it; base
  has no seam). `NextBot2DebugMark` is still listened to by `sv.lua`, but
  nothing raises it.
Before the live checks: rebuild the binary on the Mac
(`cd native && cargo build --release --target x86_64-pc-windows-msvc`) and
put `gmsv_nextsoldier_win64.dll` where the server loads it. The cloud session
checked it with `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings`
and `cargo test` (the pure `Outcome::entering`/`leaving`/`Reason::text`),
but could not link it.
Live checks still owed (instance 2):
1. No Lua errors; `lua_run print (nextbot2.engine.SetActionObserver)` is a function.
2. `nb2_select` aimed at a citizen, `nb2_track start`, `nb2_watch add
   behavior enter FightBack`; hit the citizen: the alert prints once (with
   the last 20 steps), and `nb2_report` shows its sight, the `FightBack`
   transition with its reason, and its body's change.
3. `nb2_report file` writes under `data/nextbot2/reports/`;
   `nb2_report 10 json` prints JSON lines.
4. Over rcon: `nb2_select npc_civilian`, then `nb2_track start` and
   `nb2_report` answer in the server console.
5. `nb2_watch state loco.motion.climb` alerts as a citizen climbs a ladder.

**Extensions are insertions (the user's rule, 2026-11-27).** A file in
`lua/nextbot2/extensions/` adds functions to GMod's own object as it loads and
publishes no module: `nav_ladder.lua` puts `GetClimbPoints` on CNavLadder,
`nav_area.lua` (new) puts `GetLandingNear` and `GetSearchNeighbors` on CNavArea,
`navmesh.lua` puts the sprint-jump functions on the navmesh library, and `path.lua`
puts its callable table in place of `Path`. There is no `Install` and no
`nextbot2.extensions.nav_ladder`, `.navmesh` or `.path`. All four load on the
server only. Tests run each file with its GMod globals stubbed and read back what it
inserted (`Extend` in `test_nextsoldier_extensions.lua`). Still modules in that
folder: `pursuit.lua` (rules that `path.lua` copies onto `Path`) and `nav_gaps.lua`
(published as `nextbot2.world.nav_gaps`, which WetSands reads).

**Phase 7: written, unit-tested, not yet live-checked.**
- Sandcastle's WetSands still reads all four old modules: `route_walk`
  (`sv_next_soldiers.lua`, `aiwar/sv_bot_soldier.lua`), `reach_memo`
  (`npc/sv_routes.lua`), `probe` (`aiwar/sv_probe.lua`) and `route_record`
  (`.workbench/experiments/routes/record_routes.lua`, `route_replay.lua`). At the user's call they
  stay loaded and working until **2026-12-01**. `nextsoldier.deprecated`
  (`lua/nextsoldier/deprecated.lua`) wraps each one's functions so the first call
  warns once in the console, naming the date, what replaces the module and the
  caller's file and line. `sh_init.lua` marks them as they load. The issue is
  moonexpr/jaycemod#25. On 2026-12-01, delete the four files, `deprecated.lua` and
  their lines in `sh_init.lua`.
  Done 2026-12-01: the four and `deprecated.lua` are gone. WetSands' bot players
  follow their routes through `nextbot2.locomotion.path_delegate` (TF2's
  PathFollower as a walker's delegate) and steer by base_nextbot2's locomotion
  model, which a bot player's locomotion shares (`nextbot2.player.Locomotion`'
  `Steer`, `StandOnRoute`, `RoundCorners`).
- The probe: `npc_pathfollower/behavior/sv_probe.lua` (pure). The old probe's
  rules and seven tests carry over unchanged, now in the function style
  `Step (probe, seen, now)`. New: each point reached and each finding is an event
  (`Untold`, told once), described for a step (`Describe`), with its time since
  the probe began, and a `Report`. `sv_behavior.lua`'s `PathProbe` drives
  `ENT:UpdateProbe`. `InitialAction` takes the follower's purpose (`"tool"`,
  `"task"`, `"probe"`); `ProbeManaged`, set before spawn, makes it a probe's.
  `init.lua` tells each event as `DebugStep ("locomotion", "probe", "stuck: point 3
  of 8 (x y z), at (x y z)")`, carries out each order (MOVE and REPATH follow the
  path, HOP hops, RECOVER puts it back), and judges "on the mesh" as a nav area
  within 72 units below. Done, it prints its findings, writes
  `data/nextsoldier/probes/<map>_<index>_<time>.json`, raises
  `NSPathFollowerProbed` and is removed.
- `nb2_probe X Y Z X Y Z [...] | path` (sv_trace; arguments parsed by
  `trace.ParseProbe`, tested): one follower spawned at the first point walks all
  of them, or one per selected bot walks that bot's path from where it stands. It
  selects and tracks the followers in the caller's session (replacing the
  selection, and starting tracking if it was stopped), so their steps reach
  `nb2_report`, and it tells the caller each summary when done.
- The route record: `lua/nextbot2/debug/route_record.lua` (pure) is a new
  design, not the old file moved. The old record described WetSands' Lua
  navsearch and TF2 bot state; base_nextbot2's searches are the engine's
  NavAreaBuildPath, priced by `sv_model.PricedInLua`, and graph.pathfinder is
  that search rule for rule. A search record keeps every price the generator
  answered, in the order the engine asked for them (`to`, `from`, `from`'s cost
  so far, the answer), and each area it read: centre, blocked, and its neighbours
  in the search's order if it was priced from. It also keeps the route (the
  path's areas, each run folded). `Replay` plays the prices back through
  graph.pathfinder; `Matches` says the replay asked the same questions in the
  same order and ended on the same route, or names the first stray question,
  the unasked prices, or the step where the routes part. Written in format
  `nb2_route_record` version 1 (foundation's `file.buffer`; the engine's values
  as singles, the time as text).
- base_nextbot2: `sv_locomotion.lua`'s `ComputePath` records while
  `bot.RouteRecorder` is set (prices in Lua then, as when the debugger watches
  costs). Neighbours come from `area:GetSearchNeighbors ()` (nav_area.lua): floor
  links by side, north to west, then each ladder up's top forward, left and right
  areas, then each ladder down's bottom (nav_pathfind.h; elevators left out).
  The start is the path's first area. The goal is its last area when found, else
  `navmesh.GetNearestNavArea (goal, true, 200, true)` (Path::Compute's lookup, as
  remembered: the replay shows it if that's wrong).
- `nb2_routes record | stop | dump` (sv_trace): records the selected bots'
  searches (at most 1000 a record) and writes
  `data/nextbot2/routes/<map>-<time>.dat`.
- Club Random: `.workbench/bin/route_replay RECORD.dat...` replays each search
  and prints `ok` or `DIFF` with the reason, exiting 1 on any DIFF. It and the
  harness share `.workbench/bin/foundation_boot.lua`. Tests:
  `test_npc_pathfollower_probe.lua`, `test_nextsoldier_route_record.lua`,
  `test_nextsoldier_deprecated.lua`, and additions to the pathfollower, trace and
  extension tests.
Live checks still owed (instance 2, after fast-forwarding Sandcastle's
`addons/nextsoldier` and `addons/foundation`):
1. No Lua errors at boot. On a client, nothing reads `nav_ladder` (now
   server-only). `navmesh.GetSprintJumps ()`, `Path ("follow")` and a ladder
   climb still work (the extensions as insertions).
2. On `gm_mobenix_v3_final`: `nb2_probe` with three or four points across the
   lobby and the platform (as `check_trip` walks). The follower walks them;
   `nb2_report` shows its `locomotion probe reached: ...` steps and any findings;
   the summary prints, and the JSON lands under `data/nextsoldier/probes/`.
   `nb2_watch add locomotion probe stuck*` alerts on a point it can't reach.
3. `nb2_select npc_civilian`, `nb2_routes record`, wait while citizens path,
   `nb2_routes stop`, `nb2_routes dump`. Then on the Mac,
   `.workbench/bin/route_replay <the .dat>` (the server's `garrysmod/data/` path):
   every search `ok`. A `DIFF` naming a stray link means the neighbour order in
   `GetSearchNeighbors` is off; a wrong goal area means the not-found goal lookup
   is off. Either is a finding to fix there.
4. A WetSands call (e.g. `ns_lanes_probe` on a WetSands map, if one runs) prints
   the deprecation warning once.

**Live, 2026-11-27, instance 1** (Sandcastle's NextSoldier fast-forwarded to b71b15a, the
DLL rebuilt; foundation already current):
- Boot on `gm_mobenix_v3_final`: no Lua errors. `engine.SetActionObserver` is a function. The
  extensions are on GMod's objects, `nextbot2.extensions.navmesh` is nil, and
  `Path ("follow")` is a PathFollower.
- Phase 7 probe: `nb2_probe` over four lobby points reached 4 of 4 in 10.6 s, its
  `locomotion probe reached: ...` steps in `nb2_report`. The first try failed:
  console points were plain tables, and the follower's path takes Vectors (fixed
  in 61b4fc2, `SendProbe` makes Vectors).
- Phase 7 routes: `nb2_routes` recorded 29 citizen searches, and `route_replay` replayed
  29 of 29 the engine's way. All were found and none climbed a ladder, so the
  not-found goal lookup and the ladder neighbours are still unchecked.
- Phase 6: the play-by-play works, repeats folded. A first start read `enter X -> X`
  (the engine hands an action itself as its prior); fixed natively in b71b15a
  (`outcome::started_from`), and after the rebuild steps read `enter Settle -> Await`,
  with each end's reason (`done Walk: "timeout"`).
- Deprecation: a call to `nextbot2.locomotion.probe.New` warned once, with the
  caller's place.
- Phase 4: motion steps (`state idle -> following`) are reported; the follower and the
  citizens walk.
- `check_trip`: FAIL, because **the subway train never ran**. Its car
  (`train1_physbox`, a physics body with `train1_physbox2`, constraints and torques)
  sat asleep at about (14800, -10188) from boot, so no one boarded. With the train held
  at stop 3 (Club Random's `mp_mobenix_train_hold 3`), one citizen sent to stop 1 walked
  to the platform, boarded and rode: boarding works. Stop 1's `at` (15799, -10186) puts
  the car over that stop's platform spot (a citizen hull there starts solid in the car);
  the car's rest at the station is near x 14800. Both are Club Random map findings, not
  NextSoldier's. Why the train didn't start (its autopilot button was there) is still
  open.
- Still owed: a ladder climb (Phase 3/4), the taunt, hard landing and leap cooldowns
  (Phase 4), the stool's left- and right-click (Phase 5), the FightBack alert (Phase 6),
  and a WetSands call's warning.

**Live, 2026-11-27, instance 1, Phase 7's remaining cases:**
- Probe: repath, hop and slow (a no-path point, then a 6,800-unit leg); stuck (a point
  530 units overhead: repath 3.16 s, hop 6.21 s, stuck 9.25 s); off the mesh (the follower
  moved 1,425 units from any nav area: found at 11.41 s and put back on the mesh). All as
  the rules say.
- `nb2_probe path`: walked a citizen's 25-point path, reaching 15. The first try spawned
  the follower inside the citizen, which wedged them both; `SendProbe` now spawns at the
  first clear spot by its first point (7524df3). A teleporter on that route carried the
  follower to the lobby, so its later points came out stuck: a map finding.
- Route record, not found: a citizen in the lobby planning to stop 4 replayed `ok` (not
  found, 4 areas, 116 prices), so the goal lookup for a search that fails holds.
- Route record, a long search: a 6,919-unit route (689 prices) replayed `DIFF` at price
  232. The replay and the engine expanded different areas, whose totals (cost so far plus
  estimate) differ by 0.0004, under one single-precision step at that size. NavAreaBuildPath
  keeps costs, estimates and totals as floats; both foundation twins of graph.pathfinder
  (Lua and native) use doubles, so near-ties order differently. The record and the
  neighbour order are right; graph.pathfinder needs the engine's float rounding for long
  searches to replay. Open: a decision for the user.
- Not exercised: a ladder in a search (`gm_mobenix_v3_final` has no nav ladders).
- Found on the way: npc_pathfollower finds no path from stop 3 to stop 4 on mobenix,
  where a citizen finds 6,919 units of it (its profile or hull prices the route apart).

Working alongside: another session (clubrandom-44) works on the Combine and
popctrl entities in the same trees and runs instance 1; commit only your own
paths, never `git stash` a shared tree, and use instance 2.
