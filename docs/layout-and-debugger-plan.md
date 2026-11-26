# Plan: base_nextbot2 by component, library extensions, and a NextSoldier debugger

Status: in progress, 2026-11-26. Phases 1 and 2 are done; Phases 3 to 6 are
written, unit-tested and wired in, but not yet checked live. See "Progress and
hand-off" at the end. Work happens in this repo (nextsoldier), and
Phase 2 in foundation. Each phase ends with a commit in its submodule, then the
submodule pointer in Club Random (`nextsoldier: ...`, `foundation: ...`). Tests
run from Club Random's root with its harness
(`luajit .devtools/tests/lua/harness.lua ...`).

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
- Run the formatter (`.devtools/bin/lua_format.py`) on the Lua you change.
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
`body/melee_interval` (Club Random), `senses/sight`, `behavior/intention`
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
   | `ENT:Scramble (spec)`, `bot:Scramble`, `BodyHost.Scramble` | `ENT:StartClimb (spec)` |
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
  `nextsoldier.locomotion`, and none puts library code on `ENT`.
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
`lua/nextsoldier/extensions/`, loaded by `sh_init.lua` before the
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
(`#nextsoldier.world.nav_gaps.SprintLinks ()`).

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

The stool keeps its one library dependency (`nextsoldier.behavior.YES_NO_QUERIES`)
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
`NextSoldierDebugMark` any more. `DebugStep` replaces that hook.

Every class reports through `base_nextbot2`, so Club Random's classes
(`FightBack`, the lurker, the enforcers) need no code of their own.

### The four operations

1. **Select**: `nb2_select`, on `nextsoldier_nb_select`'s code and the debug model's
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
     `data/nextsoldier/reports/<map>-<time>.txt` (GMod writes only under `data/`).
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

- `lua/nextsoldier/debug/trace.lua`, pure: the step buffer and its cap,
  parsing selections and watches, matching steps and comparing state, and
  rendering and folding reports. Tested under LuaJIT before any of it is
  written.
- `lua/nextsoldier/debug/sv.lua`: the console commands, one tracking session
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
- `nb2_report file` writes a file under `data/nextsoldier/reports/`.

## Phase 7: Probe and route-record extensions, and the dead modules

| Module | What happens |
|---|---|
| `locomotion/probe.lua` | Becomes the pathfollower's errand rules: `npc_pathfollower/behavior/sv_probe.lua`, local to its `sv_behavior.lua`. `nb2_probe` walks a list of points (or the selected path) and reports where it stuck, crawled, or fell off the mesh, and what fixed it, as steps a report can show. |
| `locomotion/route_record.lua` | Becomes `lua/nextsoldier/debug/route_record.lua`, a pure part of the library (the offline replayer needs it outside any entity). `nb2_routes record | stop | dump` records the selected bots' searches into `data/nextsoldier/routes/`, and `.devtools/bin/route_replay` replays them under LuaJIT. |
| `locomotion/reach_memo.lua` | Deleted. It is a performance cache, not a debugging tool, and nothing loads it. |
| `locomotion/route_walk.lua` | Deleted. It was the AI war's waypoint walker, and nothing uses it. |

Before moving either file, check what `route_record` and `probe` read from
foundation (`foundation.graph.pathfinder`, `foundation.wetsands.path.*`). The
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
- `reach_memo` and `route_walk` are deleted, not kept.

## Later, not in this plan

- `base_nextsoldier` by component. It shares `sight`, `player_body`, `weapons`
  and `intention` with the library, so those need a common home first.
- Inspect and trace operations: a bounded dump of any expression, and a
  recording of calls to a named function.

## Progress and hand-off

State on 2026-11-26, for whoever continues (the repos are pushed: NextSoldier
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
`lua/nextsoldier/extensions/`: `nav_gaps.lua` (moved, still published as
`nextsoldier.world.nav_gaps`, because Sandcastle's WetSands `sv_nav.lua` and
`includes/nav_clearance.lua` read it), `nav_ladder.lua` (pure),
`navmesh.lua` (`navmesh.GetSprintJump`, `GetSprintJumps`, `GetSprintLinks`,
`GetSprintGeneration`, `ClearSprintJumps`; `ladder:GetClimbPoints`,
`area:GetLandingNear`), `pursuit.lua` (moved; each mode knows its `name`) and
`path.lua` (the global `Path` is a callable table: `Path ("chase"|"follow"|
"precise", tolerance)` makes a calibrated follower, `Path ("Follow"|"Chase")`
is the engine's, `Path.Calibrate` retunes, and pursuit's rules are on it).
base_nextbot2: `locomotion/sv_ladder.lua` (mounting, the timed climb as a
`math.curve`), `self.state.body:LadderAnimation (down)`. Next:
1. Fast-forward Sandcastle's copies (`~/Repositories/jaycemod/addons/nextsoldier`
   and `.../foundation`, which the server mounts) and restart instance 2.
   `relaunch 2 gm_mobenix_v3_final` boots on gm_construct and may not change
   map: send `INSTANCE=2 .devtools/bin/server rcon 'changelevel gm_mobenix_v3_final'`.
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
- `lua/nextsoldier/debug/trace.lua` (pure, `test_nextsoldier_trace.lua`):
  selections, components, watches (component, kind or `*`, a glob found in the
  detail), state paths, sessions (a ring of 5000 steps a bot, the last 20 kept
  for alerts whether tracking or not, alerts, state compared each look), the
  behaviour step for each engine event (`ObservedStep`) and, for an older
  binary, from two stacks (`StackSteps`), and the report (text, folded
  repeats, alerts in place; or JSON, one step a line).
- `lua/nextsoldier/debug/sv_trace.lua`: `nb2_select`, `nb2_track`,
  `nb2_watch`, `nb2_report`; one session a superadmin and one for the server
  console (rcon); bots any session traces get `DebugTraced`, so no other bot
  pays more than a field read; reports go to
  `data/nextsoldier/reports/<map>-<time>.txt`. A separate file from `sv.lua`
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
  `decode`); `engine.Observe (fn)` has `fn (me, event, name, reason, other)`
  told each `start`, `end`, `suspend` and `resume` from our vtable's hooks
  (nothing called while none is set). Steps read
  `enter Wander -> FightBack: "hit by player 2"`. Native kinds' own actions
  (the tactical and scenario monitors, NextLegs) are not observed; the Lua
  actions under them are. Without `engine.Observe` (the binary not yet
  rebuilt), sv_trace compares each traced bot's stack per tick instead, with
  no reasons.
- Not reported yet: the held weapon (Club Random's humanoid holds it; base
  has no seam). `NextSoldierDebugMark` is still listened to by `sv.lua`, but
  nothing raises it.
Before the live checks: rebuild the binary on the Mac
(`cd native && cargo build --release --target x86_64-pc-windows-msvc`) and
put `gmsv_nextsoldier_win64.dll` where the server loads it. The cloud session
checked it with `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings`
and `cargo test` (the pure `Outcome::entering`/`leaving`/`Reason::text`),
but could not link it.
Live checks still owed (instance 2):
1. No Lua errors; `lua_run print (nextsoldier.engine.Observe)` is a function.
2. `nb2_select` aimed at a citizen, `nb2_track start`, `nb2_watch add
   behavior enter FightBack`; hit the citizen: the alert prints once (with
   the last 20 steps), and `nb2_report` shows its sight, the `FightBack`
   transition with its reason, and its body's change.
3. `nb2_report file` writes under `data/nextsoldier/reports/`;
   `nb2_report 10 json` prints JSON lines.
4. Over rcon: `nb2_select npc_civilian`, then `nb2_track start` and
   `nb2_report` answer in the server console.
5. `nb2_watch state loco.motion.climb` alerts as a citizen climbs a ladder.

**Phase 7: not started.**

Working alongside: another session (clubrandom-44) works on the Combine and
popctrl entities in the same trees and runs instance 1; commit only your own
paths, never `git stash` a shared tree, and use instance 2.
