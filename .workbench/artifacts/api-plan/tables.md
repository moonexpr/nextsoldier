# The tables with methods in `lua/`, public or private

T-09 of `docs/api-authoring-plan.md`, measured on `claude/beautiful-allen-ed0hxk` at `e333ef6`
(2026-12-17) by `.workbench/experiments/api-tables/classify.py`. This is a list for the architect to
approve; it decides no rule.

## How a table was judged

A table is in the list when it carries at least one method (`function T:M` or `function T.M`, read by
`reference_source.read_lua_source`) and it is not an export a page already owes rows: `ENT`, `BOT`,
`TOOL`, the `COMMANDS` tables and the five `methods` sections' tables (`LocoMeta`, `navmesh`,
`CNavArea`, `CNavLadder`, `path`) and `player` are left out. An action's hooks (`On*`, `Should*`,
`Update`, `Init`, `InitialContainedAction`) are the protocol of `action.md` and are not counted
(plan section 2.2); an action is listed only where it has methods beyond them.

A table is PUBLIC when one of these reaches it, and PRIVATE when none does:

1. a public function returns it: a module's global, a member of an export or of a public table, whose
   `return` line makes it (`setmetatable`, `New`, `Orders.New`, a file's own maker such as `NewOrder`);
   followed one step through public tables (nav_notes' `Note`, by `Set:Drop`);
2. a port names it: at least two of its methods, and at least half, are in a `Port.New` list or a
   port-like list (`nextbot2.components.INTERFACES`, `retreat_search.MESH`);
3. a page of `docs/reference` names it: at least two of its methods, and at least half, in code spans
   of a page whose `module` or `methods` marker covers its file;
4. it is a global of a module (`BLIND`, `Session`, the player actors).

**By** says which decided: `script` where these signals settle it, `read` where the script could not
(a table returned only at a file's end, a method name the page uses for something else) or where its
signal misleads. Four readings overturn the script's verdict; they are listed after the totals.
"Commented" counts a method with a `--` or `---` comment on its line or anywhere above it in its
paragraph (one comment may head a run of one-liners), as the earlier survey counted.

## The tables

| Table | Kind | How reached | Verdict | By | Methods | Commented | Methods (_italic_: no comment) |
|---|---|---|---|---|---|---|---|
| `autorun/server/responserules.lua:40` `Service` | object | the global `ResponseRules` (`responserules.lua:26-27`), which base_nextbot2 speaks through (`sv_speech.lua:16`, `:54`); reached by its global name alone, and no page names it | PUBLIC | read | 4 | 2 | _Load_, Speaker, Speak, _Describe_ |
| `entities/base_nextbot2/body/sv_body.lua:43` `BodyHost` | object | the `host.body` that `engine.NextBotBody (bot, host)` takes (`engine.md:79`), whose methods the binary calls by name (`native/src/engine/nextbot_bind.rs:164`, `:190`): the table is base_nextbot2's (handed over at `sv_body.lua:146-147`), the interface the binary's | PUBLIC | read | 15 | 7 | _OnGround_, _Moving_, StartActivity, SetPlaybackRate, FrameAdvance, BodyMoveXY, SetCollisionBounds, Climb, _Dying_, _Refresh_, _Aim_, _PlaysJump_, JumpAct, _ClassAnimation_, _DefaultAnimation_ |
| `entities/base_nextbot2/body/sv_body.lua:113` `BodyState` | object | kept as `self.state.body` (`init.lua:170`), which no page of base_nextbot2 names; its one method is called only by `sv_locomotion.lua:722` | PRIVATE | read | 1 | 1 | LadderAnimation |
| `entities/base_nextbot2/body/sv_body.lua:128` `Body` | object | the file's own table, `include`d by `base_nextbot2/init.lua` alone (`Body.Form`, `:170`) | PRIVATE | read | 1 | 1 | Form |
| `entities/base_nextbot2/body/sv_speech.lua:15` `Speech` | object | the file's own table, `include`d by `init.lua:31`; `Speech.New` returns a plain table, not `Speech` (`sv_speech.lua:16`); the page's `New` is another | PRIVATE | read | 1 | 0 | _New_ |
| `entities/base_nextbot2/locomotion/sv_jumps.lua:43` `Jumps` | object | functions of the file, called by `init.lua:177` and `sv_locomotion.lua` (`:162`, `:496`, `:514`); `Jumps.New` returns a plain table kept as `self.state.jumps` | PRIVATE | read | 12 | 12 | New, SprintLimits, SprintTold, SprintJumpOf, SprintPathGoal, ClimbPathGoal, PassBesidePathGoal, ClimbLedge, PlanVault, PushVault, VaultPath, TakeHop |
| `entities/base_nextbot2/locomotion/sv_locomotion.lua:62` `Loco` | object | answers `[LOCOMOTION]` (`lua/nextbot2/components.lua:33`) | PUBLIC | script | 26 | 26 | Configure, Own, New, Update, Step, Climb, CanClimb, Begin, EndClimb, Path, Follow, Precise, Chase, PlanFollow, Pace, Land, Hold, Traits, Repath, Plan, Move, Leg, ChaseStep, Recovering, Arrived, ClimbPathLadder |
| `entities/base_nextbot2/locomotion/sv_locomotion.lua:306` `recording` | object | no public function returns it, no port names it, no page names it | PRIVATE | script | 2 | 2 | Wrap, Finish |
| `entities/base_nextbot2/locomotion/sv_motion_engine.lua:19` `Engine` | object | it answers the `ENGINE` port, but that port is base_nextbot2's own seam for fakes (`sv_motion.lua:30`, in a file-local `_M` that `sv_locomotion.lua:25` includes), which no page names; the script's port signal says PUBLIC | PRIVATE | read | 8 | 2 | _Stop_, Place, _Approach_, _Follow_, ClimbsLadder, _Valid_, _VisibleEnemy_, _Face_ |
| `entities/base_nextbot2/vision/sv_vision.lua:74` `DefaultAttention` | object | returned by `ENT:GetAttentionStrategy` (:305) | PUBLIC | script | 1 | 1 | Notice |
| `entities/base_nextbot2/vision/sv_vision.lua:203` `Attending` | object | kept as `self.state.attention` (`init.lua:180`) and reached only through `ENT` methods that wrap it (`sv_vision.lua:309-335`) | PRIVATE | read | 5 | 4 | _New_, ReadExposure, Update, Follow, Focused |
| `entities/base_nextsoldier/sv_intention.lua:16` `Intention` | object | no public function returns it, no port names it, no page names it | PRIVATE | script | 2 | 1 | _New_, Update |
| `entities/info_annotator.lua:33` `nav_notes` | global | 2 of its methods named on `nextbot2/info-annotator.md` | PUBLIC | script | 2 | 2 | FindAt, Annotator |
| `entities/nextbot_cscanner/behavior.lua:190` `Scanner` | action | the `Scanner` action family `nextbot-cscanner.md` names; `Carry` is the step its members share (`behavior.lua:276`, `:307`, `:343`), called nowhere else | PUBLIC | read | 1 | 1 | Carry |
| `includes/modules/nav_notes.lua:112` `Set` | object | returned by `New` (:94) | PUBLIC | script | 13 | 8 | _Changed_, Drop, Remove, RemoveByName, _RemoveAll_, Expire, SetEnabled, FindAt, SetParts, _Count_, _Version_, _Notes_, BriefBot |
| `includes/modules/nav_notes.lua:170` `Note` | object | returned by `set:Drop` (`nav_notes.lua:137-151`), and `nav-notes.md:59` says it has `Remove ()` | PUBLIC | read | 1 | 0 | _Remove_ |
| `includes/modules/nav_notes.lua:241` `Found` | object | 4 of its methods named on `nextbot2/nav-notes.md` | PUBLIC | script | 5 | 4 | __call, Where, Filter, _Count_, List |
| `includes/modules/responserules.lua:101` `Criterion_` | object | returned by `Criterion` (:86) | PUBLIC | script | 1 | 1 | Matches |
| `includes/modules/responserules.lua:147` `Contexts_` | object | returned by `Contexts` (:143) | PUBLIC | script | 2 | 1 | _Apply_, Active |
| `includes/modules/responserules.lua:348` `System_` | object | returned by `System` (:311) | PUBLIC | script | 3 | 3 | Counts, Best, Speak |
| `includes/modules/responserules_script.lua:68` `Parser` | object | made inside `Loader:File` (`:314`); `Load` returns the definitions, not the parser (`:328`) | PRIVATE | read | 15 | 10 | _Fail_, Next, _Unget_, Waiting, _Number_, Interval, _Define_, Criterion, Option, Line, Response, Names, Rule, Enumeration, _File_ |
| `includes/modules/responserules_script.lua:304` `Loader` | object | made inside `Load` (`:319`), which returns `loader.defs`, not the loader | PRIVATE | read | 1 | 0 | _File_ |
| `nextbot2/behavior/action.lua:80` `Base` | object | 4 of its methods named on `nextbot2/action.md` | PUBLIC | script | 4 | 1 | New, _Init_, _HoldLegs_, _ReleaseLegs_ |
| `nextbot2/behavior/action.lua:112` `REGISTERED` | object | returned by `Registered` (:121) | PUBLIC | script | 3 | 3 | Get, Has, Names |
| `nextbot2/behavior/action.lua:192` `npc` | object | returned by `DebugNpc` (:189); answers `SUBJECT` (`lua/nextbot2/debug/subjects.lua:22`) | PUBLIC | script | 2 | 2 | Stack, Watch |
| `nextbot2/behavior/action.lua:260` `EngineRoot` | object | returned by `EngineBehavior` (:245) | PUBLIC | script | 9 | 7 | Start, Update, Event, Query, Destroy, Watch, _Stack_, IsEmpty, _Describe_ |
| `nextbot2/behavior/battery.lua:62` `Battery` | object | returned by `New` (:40) | PUBLIC | script | 6 | 1 | Settle, _Level_, _Fraction_, _Draw_, _Reward_, _Exhausted_ |
| `nextbot2/behavior.lua:45` `ResponderClass` | object | returned by `Responder` (:41) | PUBLIC | script | 4 | 0 | _Set_, _Answers_, _Query_, _Event_ |
| `nextbot2/body/area_exposure.lua:40` `AreaExposure` | object | returned by `New` (:30) | PUBLIC | script | 7 | 0 | _Size_, _NewestArea_, _ExposedArea_, _ClearAll_, _EnterArea_, _PruneHidden_, _LookAround_ |
| `nextbot2/body/attention.lua:129` `Attention` | object | returned by `New` (:49) | PUBLIC | script | 8 | 8 | Track, Forget, Focus, AttendTo, Disregard, IsAwareOf, AwareFor, LookRequest |
| `nextbot2/body/melee_interval.lua:55` `Interval` | object | returned by `New` (:39) | PUBLIC | script | 6 | 0 | _Ready_, _Start_, _Impact_, _InReach_, _HitAngle_, _Lands_ |
| `nextbot2/body/player_body.lua:201` `Body` | object | returned by `New` (:48) | PUBLIC | script | 1 | 1 | Command |
| `nextbot2/body/watching.lua:45` `Runs` | object | returned by `New` (:25) | PUBLIC | script | 5 | 0 | _Start_, _Resume_, _Wake_, _Stop_, _Running_ |
| `nextbot2/components/standins.lua:28` `BLIND` | global | answers `[VISION]` (`lua/nextbot2/components.lua:48`); a global of `nextbot2.components.standins` | PUBLIC | script | 20 | 0 | _Look_, _Events_, _Enemy_, _Visible_, _Recognized_, _Estimate_, _Stress_, _Hurt_, _Hear_, _Reset_, _Attend_, _Unattend_, _SetRelation_, _SetFactionRelation_, _Join_, _Leave_, _Factions_, _Disposition_, _SetUrgency_, _Pin_ |
| `nextbot2/components/standins.lua:50` `HEADLESS` | global | answers `[BODY]` (`lua/nextbot2/components.lua:45`); a global of `nextbot2.components.standins` | PUBLIC | script | 4 | 0 | _Tick_, _Reset_, _IsCrouching_, _SetCrouching_ |
| `nextbot2/components/standins.lua:65` `Still` | global | answers `[LOCOMOTION]` (`lua/nextbot2/components.lua:33`); a global of `nextbot2.components.standins` | PUBLIC | script | 16 | 0 | _New_, _Update_, _Climb_, _CanClimb_, _Begin_, _EndClimb_, _Chase_, _Follow_, _Precise_, _PlanFollow_, _Path_, _Repath_, _Arrived_, _Pace_, _Land_, _Hold_ |
| `nextbot2/components.lua:163` `PartsMethods` | object | 2 of its methods named on `nextbot2/components.md` | PUBLIC | script | 2 | 2 | Kept, Make |
| `nextbot2/debug/model.lua:218` `Subscription` | global | returned by `NewSubscription` (:208); a global of `nextbot2.debug.model` | PUBLIC | script | 8 | 4 | SetLayers, _SetFilter_, Select, Forget, _Shows_, _IsActive_, Draws, _Wants_ |
| `nextbot2/debug/model.lua:408` `CostRecorder` | global | returned by `NewCostRecorder` (:395); a global of `nextbot2.debug.model` | PUBLIC | script | 3 | 3 | Record, Expanded, Explored |
| `nextbot2/debug/model.lua:700` `BehaviorLog` | global | returned by `NewBehaviorLog` (:673); a global of `nextbot2.debug.model` | PUBLIC | script | 3 | 1 | _Transition_, _Event_, Entries |
| `nextbot2/debug/route_record.lua:226` `graph` | object | made by the local `Graph` (`:224`) and handed only to `graph.pathfinder` inside `Replay` (`:248`); it answers foundation's pathfinder graph port, which is foundation's | PRIVATE | read | 3 | 3 | Neighbors, Cost, Estimate |
| `nextbot2/debug/subjects.lua:28` `Own` | object | answers `SUBJECT` (`lua/nextbot2/debug/subjects.lua:22`) | PUBLIC | script | 6 | 0 | _Stack_, _Watch_, _PathWatch_, _Vision_, _Sight_, _Look_ |
| `nextbot2/debug/subjects.lua:43` `Controlled` | object | answers `SUBJECT` (`lua/nextbot2/debug/subjects.lua:22`) | PUBLIC | script | 6 | 0 | _Stack_, _Watch_, _PathWatch_, _Vision_, _Sight_, _Look_ |
| `nextbot2/debug/sv.lua:38` `Clock` | object | no public function returns it, no port names it, no page names it | PRIVATE | script | 1 | 0 | _Now_ |
| `nextbot2/debug/sv.lua:54` `Controller` | object | no public function returns it, no port names it, no page names it | PRIVATE | script | 22 | 12 | _SubscriptionOf_, Subscriptions, Collect, _SetPathWatch_, _SetBehaviorWatch_, ApplyWatches, _Forget_, _SendState_, _SendPath_, SendCost, Resend, _SendBehavior_, SendVision, SendLookAt, _SendNav_, _Tick_, OnPathComputed, _OnRemoved_, OnMark, Changed, Aimed, Target |
| `nextbot2/debug/trace.lua:252` `Session` | global | returned by `NewSession` (:231); a global of `nextbot2.debug.trace` | PUBLIC | script | 13 | 5 | _Select_, _Selects_, _Traces_, _Track_, _Stop_, Clear, _AddWatch_, _AddStateWatch_, _Watches_, ClearWatch, Record, CheckState, Steps |
| `nextbot2/debug/wire.lua:20` `NbDebug` | object | the module `nextbot2.debug.wire`, published by hand (`wire.lua:16-17`); reached by its global name alone, and no page has a section for it | PUBLIC | read | 3 | 1 | Allowed, _Send_, _Listen_ |
| `nextbot2/extensions/pursuit.lua:167` `Budget` | object | returned by `NewBudget` (:158) | PUBLIC | script | 2 | 2 | Allows, Spend |
| `nextbot2/locomotion/flight.lua:111` `Locomotor` | object | returned by `New` (:72); answers `[LOCOMOTION]` (`lua/nextbot2/components.lua:33`) | PUBLIC | script | 18 | 15 | Update, Cmd_FlyTo, Cmd_Hover, Pursue, _Follow_, _Precise_, _Chase_, PlanFollow, Path, Repath, Arrived, Climb, CanClimb, Begin, EndClimb, Pace, Land, Hold |
| `nextbot2/locomotion/move.lua:66` `MoverClass` | object | returned by `Mover` (:59) | PUBLIC | script | 4 | 3 | Start, _Current_, Stop, Settle |
| `nextbot2/player/actors.lua:25` `Locomotion` | global | a global of `nextbot2.player.actors` | PUBLIC | script | 19 | 19 | Approach, DriveTo, FaceTowards, Jump, Run, Walk, Stop, IsRunning, SetDesiredSpeed, GetDesiredSpeed, IsAttemptingToMove, IsOnGround, IsClimbingOrJumping, GetSpeed, GetRunSpeed, GetWalkSpeed, GetStepHeight, GetMaxJumpHeight, GetDeathDropHeight |
| `nextbot2/player/actors.lua:69` `Body` | global | a global of `nextbot2.player.actors` | PUBLIC | script | 13 | 11 | _AimHeadTowards_, _AimHeadTowardsEntity_, IsHeadAimingOnTarget, IsHeadSteady, SetDesiredPosture, GetDesiredPosture, GetActualPosture, SetArousal, GetArousal, GetHullWidth, GetHullHeight, GetStandHullHeight, GetCrouchHullHeight |
| `nextbot2/player/actors.lua:91` `Vision` | global | a global of `nextbot2.player.actors` | PUBLIC | script | 6 | 1 | _GetMaxVisionRange_, _GetMinRecognizeTime_, _GetDefaultFieldOfView_, _GetFieldOfView_, _SetFieldOfView_, IsIgnored |
| `nextbot2/world/navmesh_port.lua:13` `mesh` | object | returned by `MeshPort` (:9); answers `MESH` (`lua/nextbot2/locomotion/retreat_search.lua:24`) | PUBLIC | script | 4 | 0 | _AreaAt_, _Neighbors_, _Center_, _Closest_ |
| `nextbot2/world/travel.lua:42` `Queries` | object | returned by `New` (:27) | PUBLIC | script | 4 | 0 | _Distance_, _CanReach_, _Areas_, _Nearest_ |
| `nextsoldier/behavior/gib_behaviors.lua:549` `LegsStationary` | action | a global of `nextsoldier.behavior.gib_behaviors` | PUBLIC | script | 1 | 0 | _Head_ |
| `nextsoldier/behavior/gib_behaviors.lua:556` `LegsPatrol` | action | a global of `nextsoldier.behavior.gib_behaviors` | PUBLIC | script | 1 | 0 | _Head_ |
| `nextsoldier/behavior/gib_behaviors.lua:563` `LegsWander` | action | a global of `nextsoldier.behavior.gib_behaviors` | PUBLIC | script | 1 | 0 | _Head_ |
| `nextsoldier/behavior/gib_behaviors.lua:599` `LegsEvacuate` | action | a global of `nextsoldier.behavior.gib_behaviors` | PUBLIC | script | 1 | 0 | _Head_ |
| `nextsoldier/behavior/gib_behaviors.lua:619` `LegsStayClose` | action | a global of `nextsoldier.behavior.gib_behaviors` | PUBLIC | script | 1 | 1 | Head |
| `nextsoldier/behavior/group_identity.lua:127` `Order` | object | `Muster`, `FallBack` and `Assault` (`:825-845`) return instances of its subclasses through `NewOrder` (`:120`); `behavior.md` names 9 of its methods | PUBLIC | read | 31 | 29 | SetMode, SetExits, SetRoom, Places, StagingOf, Staged, StagedAt, AllStaged, Signal, _Signalled_, BreachOf, DecoyOf, Decoy, Engage, _Engaged_, Breached, AllBreached, Contact, QuietSince, CallClear, Lead, Leave, Casualty, Recharge, Mustering, HeavyCasualties, Rout, Endanger, Seat, Hideout, HopsOf |
| `nextsoldier/behavior/group_identity.lua:334` `Gather` | object | returned by `Muster` (:825) | PUBLIC | script | 1 | 1 | Candidates |
| `nextsoldier/behavior/group_identity.lua:355` `Withdraw` | object | returned by `FallBack` (:830) | PUBLIC | script | 1 | 1 | Candidates |
| `nextsoldier/behavior/group_identity.lua:668` `Breach` | object | returned by `Assault` (:839) | PUBLIC | script | 2 | 2 | ThroughOne, Places |
| `nextsoldier/body/gestures.lua:67` `Memory_` | object | returned by `Memory` (:63) | PUBLIC | script | 3 | 0 | _Play_, _Killed_, _Calm_ |
| `nextsoldier/body/weapons.lua:108` `Magazine_` | object | returned by `Magazine` (:93) | PUBLIC | script | 4 | 0 | _Reloading_, _Ready_, _Fire_, _Rounds_ |
| `nextsoldier/host.lua:72` `DEFAULT` | global | answers `PORT` (`lua/nextsoldier/host.lua:22`); a global of `nextsoldier.host` | PUBLIC | script | 9 | 5 | _Movement_, PlayerFactions, _FactionEnemy_, PathClearance, PathDebug, _GazeUpdate_, _Marksmanship_, SolidMask, TeamOf |
| `nextsoldier/squad/behaviors/ambush.lua:27` `Lurk` | object | returned by `Ambush` (:48) | PUBLIC | script | 3 | 0 | _Places_, _Spring_, _Sprung_ |
| `nextsoldier/squad/behaviors/fortify.lua:91` `Hold` | object | returned by `Fortify` (:227) | PUBLIC | script | 10 | 2 | _Works_, _WorksOf_, _Places_, _Claim_, _Builder_, SetBuilt, _Built_, _Object_, _Leave_, Rout |
| `nextsoldier/squad/behaviors/occupy.lua:60` `Hold` | object | returned by `Occupy` (:170) | PUBLIC | script | 16 | 4 | Places, _PatrolOf_, Holding, _Leave_, _OnPatrol_, _Miss_, _Ask_, _Asked_, _Answered_, _Silent_, _LastHeard_, Alarm, _StackAt_, StandDown, _Appoint_, _AppointedTo_ |
| `nextsoldier/squad/behaviors/snipe.lua:73` `Mission` | object | returned by `Snipe` (:88) | PUBLIC | script | 5 | 1 | _Offer_, _Mission_, _Home_, _Holding_, Offered |
| `nextsoldier/squad/behaviors/snipe.lua:105` `LegsSnipe` | action | a global of `nextsoldier.squad.behaviors.snipe` | PUBLIC | script | 2 | 1 | FindHome, _Patience_ |

## Ports

`classify.py --ports`. Every port is public by what it is, but two are a file's own seam:

| Port | Methods | Reached |
|---|---|---|
| `nextbot2/contract.lua:17` `CORE` | 22 | a global of `nextbot2.contract` (added since docs-state.md) |
| `nextbot2/debug/subjects.lua:22` `SUBJECT` | 6 | a global of `nextbot2.debug.subjects` |
| `nextbot2/host.lua:23` `NEXTBOT` | 6 | a global of `nextbot2.host` |
| `nextbot2/player.lua:44` `SERVICES` | 5 | a global of `nextbot2.player` |
| `nextbot2/player.lua:65` `LOADER` | 2 | a global of `nextbot2.player` |
| `nextsoldier/behavior.lua:144` `PORT` | 43 | a global of `nextsoldier.behavior` |
| `nextsoldier/host.lua:19` `SOLDIER` | 3 | a global of `nextsoldier.host` |
| `nextsoldier/host.lua:22` `PORT` | 9 | a global of `nextsoldier.host` |
| `nextsoldier/squad/interactions/director.lua:26` `PORT` | 1 | a global of `nextsoldier.squad.interactions.director` |
| `entities/nextbot_cscanner/behavior.lua:53` `PORT` | 24 | the entity's own file, no module |
| `entities/base_nextbot2/locomotion/sv_motion.lua:30` `ENGINE` | 8 | base_nextbot2's own seam for fakes, no page (5 named nowhere, docs-state.md section 2) |
| `nextbot2/components.lua:32` `INTERFACES` (a list per component) | 38 | a global of `nextbot2.components` |
| `nextbot2/locomotion/retreat_search.lua:24` `MESH` (a list) | 4 | a global of `nextbot2.locomotion.retreat_search` |
| `nextbot2/world/travel.lua:22` `PORTS` (a list) | 3 | a global of `nextbot2.world.travel` |

Eleven `Port.New` ports, 129 methods (docs-state.md's 107 across ten, plus `CORE`'s 22); the three
lists, 45 more. The other capitalised name lists the script reads (`EVENTS`, `QUERIES`, `NETWORKED`,
`OUTPUTS` and the like) name hooks, outputs or networked fields, not ports, by reading.

## Handles

`classify.py --handles`: each `impl Native` in `native/` with a `NAME` and a `METHODS` table, its
metamethods left out. All nine are PUBLIC by reading: each is what a function on `engine.md` returns
(`engine.NextBotVision`, `NextBotBody`, `AdoptFlight`, `NodeRoutes`, lines 78-81; `engine.Components`,
line 119, makes the three actor handles; `engine.HullClearance`, line 126), or the native twin of
`nextbot2.body.attention`, whose `New` `body.md` names. Only `NodeRoutes` and `HullClearance` are named
on a page by their handle's name.

| Handle | Methods | With `///` |
|---|---|---|
| `native/src/engine/actor_bind.rs:537` `CLuaVision` | 20 | 5 |
| `native/src/engine/actor_bind.rs:778` `CLuaBody` | 16 | 2 |
| `native/src/engine/actor_bind.rs:840` `CLuaIntention` | 13 | 0 |
| `native/src/engine/flight_bind.rs:373` `CLuaNextBotFlight` | 9 | 8 |
| `native/src/engine/flight_bind.rs:517` `NodeRoutes` | 2 | 1 |
| `native/src/engine/nextbot_bind.rs:1022` `CLuaNextBotVision` | 23 | 17 |
| `native/src/engine/nextbot_bind.rs:1111` `CLuaNextBotBody` | 7 | 2 |
| `native/src/nb_attention/attention_bind.rs:21` `nextbot2.body.attention` | 8 | 8 |
| `native/src/nb_locomotion/clearance_bind.rs:323` `HullClearance` | 3 | 0 |

## Totals

| | Tables | Methods | Commented | No comment |
|---|---|---|---|---|
| PUBLIC, decided by script | 53 | | | |
| PUBLIC, decided by reading | 6 | | | |
| **PUBLIC** | **59** | **375** | 193 | 182 |
| of them actions, methods beyond their hooks | 7 | 8 | | |
| PRIVATE, decided by script | 4 | | | |
| PRIVATE, decided by reading | 9 | | | |
| **PRIVATE** | **13** | **74** | 48 | 26 |
| **All tables** | **72** | **449** | 241 | 208 |
| Ports (`Port.New`, then the lists) | 11 + 3 | 129 + 45 | | |
| Handles | 9 | 101 | 43 with `///` | 58 |

For D4's count, the object methods a page would owe rows are the 375 of the public tables. Two
narrower readings, for the architect to choose between:

- 367, leaving out the 8 methods of the seven public actions (`Head` on five `Legs*` modes, `Carry` on
  `Scanner`, `FindHome` and `Patience` on `LegsSnipe`): each is the family's own step, called only in
  its file, and plan section 2.2 owes an action one row.
- Fewer still if the static makers of a few public tables (`Loco.Configure`, `Loco.Own`, `Loco.New`,
  `Still.New`) are judged the base's own; not counted here.

With ports and handles: 375 + 129 + 101 = 605 rows (650 with the three port-like lists), against
docs-state.md's 290 object methods (stub pages only), 107 port methods and 102 handle methods.

## Where the script and the reading disagree

| Table | Script | Reading | Why |
|---|---|---|---|
| `sv_motion_engine.lua:19` `Engine` | PUBLIC (answers `ENGINE`) | PRIVATE | `ENGINE` is base_nextbot2's own seam, in a file-local `_M`, on no page |
| `sv_body.lua:43` `BodyHost` | PRIVATE | PUBLIC | `engine.NextBotBody (bot, host)` takes it as `host.body` and the binary calls its methods by name; the interface is public though the table is local |
| `autorun/server/responserules.lua:40` `Service` | PRIVATE | PUBLIC | it is the global `ResponseRules`, which no page names |
| `nextbot2/debug/wire.lua:20` `NbDebug` | PRIVATE | PUBLIC | it is the module `nextbot2.debug.wire`, published by hand, which no page has a section for |

The last two are reached by a global name alone, a way the task's three criteria do not list; they are
public by criterion 4 above, which the script applies only to files declaring `module (...)`.

## Against the earlier counts

docs-state.md (at `b205916`) counted 69 tables and 405 methods over the documented files, and 50
tables and 290 methods over the stub pages' files. This list counts 72 and 449 over every file in
`lua/`: four tables are in files no page covers (`ResponseRules`, the debug layer's `Clock` and
`Controller`, `nextbot2.debug.wire`), the seven actions are counted by their methods beyond their
hooks, and the reader is `reference_source.py` rather than the survey's own. The survey's numbers were
not recomputed here (its scripts no longer run on this tree, per its README).

## Limits

- A public table's methods are all counted public; a public table can still hold a method only its
  file calls (`Order`'s `Candidates` hooks on `Gather`, `Withdraw` and `Breach`, which `Order:Places`
  calls). Telling those apart is a per-method reading, not done here.
- The page signal matches method names in code spans; a common name (`New`, `Follow`, `Update`) can
  match another table's entry. The rows where that decided a verdict were read (`Speech`, `Parser`).
- `named on a page` counts any code span on a page covering the file, so it says a page reaches the
  methods, not that it documents them.
