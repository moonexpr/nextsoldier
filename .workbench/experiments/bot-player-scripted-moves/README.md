# bot-player-scripted-moves

**Question:** What does the engine's PathFollower do with a bot player (nextbot_walker, the binary's
CreateBotPlayer) on a path segment that climbs a ladder, hops up a ledge, vaults an obstacle, or
crosses a laid sprint jump?

Decision B4 of `docs/api-authoring-plan.md` (task A-12): scripted moves on a bot player are probed
live first, and their build is sized from the answer.

## Run

    .workbench/experiments/bot-player-scripted-moves/run.sh SERVER [SECONDS]

`SERVER` is GMod's linux64 dedicated server (`/home/user/.gmod/linux`). `run.sh` links NavGen+
(jaycemod's `addons/navgenplus`) into the server's addons and runs
`.workbench/bin/srcds_smoke/scripted_moves_smoke.lua` through `run_srcds_smoke_linux.sh` (both
modules built with `probe`, this addon and foundation linked) on gm_construct for SECONDS (default
200; a run takes about 150). What the smoke said goes to `results/<time>.txt`.

Two probes beside it answer one question each. `run_srcds_smoke_linux.sh` takes a smoke from
`srcds_smoke/` only, so each is copied there for its run and removed after:

    cp .workbench/experiments/bot-player-scripted-moves/ladder_down_probe_smoke.lua .workbench/bin/srcds_smoke/
    .workbench/bin/run_srcds_smoke_linux.sh SERVER 50 ladder_down_probe_smoke.lua

- `ladder_down_probe_smoke.lua`: which keys put a bot at the vent's lip on the ladder, pressed by
  the probe itself through `SetupMove` (a bot player's `StartCommand` moves nothing).
- `empty_spec_probe_smoke.lua`: whether `engine.ComputePath` with an empty spec crashes the
  server.

The smoke makes one `nextbot_walker` with `player.CreateNextBot2` and walks it through each case.
For each case it gives the bot a new life (`Spawn`), puts it at the start, waits a second,
dispatches its VInputs with `audit` (so `engine.VInputsReport` counts every slot of its locomotion)
and sends it with the walker's own `WalkTo`. It records the segments the engine laid, the bot's
position every 0.1 s, the first `engine.PathOutcome`, how `WalkStatus` ends (or 15 s), and the
VInputs' report.

- **Ladder:** gm_construct's only nav ladder (id 1, 79 units), from its bottom area to its top
  area and back. Its top is a vent (area 2269, `NAV_MESH_CROUCH`), so the way down starts from
  where the climb left the bot, crouched, put back at the top area's centre with no new life. Two
  more cases test bug 1: `ladder_let_go` lets the walk go as soon as the ladder holds the bot, and
  `walk_after_ladder` walks on from there with no new life. Before them the smoke runs NavGen+'s
  `navgenplus.mesh.ladders.Reconnect` (with `navmesh.Save` stubbed, so nothing is saved).
- **Pool:** a walk from the first underwater area (91) to the dry area beside it (419). The
  smoke records how far the path's first point is from the bot (bug 4).
- **Ledge:** three links drawn (seed 20261217) from the 25 that rise more than the step (18) and
  no more than the jump (58), both areas flat and dry. The walk goes from the lower area's centre to
  the upper one's.
- **Vault:** a frozen prop across the middle of a 440-unit walk on the largest flat area (area 1,
  1250 square). The mesh knows nothing of it, so the path is the engine's trivial two-point path.
  The props are a crate (41 x 40 x 40), a concrete barrier (21 x 113 x 49), no prop (the baseline),
  and a cargo container (133 x 388 x 130), too tall for any jump: the state broken on purpose.
- **Sprint jump:** NavGen+'s own `navgenplus.mesh.links.Bridge`, run on the mesh in memory with a
  host that gives it only the player masks and the walker's body. It linked 1087 of 1195 seams
  and laid 268 of 794 sprint jumps. Nothing is saved. Three were drawn (seed 20261217); the walk
  goes from the take-off area's centre to the landing area's. The walker's path spec has no
  `sprints`, so its search takes the jump as a plain link.

The ladder cases run last. A bot that is let go of on the ladder stayed in `MOVETYPE_LADDER`, even
after `Spawn` (see the findings), so each case sets `MOVETYPE_WALK` after the new life and records
the move type it found. Each case's track also records the keys its last command held and its
pitch, and the path is read through the walker's `GetPaths`.

## Status: answered (2026-12-17, engine build 27328237, linux64, gm_construct, 2271 areas)

The addon was at `790d999` when the native modules were built. No native file or Lua file that the
walk reads changed up to `1616f47`. The three runs (`results/20261217-224406.txt`, `-224726`,
`-225046`) are byte for byte the same, timings included. The console showed no Lua error.

| Case | Segment the engine laid | What the follower did | Got there | Time | What stopped it |
|---|---|---|---|---|---|
| ledge1, 2125 to 2086, rise 32 | `CLIMB_UP` | `ClimbUpToLedge` x2; z 2465 to 2532 and onto the ledge at 2496 | yes, 12.5 across, dz 0 | 1.65 s | `arrived` |
| ledge2, 2191 to 2074, rise 32 | `CLIMB_UP` | `ClimbUpToLedge` x1 | yes, 14.0, dz 0 | 1.21 s | `arrived` |
| ledge3, 2114 to 2076, rise 32 | `CLIMB_UP` | `ClimbUpToLedge` x1 | yes, 14.3, dz 0 | 1.36 s | `arrived` |
| vault_none (baseline) | `ON_GROUND` x2 | walked straight | yes, 14.9 | 2.19 s | `arrived` |
| vault_crate, 40 high | `ON_GROUND` x2 | `IsEntityTraversable` x23, `ClimbUpToLedge` x1; z up 69 and over | yes, 16.9 | 2.64 s | `arrived` |
| vault_barrier, 49 high | `ON_GROUND` x2 | `IsEntityTraversable` x26, `ClimbUpToLedge` x1; z up 68 and over | yes, 16.3 | 2.47 s | `arrived` |
| broken_container, 130 high | `ON_GROUND` x2 | `IsEntityTraversable` x4640, no climb asked. The drive's own crouch jump when stuck lifts it 55 to 68 units every 1.6 s against the container | no, 302 short | 15 s, no end | nothing: the path is never let go; `PathOutcome` stays nil and `WalkStatus` stays `moving` |
| sprint1, 1070 to 1477, flight 0.77 s | `JUMP_OVER_GAP` | `JumpAcrossGap` x1; z 240 to 307 and landed | yes, 15.1, dz 0 | 1.74 s | `arrived` |
| sprint2, 1407 to 1070, flight 0.87 s | `JUMP_OVER_GAP` | `JumpAcrossGap` x1; z 240 to 307 | yes, 15.8, dz 0 | 1.95 s | `arrived` |
| sprint3, 737 to 366, over gm_construct's pool | `JUMP_OVER_GAP` | no `JumpAcrossGap` asked. The bot walked into the water and swam across at 160 units a second, off the ground for 4.8 s | yes, 2.5, dz -14.6 | 5.13 s | `arrived` |
| ladder_up, 2229 to 2269 | `LADDER_UP` (`GO_LADDER_UP`, ladder 1) | walked to the ladder's foot. GMod's movement put the player in `MOVETYPE_LADDER` for 2.1 s, but z stayed at -96. `IsUsingLadder` x257, `ClimbLadder` never asked | no, 34 across, 80 below | 3.12 s | `failed`; yet `WalkStatus` said `reached` |
| ladder_down, 2269 to 2229 | none | nothing to follow | no | 0 | `engine.ComputePath` found no path, so `WalkTo` answered nil (`unreachable`) |

The case "would a climb that is too tall be climbed" is the container. Its failure is the one
the probe was built to see, and it shows the probe can report a walk that does not get there.

### What the follower does, by case

- **Hop up a ledge: works.** The engine lays `CLIMB_UP` at the ledge's foot. The follower asks
  `PlayerLocomotion::ClimbUpToLedge` (once, or twice when the first jump falls short), the drive
  jumps, and the bot stands on the ledge with the path `arrived`, in 1.2 to 1.7 s.
- **Vault an obstacle: works up to the jump.** No segment marks the obstacle: the path is the
  trivial one, and the follower finds the prop itself (`IsEntityTraversable`, its climbing check)
  and asks `ClimbUpToLedge`. The crate and the barrier cost 0.3 to 0.45 s over the bare walk.
  Against a prop it cannot climb, the follower asks no climb and **never lets the path go**. The
  drive's own stuck crouch jump (`nb_player::drive`, `STUCK_TIME`) bounces the bot against it
  for as long as the walk lasts.
- **Sprint jump: works on dry ground.** A NavGen+ link across a gap is laid `JUMP_OVER_GAP` even
  though the spec does not price it as a sprint. The follower asks `JumpAcrossGap` once, the
  locomotion's leap carries the bot over, and it arrives in 1.7 to 2.0 s. Over the pool no jump
  was asked: the bot walked off the take-off into the water and swam to the landing.
- **Climb a ladder: does not work.** The engine lays `LADDER_UP` with its ladder, and the follower
  takes the bot to the ladder's foot. Nothing climbs: the locomotion is never asked `ClimbLadder`
  (the audit counts every slot, and the slot was never called), and `IsUsingLadder` is the plain
  `ILocomotion`'s. GMod's player movement puts the player on the ladder, but the drive's keys move
  it neither up nor down. About 2 s later the follower lets the path go as `failed`. Going down,
  the search finds no path at all.

### Bugs found, and fixed by B4's build (2026-12-18, engine build 27328237, linux64)

1. **A bot player let go of on a ladder stays on it for good.** In the first run
   (`results/20261217-221752-no-respawn.txt`, the cases walked one after another with no new
   life) and in the second (`-222142`, a `Spawn` before each case), every case after `ladder_up`
   started in `MOVETYPE_LADDER`. Each travelled 0 units in 15 s with `PathOutcome` nil.
   `Spawn` does not give it back a walk. Nothing in NextBot2 takes the player off the ladder when
   its path or drive ends.
   **Fixed:** a driven bot held on a ladder it uses none of presses jump
   (`nb_player::ladder::jumps_off`), and a bot whose drive ends while the game holds it on a
   ladder, or moves it onto one, goes on pressing jump until the ladder lets it go
   (`nb_player::ladder::Hold`, `engine.LettingGoOfLadder`). GMod's ladders are HL2's useable ones
   (`CHL2GameMovement`): they hold a player for as long as its ladder is set, and put
   `MOVETYPE_LADDER` back each tick, so writing a walk over it frees nobody. The first fix did
   that, and in its run (`results/20261218-041341.txt`) `walk_after_ladder` still started in
   `MOVETYPE_LADDER`, 0.3 s after the let go. Only the ladder's own move lets go, on the jump key.
   A class's command written in Lua takes the place of the keys the binary presses, so
   `base_nextbot_player`'s `StartCommand` presses jump while `engine.LettingGoOfLadder` says so. In
   `results/20261218-044721.txt` the bot let go of on the ladder came off it and stood at its foot
   (z -96) by the next case, which started in `MOVETYPE_WALK` and arrived in 0.82 s.
2. **`nextbot_walker`'s `WalkStatus` says `reached` at a ladder's foot.** `FollowStatus` judges by
   where the bot stands, within `FOLLOW_ARRIVE_RANGE` (64) across and `FOLLOW_ARRIVE_HEIGHT` (80)
   in height. The ladder's top is 79 above its foot, so a path the follower let go of as
   `failed`, 80 units below its goal, is reported as reached. `engine.PathOutcome` was right.
   **Fixed:** `WalkStatus` is `engine.PathOutcome`'s word (`arrived` is `REACHED`, `failed` and
   `stuck` are `STUCK`), and both constants are gone. A path that is no longer valid and that the
   engine has no word on (Lua invalidated it, or the mesh changed under it) is `STUCK` as well, so
   such a walk does not stay `moving`.
3. **A path against an obstacle it cannot climb is never let go.** The engine's follower gives a
   bot player's path no failure for being stuck: 15 s against the container brought 744 `IsStuck`
   calls, and the path and the walk stayed under way. A kept move that should give up (A2's
   `FAIL_STUCK`, `base_nextbot_player`'s `OnMoveToFailure`) has to decide that itself.
   **Fixed:** the drive gives the path up once its bot has been stuck for `STUCK_LIMIT` (3 s,
   `nb_player::follow`), and `engine.PathOutcome` says `stuck`. `base_nextbot_player` settles that
   as `FAIL_STUCK`. The container now ends `stuck` at 6.13 s.
4. **A search started in the water begins where the bot last stood on the mesh.** In the runs
   before the "dry" filter (`-222516`, `-222933`, `-223302`, `-223622`), the third ledge started
   in gm_construct's pool (area 432). The path's first point was in the area of the spawn point
   the bot had just left (area 24 in those four runs, 190 in `-222142`), more than 2000 units away, and the follower swam the bot toward it until the 15 s limit.
   `engine.ComputePath` starts from the bot's last known area, which standing in the water does
   not update.
   **Fixed:** where a bot player's last known area is gone or more than `START_AREA_RANGE` (100)
   from its feet, `engine.ComputePath` starts the search from the area nearest it
   (`navmesh.GetNearestNavArea` within `NEAREST_AREA_REACH`, 500) and puts the last known area
   back after (`nb_locomotion::path_start`). The field is found through `NextBot:GetLastKnownArea`
   in each binary (`memory::last_area`). `pool_start`'s first point is 0 units from the bot.
5. **`nextbot_walker`'s path is out of reach.** `GetPaths` (the core contract's) lists
   `state.moving.path`. The walker's engine-followed path is `state.follow.path`, so the probe
   reads that private field to record the segments.
   **Fixed:** the walker's `GetPaths` lists its followed path as its locomotion's. The live run
   found a second cause: `nextbot2.behavior.action.Paths` kept only tables, and GMod's `type`
   names a PathFollower `"PathFollower"`, so no engine path was ever listed. It now leaves out
   only the plain Lua types.

### What B4's build is sized by

A bot player on the engine's follower already hops ledges, vaults what it can jump, and makes
NavGen+'s sprint jumps, with no Lua in the tick. The build owes:

- ladders: answer `ClimbLadder`, `DescendLadder` and `IsUsingLadder` in `PlayerLocomotion` and
  turn them into the keys that climb (look along the ladder, forward), and take the player off
  the ladder when its walk ends (bug 1);
- the ladder down search (no path from a ladder's top area);
- a stuck limit on a followed path (bug 3);
- `nextbot_walker`'s arrival judged by `engine.PathOutcome` (bug 2), and its path on `GetPaths`
  (bug 5).

**Not answered:** one map and one ladder; win64 not run; a sprint jump the bot's run cannot
carry (`sprintJump` refusing it) not tried; ladder down never reached the follower.

## B4's build, run live (2026-12-18, engine build 27328237, linux64, gm_construct)

The first run was `results/20261218-041341.txt`, built from the addon at `9d0a86c` with the fixes
below on top of it. The run below is `results/20261218-044721.txt`, built from `3a867ae` with the
ladder let go of bug 1 on top of it, uncommitted when the modules were built. Its smoke also keeps
each tick's change of move type (`movetypes`). The ladder rows are from `results/20261218-091056.txt`,
built from `894f6f3` with the dismount at the top looking level on top of it (below). Its other
cases were the same as in `-044721`. Every case got there or ended as it should:

| Case | Got there | Time | Ended |
|---|---|---|---|
| ledge1, ledge2, ledge3 | yes, 12.5 to 14.3 across, dz 0 | 1.65, 1.21, 1.36 s | `arrived` |
| vault_none, vault_crate, vault_barrier | yes, 14.9 to 16.9 across | 2.19, 2.64, 2.47 s | `arrived` |
| broken_container | no, 306 short | 6.13 s | `stuck` (3 s stuck), `WalkStatus` `stuck` |
| pool_start, area 91 to 419 | yes, the path's first point 0 from the bot | 2.22 s | `arrived` |
| sprint1, sprint2, sprint3 | yes | 1.74, 1.95, 5.13 s | `arrived` |
| ladder_up, 2229 to 2269 | yes, 17.1 across, dz 0, 0.2 s on the ladder, 7 changes of move type | 1.47 s | `arrived` |
| ladder_down, 2269 to 2229 | yes, 17.3 across, dz 0, 0.2 s on the ladder, climbed down | 1.41 s | `arrived` |
| ladder_let_go | cut as the ladder held it | 0.91 s | let go on the ladder, then off it by the next case |
| walk_after_ladder, from where it was let go | yes, 16.4 across, dz 0, started in `MOVETYPE_WALK` at z -96 | 0.82 s | `arrived` |

**The climb up hung at the top for 1.9 s, and no longer does.** In `-044721` its track has
`MOVETYPE_NONE` from 1.3 to 3.1 s, the bot held at z -5 under the vent's ceiling. Each tick's move
type showed why: from 1.17 s it changed 97 times, walking, then `MOVETYPE_NONE`, then
`MOVETYPE_LADDER`, then walking again, a cycle every few ticks. Off the ladder, the dismount looked
up 45 degrees toward where it was sent, as the SDK's `DismountLadderTop` does, and pressed forward.
HL2's ladders move a player pressing forward within reach of one back onto it when it looks along
the ladder (`CheckLadderAutoMountCone`, a forced move of `MOVETYPE_NONE`). Back on the ladder, the
dismount jumped at once, its head still pitched up (-45 in the track), so each jump went into the
ceiling. The cycle ended only when the dismount's `DISMOUNT_TIME` (2 s) ran out.
**Fixed:** the dismount at the top looks level, held or not (`nb_player::ladder`). In `-091056` the
climb is put back on the ladder once (1.18 s), jumps off level at 1.21 s, and is in the vent by
1.4 s, where the climb ends at its dismount and the follower walks on. The case changes move type 7
times, where it changed 100, and arrives in 1.47 s, where it took 3.37 s. `walk_after_ladder` still
starts in `MOVETYPE_WALK` at z -96 and arrives in 0.82 s.

The way down, as its track has it: at 0.2 s the bot walks over the top looking down (pitch 58);
at 0.4 s the ladder holds it (`MOVETYPE_LADDER`, z -7, pitch 63); at 0.6 s it is still held, 33
units lower, pressing forward; at 0.9 s it stands at the foot (z -96) and walks on.

What the climb needed, found live:

- **The follower never asks `ClimbLadder` or `DescendLadder`.** GMod's path lays a ladder's point
  32 units out from it, and the follower takes that point as reached within its goal tolerance
  (25), before the ladder is within `nb_ladder_align_range` (50). So the drive starts the climb
  itself once the bot's feet are within `MOUNT_REACH` (32) of a ladder leg's point
  (`nb_player::ladder::due`). The audit counts no `ClimbLadder` in any run.
- **The top is a crouch area.** Standing, the climb stopped at -40, its head under the vent's
  ceiling. The climb crouches from the ladder on where the top area is `NAV_MESH_CROUCH`.
- **A ceiling over the top keeps the bot on the ladder.** Crouched, the climb stops with its feet
  at -9, over the top (-16), and the game still holds it on the ladder. Pushed toward the vent it
  only climbs. A probe of each key showed that only a jump, forward and crouched, looking level,
  takes it in (it landed 195 units into the vent). The dismount at the top does that while the
  ladder holds it.
- **The way down needs the top area to list the ladder.** Area 2269 listed ladder 1 at no side, so
  no search took it down. NavGen+'s `navgenplus.mesh.ladders.Reconnect` lists each ladder at its
  foot's and its top's areas where they lack it (Valve's `CNavArea::ConnectTo`), as a loaded mesh
  is repaired. After it the search lays `LADDER_DOWN`.
- **The way down needs the bot to look down.** In the run before (`results/20261218-033714.txt`,
  and the evaluator's `-035017`), `ladder_down` arrived without ever being on the ladder: it walked
  off the vent's lip looking level and fell 80 units. A taller ladder would have hurt it. GMod's
  movement takes a player onto a ladder only along where it looks, and the ladder is below the
  lip. `ladder_down_probe_smoke.lua` put the bot at the lip and pressed keys itself through
  `SetupMove` (`results/20261218-ladder-down-probe.txt`). Each try walked forward over the lip
  looking 60 degrees down, and in each the ladder took it; pressing forward, still looking down,
  took it to the foot at 200 units a second. The approach down now
  looks down and out over the top (the SDK's own approach looks level).
- **The climb measured the bot's feet by its keys.** The way down starts with the bot crouched in
  the vent, but a new drive's posture stands until it presses crouch. Its feet were taken 36 units
  under where they were, under the ladder's bottom plus a jump, so the climb ended on its first
  tick, as at a ladder's foot. The feet are now measured by the hull as the game has it (m_fFlags'
  `FL_DUCKING`). The way down of the run before ended on its first tick in the same way.
- **The vent is one way.** Area 2269 links to 2271, but 2271 does not link back. A bot that runs on
  past 2269 stands nearest 2271, and no path from there goes down: `WalkTo` answers unreachable.
  That is the mesh's, so `ladder_down` starts at 2269's centre.

An empty spec, `engine.ComputePath (path, ply, goal, {})`, was said to crash the server in the
ladder probe. `empty_spec_probe_smoke.lua` called it for a bot on dry ground, one in the pool (its
last known area stale) and one held on the ladder, under `pcall` and without it
(`results/20261218-empty-spec-probe.txt`). Each call raised `ComputePath: spec.jumpHeight is a
number`, and the server ran on. The crash did not come back.

**Not answered:** win64 not run live, and its unit tests have three failures that predate B4
(`area_layout.rs`, `reach.rs` and `path_compute.rs` hold RVAs that differ from the `server.dll` on
disk); one map and one ladder, whose
top is a vent; a ladder whose top area a standing body fits was not tried. The way down was seen
on the ladder at two samples 0.2 s apart; the smoke keeps no finer track of it.
