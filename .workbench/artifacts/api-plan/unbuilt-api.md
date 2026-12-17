# Unbuilt public API on `indev`

Research artifact, 2026-12-17. `indev` at `b205916` (63 commits ahead of `main`).
Question: what public API is planned, stubbed, refused as not implemented, or stated by a doc
but absent from the code on `indev`?

Method: issue bodies over REST (nextsoldier #1, #2, #5, #6, #7, PRs #14, #22; jaycemod #4, #7,
#8, #14, #25), the docs on `indev`, greps of `lua/` and `native/` (not `native/target`, not
`vendor/`), a set difference of `ENT` against `BOT` methods, and a name diff of each side
branch against `indev`. Each item was checked against `indev`'s code; a claim the code already
meets is under "Stale claims". Docs are quoted as stated intentions, not obligations.

Layers: **nb2-lua** (`lua/nextbot2`, `lua/entities/base_nextbot2`, `lua/nextbots`),
**ns-lua** (`lua/nextsoldier`, `lua/entities/base_nextsoldier`), **gmsv_nextbot2**
(`native/src`), **nextbot2_api** (`native/api`), **gmsv_nextsoldier** (`native/nextsoldier`).
Size: S under a day, M days, L a week or more (my estimate from the evidence, not the owner's).

Not checked, so unverified throughout: anything on a live server; anything against a real
`server.dll`/`server.so` (none in this container); the native crates were grepped, not built.
The clone is shallow, so merge bases with the old side branches are unreliable; branch
comparisons below are by exported name, not by ancestry.

---

## A. Ready to build (specified, no engine work needed)

### A1. The kept move's `how.tolerance` is not read on a bot player
- Layer: nb2-lua. Size S. Specified.
- Evidence: `lua/nextbot2/locomotion/move.lua:1-2` "both bodies' one contract";
  `move.lua:67` stores `tolerance = how and how.tolerance`. `base_nextbot2` passes it on:
  `lua/entities/base_nextbot2/locomotion/sv_locomotion.lua:177`
  `self:Move(MODES[move.kind], move.goal, move.tolerance, now, move.route)`.
  `lua/nextbots/base_nextbot_player.lua` has no occurrence of `tolerance` (grep), so
  `BOT:FollowPath (me, goal, { tolerance = n })` accepts and ignores it.
- Stated intention: commit `b205916` "a kept move, the same contract as base_nextbot2's
  locomotion"; `docs/reference/nextbot2/base-nextbot-player.md:299` "The same contract".
- Depends on: whether `engine.Drive`'s orders or the `Path` take a tolerance (not checked).

### A2. A bot player's failure reasons are coarser than the contract's
- Layer: nb2-lua + gmsv_nextbot2. Size S to M. Partly specified.
- Evidence: `move.lua:27` defines `FAIL_NO_PATH_EXISTS, FAIL_STUCK, FAIL_FELL_OFF`.
  `base_nextbot_player.lua:462`
  `OUTCOMES = { arrived = { "reached" }, failed = { "failed", Move.FAIL_STUCK } }`: every
  follower failure is `FAIL_STUCK`. `engine.PathOutcome` answers only `"arrived"` or
  `"failed"` (`docs/reference/nextbot2/engine.md`, `native/src/nb_player/drive_bind.rs:388`).
  On `base_nextbot2` the kept move settles only `"reached"` or `"unreachable"`
  (`sv_locomotion.lua:466-489`), so it reports `FAIL_NO_PATH_EXISTS` alone; a stuck bot
  answers `"obstacle"`, which `move.lua:36` maps to "not settled". `FAIL_FELL_OFF` is emitted
  by no Lua on either body.
- Depends on: A decision on which reasons each body should report (so also C-class); a
  finer `PathOutcome` would need the engine follower's failure kind.

### A3. `BOT:PrecisePath` is walked as a follow
- Layer: nb2-lua / gmsv_nextbot2. Size M. Vague.
- Evidence: `docs/reference/nextbot2/base-nextbot-player.md:326` "On a bot player it is
  walked as `FollowPath`'s: the engine's follower stands it no closer".
  `base_nextbot_player.lua:465` `BOT:NewPath` always returns `Path ("follow")`.
  `base_nextbot2` has a real precise mode (`sv_locomotion.lua` `MODES`, "precise 8 u / never"
  in `docs/ARCHITECTURE.md:1014`).
- Depends on: A1 (tolerance), and how close `engine.Drive` can stand a player.

### A4. `BOT:GetLinkCost` is a hook nothing calls, and lacks the `route` argument
- Layer: nb2-lua. Size S (remove or wire). Vague: no doc says which.
- Evidence: `base_nextbot_player.lua:660` `function BOT:GetLinkCost (me, from, to, ladder)
  return nil end`; the only other `GetLinkCost` uses are `base_nextbot2`'s
  (`sv_locomotion.lua:716` takes `(from, to, ladder, route)` and is called at `:745-746`).
  A bot player prices by `BOT:GetPathSpec (me, route)` instead. The reference says "kept for
  parity ... Whether anything calls it for a bot player was not determined"
  (`base-nextbot-player.md:344`). `BOT:BehaveStart`/`BehaveUpdate` are the same kind
  (`:294-295` "Nothing calls it").
- Depends on: the engine search takes no Lua cost per link for a bot player
  (`engine.ComputePath` spec; `cost`/`extra` are the Lua twin's only), so wiring it means the
  `PricedInLua` path.

### A5. Water routes for a flyer
- Layer: gmsv_nextbot2 (+ nb2-lua). Size M. Specified in shape, unbuilt.
- Evidence: `native/src/nb_locomotion/node_routes.rs:42` "Water nodes, swum: refused for
  now"; `:69` `"{medium:?} routes are not implemented"`; test at `:358-362`.
  `native/src/engine/flight_bind.rs:453-462` accepts `"water"` and refuses it. Lua's
  `nextbot2.locomotion.flight.Routes (hull)` passes `"air"` only (`flight.lua:54`), so no Lua
  caller reaches the refusal. Confirmed as the task's example.
- Depends on: a swimmer's locomotion, which nothing in the repo has.

### A6. Attention's Lua interface (Valve's IAttention verbs)
- Layer: nb2-lua + gmsv_nextbot2 (both twins). Size M. Specified.
- Evidence: `docs/nextbot2-split-plan.md:385-390` "Attention's Lua interface (the operator,
  2026-12-02), tests first: ... `AttendTo(entity or position, significance, reason)`,
  `Disregard`, `IsAwareOf`, `AwareFor`, a `SIGNIFICANCE` enum (BORING, INTERESTING,
  COMPELLING, IRRESISTIBLE), in both twins". On `indev` `lua/nextbot2/body/attention.lua`
  exports `New`, `Track`, `Forget`, `Focus` only; `native/src/nb_attention/mod.rs:3` names the
  verbs in a comment only.
- Depends on: the same paragraph's open decision, "which arbiter owns the head" (see B3).

### A7. `nb2_debug` draws live annotations
- Layer: nb2-lua (debug). Size S to M. Specified in one line.
- Evidence: `docs/nav-annotations-plan.md` §3 phase 4: "**nb2_debug** draws live
  annotations, their radius, kind and whom they bind." No file under `lua/nextbot2/debug/`
  mentions annotations (grep: the two hits in `debug/model.lua` are unrelated comments). The
  plan's status line says "the dev map and a live check next".

### A8. `must_pass` legs are priced by straight distance
- Layer: nb2-lua. Size M. Specified as a known limit.
- Evidence: `docs/nav-annotations-plan.md` §4b: "must_pass's legs are priced by distance.
  GMod's `Path:Compute` searches only from the bot ... `NextWaypoint` takes the legs' cost as
  a port, the distance until a search from any point prices them (navsearch's, phase 3)."
  Phase 3 was then "done as revised" without navsearch factors, so the port's better pricer
  never arrived. `sv_model.lua:176` is `NextWaypoint`.
- Depends on: a search from an arbitrary point (the engine's searches start at the bot).

### A9. PR #14's API is not on `indev`
- Layer: nb2-lua + gmsv_nextbot2. Size M to merge. Specified (the PR body).
- Evidence: PR #14 (open, base `main`, `mergeable_state: dirty`, last updated 2026-12-07)
  adds `spec.parts/start/from/goal/to/refused` to both costs, `RouteBreak`, `Checked`,
  `RECHECKS`, `SetParts(parts, component)`, `Parted`, `info_annotator:SetParts`,
  `info_annotator:RemoveByName`. On `indev`: no `SetParts`, `RouteBreak`, `RECHECKS`,
  `Parted` or `spec.parts` anywhere (grep); `RemoveByName` exists only on the annotation set
  (`lua/includes/modules/nav_notes.lua:164`) and behind the `Remove` input
  (`lua/entities/info_annotator.lua:137`), not as an entity method.
- Depends on: a rebase onto `indev`; its own body says "Not checked live: a NextBot2 bot end
  to end, and a ladder or drop pair. Both need the win64 server."
- PR #22 adds an experiment only ("no product code"); no API.

### A10. Debug: inspect and trace operations
- Layer: nb2-lua (debug). Size M. Vague (two lines).
- Evidence: `docs/layout-and-debugger-plan.md:507-511` "Later, not in this plan: ... Inspect
  and trace operations: a bounded dump of any expression, and a recording of calls to a named
  function"; `:454` "Later, not in this plan: C-menu entries for Track, Watch".

---

## B. Needs the owner's decision

### B1. How far "the same interface on a player" goes: 99 `ENT` names have no `BOT` twin
- Layer: nb2-lua. Size L if all, S each. Vague: the intention is stated, the list is not.
- Evidence: top-level methods and fields, `lua/entities/base_nextbot2/**` (server and
  shared) against `lua/nextbots/base_nextbot_player.lua`: 142 `ENT`, 70 `BOT`, 43 shared.
  `docs/ARCHITECTURE.md:106` calls the bot player "`base_nextbot2`'s interface ... As
  `base_nextbot2` now has it".
- `ENT` only, grouped (entity plumbing such as `Type`, `Base`, `Spawnable`, `SetupNWProps`,
  `NetworkedField*`, `_Hull`, `_Timer`, `_Trace*` left out):
  - attention: `Attend`, `AttendTo`, `AttendAs`, `Refocus`, `Linger`, `GetAttentionStrategy`,
    `PerformLook`, `OnBodyAim`
  - vision and enemies: `Sight`, `CanSeeEntity`, `CanRecallEntity`, `GetEnemy`, `HasEnemy`,
    `PredictEntityMotion`, `CullByPVS`, `GetExposedArea(s)`, `GetStress`, `GetAmbientStress`,
    `ShouldWorry`, `IsDeaf`, `GetHearingCoefficient`, `OnSoundHeard`
  - relations: `JoinFaction`, `LeaveFaction`, `GetFactions`, `SetFactionRelationship`,
    `AddEntityRelationship`, `GetDisposition`, `SetNoTarget`
  - locomotion: `FaceTowards`, `HoldStill`, `Hop`, `PerformHop/Jump/Climb/Vault/SprintJump`,
    `CanClimb`, `ShouldClimb`, `IsClimbing`, `GetClimb`, `IsMoving`, `IsOnGround`,
    `HasArrivedAt`, `DistanceTo`, `PlanPath`, `Repath`, `GetPath`, `GetStepHeight`,
    `GetDeathDropHeight`, `GetBesideTops`, `IsBesideTop`, `OnFallImpact`
  - path cost: `GetPathGenerator`, `GetPathCostSpec`, `GetNativePathSpec`, `NativePathCost`,
    `GetAnnotations` (`BOT` has `GetPricedAnnotations` and `GetPathSpec`)
  - body: `SetCrouching`, `IsCrouching`, `CrouchHeight`, `SetScale`, `IsBodyShown`,
    `GetHoldType`, `GetHoldAct`, `GetJumpAct`, `GetJumpSequence`, `ShouldPlayJump`,
    `GetDefaultAnimation`, `DeathSequence`, melee (`CanMeleeLand`, `IsMeleeClear`,
    `GetMeleeRange`, `GetMeleeFacing`), speech (`SpeakConcept`, `GetSpeechCriteria`)
  - other: `Pace`, `DebugStep`, `IsAdopted`, `IsNextBot2`, `NeededComponents`,
    `NextBotFeatures`, `NextBotOverrideComponents`, `SetupCache`, `RefreshCache`
- `BOT` only (27): the user command (`SetUserCmd`, `ComposeUserCmd`, `StartCommand`,
  `OnUserCmd`, `RunCommand`, `ClientCommand`, `OnCommand`), actors (`Actor`, `ActorOf`,
  `ActorComponents`), `ComputePath`, `NewPath`, `PathClearance`, `GetPathSpec`,
  `GetBodyMeasures`, `UpdateMove`, `GetMove`, `StopMoving`, `GetLookTarget`, `IsIgnoring`,
  `GetResponder`, `VisionDefaults`, `OnSpawn`, `OnHurt`, `OnDied`, `OnStuck`, `ROOT`.
- Note the move intents sit on different objects: `me.loco:FollowPath (goal, how)` on an NPC
  (`sv_locomotion.lua:98`) and `BOT:FollowPath (me, goal, how)` on the input controller;
  `ENT:FollowPath (goal, tolerance)` is the older per-update call (`:592`). `GetMove` and
  `StopMoving` are `LocoMeta`'s on an NPC, the class's on a bot player.
- The decision: which of these a bot player is meant to answer. No doc lists them.

### B2. A bot player's vision and known entities
- Layer: nb2-lua. Size M. Vague.
- Evidence: an NPC has `self.vision` (the binary's `CLuaNextBotVision`) behind `GetEnemy`,
  `HasEnemy`, `CanSeeEntity`, `Sight`. `base_nextbot_player.lua:246` sets `state.vision = {}`
  and offers `VisionDefaults` and `IsIgnoring` only. `nextbot2.senses.sight.Vision (bot,
  opinion, sight)` exists for either body but the base class does not make one.
  `docs/reference/guides/ttt-bot.md:168` "ranks what it sees. This guide does not use it: its
  methods are not yet documented".

### B3. Who owns the head, and attention's event half
- Layer: gmsv_nextbot2 + nb2-lua. Size M. Decision named in the doc.
- Evidence: `docs/nextbot2-split-plan.md:388-394` "decide in writing which arbiter owns the
  head: `nb_attention` only feeding `nb_body::look`'s priorities, or replacing them"; then
  "Attention's event half, only once (2) settles who decides ... `IHearing` ... would make
  `nb_hearing` the same way, for what is Lua today (`nextbot2.body.noise`,
  `nextbot2.senses.HeardLookAt`)". Blocks A6.

### B4. A bot player's scripted moves: ladders, hops, vaults, sprint jumps
- Layer: gmsv_nextbot2 + nb2-lua. Size L. Vague.
- Evidence: `base_nextbot2` has `sv_ladder.lua`, `sv_jumps.lua`, `sv_leap.lua`, `ENT:Hop`,
  `ClimbLedges`/`SprintJumps`. `base_nextbot_player.lua` mentions a ladder only as
  `GetLinkCost`'s unused argument; `native/src/nb_player/` has two mentions of "ladder" in
  all. `docs/gmod-player-bot.md:66` stated the intention: "The repath guards, ladders and
  climbs of `base_nextbot2`'s `Loco` then work for both." jaycemod #4: "Untested: Ladders
  (`IN_FORWARD` on a ladder, nav mesh ladder links in the route cost)".
- Unverified: whether the engine's follower climbs a ladder for a driven player.

### B5. A NextSoldier bot player class
- Layer: ns-lua. Size L. Vague.
- Evidence: `lua/nextbots/` holds `base_nextbot_player.lua` and `nextbot_walker/` only. The
  soldier (`base_nextsoldier`: weapons, aim, gestures, response rules) is an NPC only; the
  one soldier bot player is WetSands' `ws_bot_soldier`, outside this repo.
  `docs/ARCHITECTURE.md:138-144` "What still drives bot players by hand" lists the AI war's
  bots and the ctfbot soldiers with "What adopting it takes". jaycemod #4 lists what bot
  soldiers lack (voice lines, poses, kits, TF2's route cost, fighting movement).
- The decision: whether the soldier-on-a-player belongs to this addon or stays the mode's.

### B6. Tactical monitor breadth
- Layer: gmsv_nextsoldier. Size L. Named, not specified.
- Evidence: `native/nextsoldier/src/nb_intention/monitor_nextsoldier_tactical.rs:1-5` "The
  rest of TF2's Update (the round's end, buff items, health and ammo, sentries, teleporters)
  waits on what it needs from the game." #2: "- [ ] Tactical monitor breadth: health, ammo,
  sentries, teleporters and buffs are not ported." `docs/ARCHITECTURE.md:1257-1258` adds "the
  typed `CKnownEntity` that the two remaining queries need".
- Depends on: jaycemod #7 (engineers: "Nothing of it is built yet") for sentries and
  teleporters; a host port for health and ammo.

### B7. Contextual queries beyond three
- Layer: gmsv_nextbot2 + nextbot2_api. Size M. Vague.
- Evidence: the vtable hooks are `ShouldHurry`, `ShouldRetreat`, `IsHindrance`
  (`native/api/src/memory/action_layout.rs:51-53`; 28 hooks in all). Lua's
  `nextbot2.behavior.QUERIES` also lists `ShouldAttack`, `ShouldPickUp`, `ThreatToKeep`
  (`lua/nextbot2/behavior.lua:22`), which only `engine.Query`'s Lua walk reaches. Valve's
  `SelectMoreDangerousThreat`, `SelectTargetPoint`, `IsPositionAllowed` appear nowhere in
  `native/`. #5: "`engine.Query` walks the Lua hooks, not the engine's query vtable".
  README:254 still says "only `ShouldHurry` and `ShouldRetreat` are wired" (stale by one:
  `IsHindrance`).

### B8. Installing a Rust component through the C interface
- Layer: nextbot2_api. Size M. One sentence.
- Evidence: #6 "Related gap, not a test: a Rust component can't be installed yet.
  `engine.Puppet` only takes a Lua table." (`Puppet` is `engine.Actor` on `indev`.)
  `native/api/src/engine/interface.rs:85-104`: `NextBot2Interface001` has `register_kind`,
  `keep_panic`, `push_config`, `action_from_top`, `call_with_me`, `call_with_config`,
  `intention_answer`, `intern`, `close`: action kinds only. Path pricers have their own
  interface. No entry registers a locomotion, body or vision.
- Adding one changes a versioned interface (`...001`).

### B9. Senses on the engine's `IVision`, and hearing into its known set
- Layer: gmsv_nextbot2 + nb2-lua. Size L. Partly overtaken.
- Evidence: #2 "- [ ] move `senses` onto `actor.vision` ... heard noises go in through
  `AddKnownEntity`"; `docs/ARCHITECTURE.md:1080` "`self.vision` does not yet feed its noises
  to the engine's set (`AddKnownEntity`)"; no Lua file calls `AddKnownEntity` (grep). Since
  the issue was written, `self.vision` became the binary's own `CLuaNextBotVision`
  (`native/src/nb_vision/known.rs`, `docs/lua-audit.md:39` "Retired. Ported"), a second
  known set beside the engine's `actor.vision`. Which of the two is the bot's vision is the
  decision; the issue's premise (Lua vision) no longer holds.

### B10. NextBot2 as its own addon; the monitors' home; NextLegs' spacing
- Layer: packaging, gmsv_nextsoldier. Size L / S / S. Named as open.
- Evidence: `docs/nextbot2-split-plan.md:227-230` "6. **Later: its own addon.**
  `addons/nextbot2` (a `moonexpr/nextbot2` repository)"; §7.3 "The monitors' home ... could
  live in a wartactics binary"; §7.4 "Whether `GroupPush` and `Separation` move to
  `gmsv_nextsoldier`".

### B11. Batteries on missions
- Layer: ns-lua. Size S to M. Stated as unsettled.
- Evidence: `docs/batteries.md:47-55` "A squad's muster is only `CLOSE` on gather orders. A
  mission order's own actions (an assault, an ambush, an occupation) ignore the mode, so
  until the mode answers `Mustering()` with a `Muster` order, a spent squad on a mission
  keeps going." `Order:Mustering` exists (`lua/nextsoldier/behavior/group_identity.lua:281`).
  The battery is off by default (`Enable(true)`), "work not yet proven live (the owner's
  call, 2026-11-19)" (`batteries.md:14`).

### B12. Route replay and float rounding
- Layer: foundation (outside this repo) / nb2-lua debug. Size S. A named decision.
- Evidence: `docs/layout-and-debugger-plan.md:830-835` "graph.pathfinder needs the engine's
  float rounding for long searches to replay. Open: a decision for the user."

---

## C. Blocked on engine or live-server work

### C1. Lag compensation for NPC soldiers
- Layer: gmsv_nextbot2. Size L. Named.
- Evidence: #2 "- [ ] Lag compensation for NPC soldiers (§7.3 #5), as sigsegv-mvm's
  `npc_nextbot_unlag` does. Check first whether it needs a non-virtual hook (a detour inside
  the module), the one item that might. Held for the live server (the owner's call)."
  `docs/ARCHITECTURE.md:1317`. No `lag`/`unlag` in `lua/` or `native/` (grep).
- Depends on: reverse engineering, possibly a detour (the binary "patches no engine code"
  today, `ARCHITECTURE.md:78`), a Windows `server.dll`, a live server with clients.

### C2. `OnSound` and `OnWeaponFired` reach no action from the engine
- Layer: gmsv_nextbot2. Size M. Explained in code.
- Evidence: `native/src/engine/binding.rs:862-869` "GMod's server never calls the manager's
  ... so no engine event of either reaches an action: hearing is the mode's own". The slots
  exist in the 28 hooks; only the `probe` feature's `engine.ProbeResponder` sends them
  (`:1641`). #5: "those slots aren't held to the binary at all".
- Depends on: a decision to fan them out ourselves, or leaving hearing to the host.

### C3. Events delivered without their Valve arguments
- Layer: gmsv_nextbot2. Size M each. Explained.
- Evidence: `docs/ARCHITECTURE.md:1009` "no damage info, path or nav area, whose layouts no
  check holds"; `binding.rs:869` "A Path is not told: its layout is held by no check, so the
  path is nil where Valve's hook takes one." So `OnInjured` has no `CTakeDamageInfo`,
  `OnMoveToSuccess/Failure` a nil path, `OnNavAreaChanged` no areas from the engine.
- Depends on: reverse engineering each layout on both engines.

### C4. Platforms the binary does not bind
- Layer: gmsv_nextbot2. Size L. Stated.
- Evidence: `native/src/engine/unbound.rs:13-15` "this build has no binding for the server
  it runs in"; 32-bit servers load unbound. Without a bound engine no bot player is made
  (`lua/nextbot2/player.lua:270-283`: refused when `engine.refused`, no `Insert`/`Drive`, no
  `ComputePath`, `DrivePathRefused` or `HullClearanceRefused`) and
  `Path.ComputeBudgeted` raises (`lua/nextbot2/extensions/path.lua:53`). There is no Lua
  fallback for a bot player: `docs/ARCHITECTURE.md:154` "No binary, no bot player".
- linux64: offsets "read from one build (27328237)" and the smoke run "on that build alone"
  (README Status); bot players' path following live on `ctf_2fort` only
  (`docs/reference/status.md:75`); `nextbot_cscanner` "has not run there" per README, though
  PR #22 reports one flying 5924 units on linux64 (a contradiction between README and the
  PR; not checked here).

### C5. Live checks that gate calling an API finished
- Layer: gmsv_nextbot2, gmsv_nextsoldier. Not new API; each needs a live server.
- #5: native `Act` hooks never seen to fire: `OnSight`/`OnLostSight`, `OnKilled`,
  `OnMoveToSuccess/Failure`, `OnStuck`/`OnUnStuck`, `OnPickUp`/`OnDrop`, `OnNavAreaChanged`,
  `OnSuspend`/`OnResume` on an act, `ShouldRetreat` on an act.
- #6: actors answering through hooks on a live bot player (`Approach`, `FaceTowards`,
  `AimHeadTowards*`, `GetFieldOfView`, `IsIgnored`, `Update`), nil entities, re-entrancy.
  README Status says a plain bot player's three components have since answered on linux64
  (the smoke run); the issue is still open. Not reconciled.
- #7: `TacticalMonitor`/`ScenarioMonitor` paths: retreat, `never_retreats`, starting over,
  `sides(me)`, interrupt reasons, a failing `make`, `engine.Event`'s marker.
- `docs/layout-and-debugger-plan.md:814-816` "Still owed: a ladder climb, the taunt, hard
  landing and leap cooldowns, the stool's left- and right-click, the FightBack alert".
- `docs/nextbot2-split-plan.md:222-226` phase 5, "A plain NextBot2, live" on `base` with no
  NextSoldier mounted: "This is the phase's acceptance."
- `docs/example-live-checks.md`: the TTT bot and haunted doll examples' own live checks.

### C6. Performance items with no public surface yet
- #2 open: per-area actor lists; threads; population by area ("Not committed").
  `docs/PERFORMANCE.md:309-324` "3.3 Not done": far walkers followed less often; the war's
  strategy cost; vision by area; population by area; threads. No code for per-area actor
  lists (grep). Each would add API only if exposed; none is specified as API.
- #1 (line of fire, PVS and dot-product pre-checks): `ENT:LineOfFire` on `indev` is one hull
  trace per shot (`lua/entities/base_nextsoldier/sv_weapons.lua:130-134`); the issue links
  lines of an older commit. Whether the O(N*M) loop it describes still exists was not found.

---

## D. Stale claims (the code on `indev` already meets or has overtaken them)

| Claim | Where | What `indev` has |
|---|---|---|
| "- [ ] A `PlayerLocomotion` in Rust behind a per-bot vtable swap ... then GMod's `PathFollower` drives bot players" | #2; `docs/gmod-player-bot.md:105-114` | The engine's follower drives bot players: `engine.Drive`'s `orders.path`, `engine.PathOutcome`, `engine.Body` (`native/src/nb_player/drive.rs`, `follow.rs`, `binding.rs:2254-2258`); `nextbot_walker/init.lua:1-6` "Nothing of the walk runs in Lua" |
| "the bot's locomotion is then Lua's alone ... GMod's `PathFollower` cannot drive it" | `docs/ARCHITECTURE.md:128-131` | As above |
| "No CLuaNextBotPlayer has run on a live server" | `docs/ARCHITECTURE.md:135` | README Status: "CLuaNextBotPlayers ... have fought an 8v8 war" on linux64 |
| `engine.ExperimentFollowPath`, `ExperimentFollowReport` | `docs/ARCHITECTURE.md:110` | In no source file (grep: the doc is the only hit) |
| "- [ ] Native path cost: a Lua call per expanded edge today" | #2; `ARCHITECTURE.md:1251-1253` | `engine.ComputePath` prices by a spec with no Lua per link; `nextbot2.locomotion.path_cost`; registered pricers (`CreatePathWalker`). Lua per link remains only for a class with its own `GetLinkCost` |
| "Bot players have no actor battery yet" | `docs/batteries.md:56` | `BOT.BatteryDefaults`, `GetBattery`, `IsExhausted`, `SpendBattery`, `RewardBattery` (`base_nextbot_player.lua:96, 252-277`) |
| "`engine.Adopt` and `base_nextbot2` ... not yet on a live server" | README:259 | #2's live checks record an adopted root on srcds under Wine |
| "only `ShouldHurry` and `ShouldRetreat` are wired" | README:254, `ARCHITECTURE.md:1010` | `IsHindrance` too (`action_layout.rs:53`) |
| "Vision ... Lua, every 0.2 s" | `ARCHITECTURE.md:1016, 1255` | Vision is the binary's `CLuaNextBotVision`; scan 0.2 to 1 s (#2, done items) |
| "Nothing is built yet" (annotations) | `docs/nav-annotations-plan.md` line 4 | Same file's status line: phases 1 to 3 done; `nav_notes`, `info_annotator`, `func_nav_prerequisite` exist |
| "- [ ] `actor.locomotion`, the surface GMod gives an NPC's `loco`" | #2 | Not built under that name (`actor_bind.rs` has no locomotion); overtaken by the `"locomotion"` actor kind and the kept move. Open only if the owner still wants the object (see B1) |
| "- [ ] `IBody` swapped onto `body/look.rs`" and "Only then retire `body/player_body.lua`'s key path" | #2 | The `"body"` actor answers `IBody` from Lua (`engine.Actor`); `player_body.lua` is still loaded and read by `base_nextbot_player.lua` and `base_nextsoldier`. Half overtaken; whether `look.rs` should answer `IBody` natively is undecided |
| Four `nextsoldier.locomotion.*` modules "removed by 2026-12-01" | jaycemod #25 | Removed on `indev` (`lua/nextsoldier/locomotion/` holds the `path_*` files only). The issue is about WetSands' side |
| `nextbot2.locomotion.path_delegate`, `nav_route`; `nextbot_walker` "over `nav_route` and `path_delegate`" | jaycemod `CLAUDE.md`'s nextbot2 index | Absent on `indev` (`lua/nextbot2/locomotion/`: `clearance`, `flight`, `move`, `retreat_search`, `straight_walk`); the walker is engine-driven. `api-reference`'s last commit: "the Lua follower's pages removed" |

## E. Side branches

- `input-controller`, `nextbot2-native-wip`, `api-reference`, `main`: 0 commits ahead of
  `indev`. Nothing only there.
- `body-attention` (2026-11-17), `clubrandom/popctrl` (2026-11-28): pre-rename histories.
  By exported name, what they have that `indev` lacks is renames (`ENT:Battery` →
  `GetBattery`, `NS*` prefixes), modules since moved to `nextbot2.*`, and modules removed on
  purpose (`route_walk`, `reach_memo`, `probe`, `route_record`, `nextsoldier.player`, the
  Lua chart and registry). Native names only there: `CreateNextSoldier`, `UpdateGroup`, the
  scenarios registry, `Violence`; each replaced or moved per #2's done list. No API found
  that exists only on a side branch. Checked by name, not by behaviour.

## F. Outside this repo, noted for scope

jaycemod #4 (bot soldiers: voice lines, cart, poses, kits, TF2 route cost, strafing), #7
(engineers: unbuilt), #8 (the split's phases 0 to 5 and four open questions, written before
the repos split), #14 (engine detours, native `CNavArea` state, blocked on symbols) are the
gamemode's or the tactics engine's. They touch this repo's API only through B5, B6 and C1.

## G. Reference coverage (for the docs half)

`.workbench/bin/reference_check.py` passes on `indev` ("the reference and the source
agree"): no covered page names an export the code lacks. Its stated blind spots
(`docs/reference/status.md:101-104`): `nextsoldier.engine`, the `nextbot2.engine` functions
registered outside its table, the binary's `path_cost`, port and object methods. One find
there: `nextsoldier.engine` also publishes `CreatePathWalkerRefused` and
`CreateSearchWalkerRefused` (`native/nextsoldier/src/engine/open.rs:49, 53`), which
`docs/reference/nextsoldier/engine.md:58` leaves as "not determined".
