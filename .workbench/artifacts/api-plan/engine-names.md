# The binary's engine names: a survey for B15

**Question.** Which names Lua can read on `nextbot2.engine` and `nextsoldier.engine` (and the
globals the binaries publish) hide what they do or clash with GMod's or NextBot's terms, and
what should each become? Decision B15 of `docs/api-authoring-plan.md` applies the renames
below without a decision name by name, so each stands on its own evidence.

**Method.** The names were read by script from the registrations, not by hand:
`reference_source.read_rust_table(native/src/engine/binding.rs, FUNCTIONS)` (binding.rs:2225),
`read_rust_registered` over every file `gmod13_open` (binding.rs:2675) calls that sets a name on
the table (`binding.rs` itself, its button loop at binding.rs:2713-2717, `actor_bind.rs`,
`path_compute_bind.rs`, `clearance_bind.rs`, `timers_bind.rs`, `debug/probe.rs`,
`actors_bind.rs`) and over `native/nextsoldier/src`. Return-table fields (Stack's frames,
a known entity's fields, `actor.body/vision/intention`) and `intern` (binding.rs:281, a reader
false positive) are left out. What each does is from its `///` doc and body. Callers are counted
by regex over every tracked or unignored file (`git ls-files -co --exclude-standard`, symlinks and
`.workbench/artifacts/` skipped) in `/home/user/{nextsoldier,sandcastle,wartactics,jaycemod}`:
`nextbot2.engine.X`, `nextsoldier.engine.X`, or an alias of the table (`engine`, `Engine`, `E`,
`native`, `saved`, with or without `()`) then `.X`/`:X`; `player.CreateNextBot2` for the global.
The count covers Lua, Rust tests (Lua in strings), docs and smoke files alike; a fake engine's
`X = function` in a test is not counted. Surveyed at nextsoldier `8ea49fa`.

**Criteria, in order.** Keep a name that mirrors the Source/NextBot SDK's (or GMod's) term for
the same thing. Rename a name that (a) hides what it does, (b) clashes with a GMod or NextBot
term meaning something else, (c) breaks a pattern its siblings follow (pairs decided together),
or (d) says "Player" for what is not a bot player, or the reverse. Never for taste; a new name
collides with no name on the table and none in the four repositories (checked by script: none
of the proposed names occurs anywhere but `StopDriving`, `team_train_watcher`'s own entity method `ENT:StopDriving`, and `SetupFlight`/`StopDriving` in B15 itself).

## Every name

Counts: ns = nextsoldier, sc = sandcastle, wt = wartactics, jm = jaycemod.

| Table | Name | Registered | What it does | ns | sc | wt | jm | All | Verdict | New name: criterion, evidence |
|---|---|---|---|---|---|---|---|---|---|---|
| `nextbot2.engine` | `Pace` | native/src/engine/binding.rs:1908 | Sets the bot player's main tree `paced`: the engine's own turn skips it (main_nextbotplayer.rs:95) and only `engine.Update` runs it from then on; one way, no undo | 11 | 0 | 0 | 4 | 15 | RENAME | `TakeOverUpdate`: (a) one word naming nothing: what it does is take the main tree's update away from the engine (binding.rs:1936-1938 sets `paced = true`; main_nextbotplayer.rs:95 skips a paced tree). The CLuaIntention handle's own `Pace` (actor_bind.rs:865) should follow |
| `nextbot2.engine` | `Update` | native/src/engine/binding.rs:1915 | Runs a paced bot's main tree now, as the engine's update would | 9 | 0 | 0 | 8 | 17 | KEEP | SDK term: INextBot/Behavior `Update` |
| `nextbot2.engine` | `InsertGroup` | native/src/engine/binding.rs:1931 | Gives the bot its legs, a second tree run after its main one | 20 | 0 | 0 | 8 | 28 | KEEP | named as already decided (task) and the family below follows it |
| `nextbot2.engine` | `EndGroup` | native/src/engine/binding.rs:1976 | Ends the legs tree while the bot is whole | 6 | 3 | 0 | 5 | 14 | KEEP | pairs with InsertGroup, as End with Insert |
| `nextbot2.engine` | `GroupStack` | native/src/engine/binding.rs:2054 | The actions of the legs tree, outermost first | 10 | 1 | 0 | 9 | 20 | KEEP | pairs with Stack |
| `nextbot2.engine` | `GroupPush` | native/src/engine/binding.rs:1999 | Which way the bot's group pushes it, a vector up to 1 long | 4 | 3 | 0 | 0 | 7 | KEEP | Group family, says what it returns |
| `nextbot2.engine` | `GroupSpacing` | native/src/engine/binding.rs:2015 | How near a teammate pushes | 2 | 0 | 0 | 7 | 9 | KEEP | Group family |
| `nextbot2.engine` | `Separation` | native/src/engine/binding.rs:2031 | What GroupPush holds, computed for a point among points by whoever runs no tree of the engine's | 3 | 0 | 0 | 2 | 5 | KEEP | names the steering behaviour it computes (Reynolds' separation); clear, no clash |
| `nextbot2.engine` | `Look` | native/src/engine/binding.rs:2150 | Hands the bot's head to Rust from now on, configured once by a table (settle, rates, sources); Lua is asked nothing after | 18 | 2 | 0 | 4 | 24 | RENAME | `SetupLook`: (a) reads as a command to look somewhere; it is a one-time handover and configuration (binding.rs:2150 doc: "from now its head is Rust's. Lua configures it here, once"), the same shape as SetupNextBot2. LookWatch/LookClock/LookLines keep their Look prefix |
| `nextbot2.engine` | `LookWatch` | native/src/engine/binding.rs:2196 | Whether the head logs for the LOOK_AT debug layer | 2 | 1 | 0 | 0 | 3 | KEEP | Look family; says what it toggles |
| `nextbot2.engine` | `LookClock` | native/src/engine/binding.rs:2203 | The head's own clock | 2 | 0 | 0 | 0 | 2 | KEEP | Look family |
| `nextbot2.engine` | `LookLines` | native/src/engine/binding.rs:2210 | The LOOK_AT layer's lines | 2 | 1 | 0 | 2 | 5 | KEEP | Look family |
| `nextbot2.engine` | `Insert` | native/src/engine/binding.rs:1387 | Runs an action from the next update: under the root on a NextBot, as the root on a bot player | 24 | 2 | 0 | 10 | 36 | KEEP | plain verb for what it does; InsertGroup's base |
| `nextbot2.engine` | `Adopt` | native/src/engine/binding.rs:1463 | Puts an action of ours at the root of a CLuaNextBot's Behavior in place of CLuaBehaviour | 18 | 0 | 0 | 0 | 18 | RENAME | `SetupNextBot2`: decided by B15 (docs/api-authoring-plan.md:35) |
| `nextbot2.engine` | `Adopted` | native/src/engine/binding.rs:1507 | Whether the CLuaNextBot's root is still one put there by Adopt | 5 | 0 | 0 | 0 | 5 | RENAME | `IsNextBot2`: decided by B15 (docs/api-authoring-plan.md:35) |
| `nextbot2.engine` | `Command` | native/src/engine/binding.rs:1629 | Runs the engine's own OnCommandString on the bot, as `nb_command` | 5 | 0 | 0 | 3 | 8 | KEEP | SDK: INextBotEventResponder::OnCommandString / nb_command |
| `nextbot2.engine` | `Event` | native/src/engine/binding.rs:1701 | Sends a named event to each running action with that hook | 26 | 2 | 0 | 4 | 32 | KEEP | SDK term (INextBotEventResponder) |
| `nextbot2.engine` | `End` | native/src/engine/binding.rs:1783 | Runs the bot's actions' OnEnd now, while the bot is whole | 21 | 2 | 0 | 11 | 34 | KEEP | SDK OnEnd; pairs with EndGroup |
| `nextbot2.engine` | `Query` | native/src/engine/binding.rs:1894 | Asks a query of the actions, innermost first | 10 | 0 | 0 | 3 | 13 | KEEP | SDK term (IContextualQuery) |
| `nextbot2.engine` | `Stack` | native/src/engine/binding.rs:1557 | The actions the engine holds for the bot, outermost first, as frames | 25 | 1 | 0 | 13 | 39 | KEEP | named in the task's keep list; GroupStack pairs |
| `nextbot2.engine` | `ShouldHurry` | native/src/engine/binding.rs:1570 | The engine Behavior's own ShouldHurry answer | 4 | 0 | 0 | 3 | 7 | KEEP | SDK: IContextualQuery::ShouldHurry |
| `nextbot2.engine` | `Live` | native/src/engine/binding.rs:1623 | How many Lua-backed actions the engine holds (a count) | 3 | 0 | 0 | 3 | 6 | RENAME | `CountActions`: (a) one word naming nothing: it returns `binding().live.len()` (binding.rs:1623-1626), a count of actions; "Live" reads as a state or a switch |
| `nextbot2.engine` | `Panics` | native/src/engine/binding.rs:1610 | Takes the hook panics caught since last asked, oldest first, and how many were dropped; the list is emptied (`take_panics`) | 18 | 0 | 0 | 0 | 18 | RENAME | `TakePanics`: (a) the name hides that reading drains it: binding.rs:1612 calls `crate::memory::hook::take_panics()`, so a second reader (a probe, a test) steals what the first would have seen |
| `nextbot2.engine` | `Defaults` | native/src/engine/binding.rs:1599 | Stores the table of default hooks every action inherits, so the engine answers those as undefined with no call into Lua | 8 | 0 | 0 | 0 | 8 | RENAME | `SetDefaultHooks`: (a) one word naming nothing: it sets the registry's DEFAULTS to a table of hooks (binding.rs:1596-1606); its own doc names them "the hooks every action inherits" |
| `nextbot2.engine` | `Observe` | native/src/engine/binding.rs:583 | Sets (or with nil clears) one function told each action's start, end, suspension and resumption | 27 | 0 | 0 | 0 | 27 | RENAME | `SetActionObserver`: (a) a bare verb: it replaces a single registry slot, OBSERVER (binding.rs:583-590), and observes actions' lifecycle, neither of which the name says |
| `nextbot2.engine` | `Actor` | native/src/nb_player/actors_bind.rs:840 | Makes a bot player's component of a kind (locomotion, body, vision) answer from a Lua table's methods | 29 | 0 | 0 | 5 | 34 | RENAME | `OverrideComponent`: (b) clashes with NextBot's actor, the bot itself (`Action<Actor>`, `GetActor()`), which this table also uses in that sense: `engine.Components(actor[, sees])` (actor_bind.rs:884) takes the bot as `actor`. (c) pairs with Unactor/Actors. Lua's own `nextbot2.player.actors`, `BOT:Actor`/`ActorOf` use the same word and are outside this table |
| `nextbot2.engine` | `Unactor` | native/src/nb_player/actors_bind.rs:1069 | Takes the Lua table away from a bot player's component: it answers for itself again | 6 | 0 | 0 | 0 | 6 | RENAME | `RestoreComponent`: (c) a non-word breaking the pair; decided with Actor (actors_bind.rs:1069) |
| `nextbot2.engine` | `NextBotVision` | native/src/engine/nextbot_bind.rs:410 | Makes a CLuaNextBot's IVision CLuaNextBotVision (or gives a NextSoldier bot player the same sight) and returns its handle | 17 | 0 | 0 | 7 | 24 | KEEP | mirrors the engine class CLuaNextBotVision (nextbot_bind.rs:1022) and already agrees with B13's "vision" |
| `nextbot2.engine` | `NextBotBody` | native/src/engine/nextbot_bind.rs:506 | Makes a CLuaNextBot's IBody CLuaNextBotBody and returns its handle | 12 | 0 | 0 | 0 | 12 | KEEP | mirrors CLuaNextBotBody (nextbot_bind.rs:1111) |
| `nextbot2.engine` | `AdoptFlight` | native/src/engine/nextbot_bind.rs:548 | Makes a bot's ILocomotion CLuaNextBotFlight, a physics flyer's, and returns its handle | 15 | 0 | 0 | 4 | 19 | RENAME | `SetupFlight`: (c) it must agree with `SetupNextBot2`, the name its sibling `Adopt` takes, so the pair stays a pair (Setup*); B15 (docs/api-authoring-plan.md:35) now names it so. An earlier draft proposed `NextBotFlight` after NextBotVision/NextBotBody, which breaks the pairing with Adopt the criterion asks for; `NextBotFlight` also already names the Rust struct of the handle (flight_bind.rs:159), so a second meaning of it on the Lua table is avoided |
| `nextbot2.engine` | `NodeRoutes` | native/src/engine/flight_bind.rs:455 | A body's routes over a decoded HL2 node graph through a medium, by its hull | 6 | 0 | 0 | 2 | 8 | KEEP | says what it returns; HL2's node graph term |
| `nextbot2.engine` | `SetFactions` | native/src/engine/nextbot_bind.rs:997 | Sets the factions an entity is in, as every vision reads them | 8 | 0 | 0 | 3 | 11 | KEEP | Set + noun, clear |
| `nextbot2.engine` | `SetCullByPVS` | native/src/engine/nextbot_bind.rs:395 | Whether every bot's looks may skip tracing what the PVS leaves out | 9 | 0 | 0 | 1 | 10 | KEEP | Set + noun; PVS is Source's term |
| `nextbot2.engine` | `SightKeep` | native/src/engine/nextbot_bind.rs:469 | Adds or updates an entity as a body every bot's vision may look at, with its eyes, centre and team | 12 | 0 | 0 | 2 | 14 | RENAME | `SetVisibleBody`: (c) noun-verb where the table's setters are verb-first (SetFactions, SetCullByPVS), and B13 moves "sight" to "vision"; its doc: "`entity` is a body every bot's vision may look at... kept, or brought up to date" (nextbot_bind.rs:469) |
| `nextbot2.engine` | `SightLeave` | native/src/engine/nextbot_bind.rs:491 | Removes an entity from the bodies every bot's vision may look at | 5 | 0 | 0 | 0 | 5 | RENAME | `RemoveVisibleBody`: (c) decided with SightKeep (nextbot_bind.rs:491) |
| `nextbot2.engine` | `TraceLine` | native/src/engine/nextbot_bind.rs:593 | The engine's own trace of a line for what stops a bullet, as a bot's sight makes it | 12 | 0 | 0 | 3 | 15 | KEEP | same meaning as GMod's util.TraceLine, which the smoke run holds it to (nextbot_bind.rs:593 doc); the signature differs (positional, not a trace table) |
| `nextbot2.engine` | `InPVS` | native/src/engine/nextbot_bind.rs:616 | Whether a point is in the PVS of another | 7 | 0 | 0 | 0 | 7 | KEEP | Source term |
| `nextbot2.engine` | `Actors` | native/src/nb_player/actors_bind.rs:1080 | What each component with a Lua table answers from Lua, by kind | 7 | 0 | 0 | 0 | 7 | RENAME | `OverriddenComponents`: (c) decided with Actor/Unactor |
| `nextbot2.engine` | `Drive` | native/src/nb_player/drive_bind.rs:234 | Has a bot player drive itself every tick by orders (target, speed, look, path...) until the next | 17 | 7 | 0 | 31 | 55 | KEEP | see "could not judge": GMod's `drive` library |
| `nextbot2.engine` | `Undrive` | native/src/nb_player/drive_bind.rs:347 | Stops driving a bot player: its keys its own, its locomotion plain; whether it was driven | 7 | 0 | 0 | 3 | 10 | RENAME | `StopDriving`: (c) a non-word; criterion 1 prefers an existing GMod term to an invented one, and GMod's word for ending a drive is StopDriving (`drive.PlayerStopDriving`, the library cited under `Drive` below); B15 (docs/api-authoring-plan.md:35) names it so. An earlier draft proposed `EndDrive`, an invention. Collision check: `StopDriving` is on neither engine table; elsewhere only `ENT:StopDriving (ply)` of `team_train_watcher` (sandcastle team_train_watcher/init.lua:560, called in jaycemod tests/features_payload_hand_test.lua:248,304), an entity method, not a table function |
| `nextbot2.engine` | `Body` | native/src/nb_player/drive_bind.rs:332 | Sets the legs and hull measures a bot player's locomotion and body answer the engine with | 9 | 4 | 0 | 8 | 21 | RENAME | `SetBodyMeasures`: (a) one word naming nothing, and (c) beside NextBotBody, which installs a different thing (an IBody on a CLuaNextBot); it sets what Lua's `BOT:GetBodyMeasures(me)` returns (base_nextbot_player.lua:802, drive_bind.rs:332) |
| `nextbot2.engine` | `DriveReport` | native/src/nb_player/drive_bind.rs:365 | A driven bot player's follower report: following, updates, counts | 5 | 0 | 0 | 7 | 12 | KEEP | Drive family |
| `nextbot2.engine` | `PathOutcome` | native/src/nb_player/drive_bind.rs:399 | How the path a bot player's orders name ended: arrived, failed, or nil | 8 | 2 | 0 | 4 | 14 | KEEP | says what it returns |
| `nextbot2.engine` | `SetButtonScale` | native/src/engine/binding.rs:1882 | How far a bot player's move buttons push it, for the next 0.01 s | 4 | 0 | 0 | 0 | 4 | KEEP | SDK: INextBotPlayerInput::SetButtonScale |
| `nextbot2.engine` | `ProbeResponder` | native/src/engine/binding.rs:1660 | (probe feature) Sends an event through the bot's responder slot | 5 | 0 | 0 | 0 | 5 | KEEP | Probe family, debug build only |
| `nextbot2.engine` | `ProbeQuery` | native/src/engine/binding.rs:2304 | (probe feature) Asks the bot's intention a query by name (`ShouldPickUp`, `ShouldAttack`...) about a subject, through its responder's slot, and returns the answer (actor_bind.rs:241-254, `probe_query`) | 9 | 0 | 0 | 0 | 9 | KEEP | Probe family, debug build only; NextBot's "Query" (IContextualQuery) for the same thing. 9 callers: 8 in .workbench/bin/srcds_smoke/query_smoke.lua, 1 in actor_bind.rs:241's doc |
| `nextbot2.engine` | `ProbeComponent` | native/src/engine/components_bind.rs:134 | (probe feature) Installs a probe component on a bot player | 10 | 0 | 0 | 0 | 10 | KEEP | Probe family |
| `nextbot2.engine` | `ProbeComponentTally` | native/src/engine/components_bind.rs:161 | (probe feature) The probes' update and release counts | 6 | 0 | 0 | 0 | 6 | KEEP | Probe family |
| `nextbot2.engine` | `ProbeComponentsRelease` | native/src/engine/components_bind.rs:178 | (probe feature) Releases every probe installed | 5 | 0 | 0 | 0 | 5 | KEEP | Probe family |
| `nextbot2.engine` | `DrivePathRefused` | native/src/engine/binding.rs:2709 | Field: why Drive takes no orders.path in this build | 5 | 2 | 0 | 7 | 14 | KEEP | `<Function>Refused` pattern |
| `nextbot2.engine` | `PressFireButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Fire button | 4 | 0 | 0 | 1 | 5 | KEEP | SDK: INextBotPlayerInput::PressFireButton |
| `nextbot2.engine` | `ReleaseFireButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Fire button | 3 | 0 | 0 | 0 | 3 | KEEP | SDK: INextBotPlayerInput::ReleaseFireButton |
| `nextbot2.engine` | `PressAltFireButton` | native/src/engine/binding.rs:2715 | Holds a bot player's AltFire button | 1 | 0 | 0 | 0 | 1 | KEEP | SDK: INextBotPlayerInput::PressAltFireButton |
| `nextbot2.engine` | `ReleaseAltFireButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's AltFire button | 1 | 0 | 0 | 0 | 1 | KEEP | SDK: INextBotPlayerInput::ReleaseAltFireButton |
| `nextbot2.engine` | `PressMeleeButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Melee button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressMeleeButton |
| `nextbot2.engine` | `ReleaseMeleeButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Melee button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseMeleeButton |
| `nextbot2.engine` | `PressUseButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Use button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressUseButton |
| `nextbot2.engine` | `ReleaseUseButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Use button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseUseButton |
| `nextbot2.engine` | `PressReloadButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Reload button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressReloadButton |
| `nextbot2.engine` | `ReleaseReloadButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Reload button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseReloadButton |
| `nextbot2.engine` | `PressForwardButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Forward button | 1 | 0 | 0 | 0 | 1 | KEEP | SDK: INextBotPlayerInput::PressForwardButton |
| `nextbot2.engine` | `ReleaseForwardButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Forward button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseForwardButton |
| `nextbot2.engine` | `PressBackwardButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Backward button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressBackwardButton |
| `nextbot2.engine` | `ReleaseBackwardButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Backward button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseBackwardButton |
| `nextbot2.engine` | `PressLeftButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Left button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressLeftButton |
| `nextbot2.engine` | `ReleaseLeftButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Left button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseLeftButton |
| `nextbot2.engine` | `PressRightButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Right button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressRightButton |
| `nextbot2.engine` | `ReleaseRightButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Right button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseRightButton |
| `nextbot2.engine` | `PressJumpButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Jump button | 1 | 0 | 0 | 0 | 1 | KEEP | SDK: INextBotPlayerInput::PressJumpButton |
| `nextbot2.engine` | `ReleaseJumpButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Jump button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseJumpButton |
| `nextbot2.engine` | `PressCrouchButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Crouch button | 1 | 0 | 0 | 0 | 1 | KEEP | SDK: INextBotPlayerInput::PressCrouchButton |
| `nextbot2.engine` | `ReleaseCrouchButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Crouch button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseCrouchButton |
| `nextbot2.engine` | `PressWalkButton` | native/src/engine/binding.rs:2715 | Holds a bot player's Walk button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::PressWalkButton |
| `nextbot2.engine` | `ReleaseWalkButton` | native/src/engine/binding.rs:2716 | Lets go a bot player's Walk button | 0 | 0 | 0 | 0 | 0 | KEEP | SDK: INextBotPlayerInput::ReleaseWalkButton |
| `nextbot2.engine` | `refused` | native/src/engine/binding.rs:2721 | Field: why the table did not bind (both nextbot2.engine and nextsoldier.engine) | 26 | 2 | 0 | 12 | 40 | KEEP | the tables' shared convention; count is both tables together |
| `nextbot2.engine` | `Components` | native/src/engine/actor_bind.rs:884 | Sets body, vision and intention handles (CLuaBody, CLuaVision, CLuaIntention) on a CLuaNextBot or NextSoldier entity | 15 | 0 | 0 | 4 | 19 | KEEP | names what it attaches; uses "actor" in NextBot's sense |
| `nextbot2.engine` | `componentsRefused` | native/src/engine/actor_bind.rs:903 | Field: why Components is absent | 3 | 0 | 0 | 2 | 5 | RENAME | `ComponentsRefused`: (c) lower camel where every sibling is `<Function>Refused` |
| `nextbot2.engine` | `ComputePath` | native/src/nb_locomotion/path_compute_bind.rs:930 | Computes a path in the engine's own search, priced by a spec | 58 | 2 | 0 | 41 | 101 | KEEP | SDK: Path::Compute |
| `nextbot2.engine` | `ComputePathRefused` | native/src/nb_locomotion/path_compute_bind.rs:1156 | Field: why ComputePath is absent | 7 | 0 | 0 | 0 | 7 | KEEP |  |
| `nextbot2.engine` | `Travel` | native/src/nb_locomotion/path_compute_bind.rs:1033 | A walk over the mesh from an area, laying no path, answering a goal's cost, the nearest area or the areas in range | 7 | 0 | 0 | 2 | 9 | KEEP | its Lua face is nextbot2.world.travel; TF2's travel-distance sense |
| `nextbot2.engine` | `TravelRefused` | native/src/nb_locomotion/path_compute_bind.rs:1165 | Field: why Travel is absent | 2 | 0 | 0 | 0 | 2 | KEEP |  |
| `nextbot2.engine` | `HullClearanceRefused` | native/src/nb_locomotion/clearance_bind.rs:367 | Field: why the clearance functions are absent | 7 | 0 | 0 | 2 | 9 | KEEP |  |
| `nextbot2.engine` | `HullClearance` | native/src/nb_locomotion/clearance_bind.rs:256 | A clearance handle for a hull, measured in the binary | 12 | 0 | 0 | 4 | 16 | KEEP |  |
| `nextbot2.engine` | `ReadNavAreas` | native/src/nb_locomotion/clearance_bind.rs:189 | Reads the mesh's areas into the clearances' state | 4 | 0 | 0 | 2 | 6 | KEEP | says what it does |
| `nextbot2.engine` | `MeasureClearances` | native/src/nb_locomotion/clearance_bind.rs:334 | Measures clearances for a time budget; how many left and whether outdated | 5 | 0 | 0 | 2 | 7 | KEEP |  |
| `nextbot2.engine` | `ForgetClearances` | native/src/nb_locomotion/clearance_bind.rs:354 | Drops every clearance verdict | 4 | 0 | 0 | 2 | 6 | KEEP |  |
| `nextbot2.engine` | `PathTimers` | native/src/debug/timers_bind.rs:39 | The path timers' readings, taken and so emptied (`TIMERS.take()`, timers_bind.rs:24; its `//!` doc: "begun afresh"); a boolean turns counting on or off | 3 | 0 | 0 | 12 | 15 | RENAME | `TakePathTimers`: (a) the name hides that reading drains it, the same evidence that renames `Panics` to `TakePanics` (binding.rs:1612 `take_panics`); a second reader steals the first's readings. No name `TakePathTimers` exists in the four repositories |
| `nextbot2.engine` | `EventProbe` | native/src/debug/probe.rs:32 | (probe feature) A native action kind that answers each hook as the engine's own | 3 | 0 | 0 | 0 | 3 | KEEP | a kind's constructor named by its NAME (probe.rs:32), like TacticalMonitor |
| `nextbot2.engine` | `actor_refused` | native/src/nb_player/actors_bind.rs:1127 | Field: by kind, why this binary has no Lua override for a component | 6 | 0 | 0 | 0 | 6 | RENAME | `OverrideComponentRefused`: (c) snake_case where every sibling refusal is `<Function>Refused` (DrivePathRefused, ComputePathRefused, TravelRefused, HullClearanceRefused), and it follows Actor's rename |
| `nextsoldier.engine` | `refused` | native/nextsoldier/src/engine/open.rs:45 | Field: why the table did not bind (both nextbot2.engine and nextsoldier.engine) | 26 | 2 | 0 | 12 | 40 | KEEP | the tables' shared convention; count is both tables together |
| `nextsoldier.engine` | `CreatePathWalkerRefused` | native/nextsoldier/src/engine/open.rs:49 | Field: why CreatePathWalker is absent | 1 | 0 | 0 | 1 | 2 | KEEP |  |
| `nextsoldier.engine` | `CreateSearchWalkerRefused` | native/nextsoldier/src/engine/open.rs:53 | Field: why CreateSearchWalker is absent | 0 | 0 | 0 | 1 | 1 | KEEP |  |
| `nextsoldier.engine` | `CreateSearchWalker` | native/nextsoldier/src/engine/path_walker_bind.rs:87 | Registers a strategy's walker with foundation's pricers; its handle | 6 | 0 | 0 | 8 | 14 | KEEP |  |
| `nextsoldier.engine` | `CreatePathWalker` | native/nextsoldier/src/engine/path_walker_bind.rs:109 | Registers a strategy's walker with NextBot2's path pricers; its handle | 8 | 0 | 0 | 10 | 18 | KEEP |  |
| `nextsoldier.engine` | `NextLegs` | native/nextsoldier/src/nb_intention/main_nextlegs.rs:22 | Constructor of the native NextLegs kind | 5 | 0 | 0 | 3 | 8 | KEEP | kind's NAME (main_nextlegs.rs:22) |
| `nextsoldier.engine` | `ScenarioMonitor` | native/nextsoldier/src/nb_intention/monitor_nextsoldier_scenario.rs:135 | Constructor of the native scenario monitor kind | 2 | 0 | 0 | 1 | 3 | KEEP | kind's NAME |
| `nextsoldier.engine` | `TacticalMonitor` | native/nextsoldier/src/nb_intention/monitor_nextsoldier_tactical.rs:106 | Constructor of the native tactical monitor kind | 3 | 1 | 0 | 2 | 6 | KEEP | kind's NAME |
| `player` | `CreateNextBot2` | native/src/engine/binding.rs:2728 | Global player.CreateNextBot2: makes a bot player (CLuaNextBotPlayer) | 27 | 0 | 0 | 11 | 38 | KEEP | criterion 1: it mirrors GMod's `player.CreateNextBot` (which makes a bot player) on the same library, the name a GMod reader looks for, and it sits on `player`, so it does say "player" for a bot player: (d) is met. Cost, stated: after B15 "NextBot2" also names the CLuaNextBot (`SetupNextBot2`, `IsNextBot2`), so `engine.IsNextBot2 (ply)` is false for what `player.CreateNextBot2` made; `engine.CreateBotPlayer` (its alias) is the unambiguous spelling to use in docs |
| `nextbot2.engine` | `CreateBotPlayer` | lua/nextbot2/sh_init.lua:28 | Lua alias of player.CreateNextBot2 set by lua/nextbot2/sh_init.lua:28, not by the binary | 22 | 3 | 0 | 7 | 32 | KEEP | out of the binary's scope; "Player" correct (d) |

## The renames alone

"Callers" is the count above, table-qualified; "word" counts every whole-word occurrence of the
old name in the four repositories (fakes, prose and unrelated uses included), an upper bound for
a rename's sweep: large for common words (`Body`, `Look`, `Actor`), where the sweep must go by the
qualified pattern.

| Old | New | Criterion | Callers | Word |
|---|---|---|---|---|
| `nextbot2.engine.Pace` | `TakeOverUpdate` | (a) | 15 | 93 |
| `nextbot2.engine.Look` | `SetupLook` | (a) | 24 | 181 |
| `nextbot2.engine.Adopt` | `SetupNextBot2` | decided | 18 | 56 |
| `nextbot2.engine.Adopted` | `IsNextBot2` | decided | 5 | 22 |
| `nextbot2.engine.Live` | `CountActions` | (a) | 6 | 111 |
| `nextbot2.engine.Panics` | `TakePanics` | (a) | 18 | 20 |
| `nextbot2.engine.Defaults` | `SetDefaultHooks` | (a) | 8 | 28 |
| `nextbot2.engine.Observe` | `SetActionObserver` | (a) | 27 | 59 |
| `nextbot2.engine.Actor` | `OverrideComponent` | (b) | 34 | 689 |
| `nextbot2.engine.Unactor` | `RestoreComponent` | (c) | 6 | 12 |
| `nextbot2.engine.AdoptFlight` | `SetupFlight` | (c), B15 | 19 | 23 |
| `nextbot2.engine.SightKeep` | `SetVisibleBody` | (c) | 14 | 16 |
| `nextbot2.engine.SightLeave` | `RemoveVisibleBody` | (c) | 5 | 7 |
| `nextbot2.engine.Actors` | `OverriddenComponents` | (c) | 7 | 36 |
| `nextbot2.engine.Undrive` | `StopDriving` | (c), 1, B15 | 10 | 28 |
| `nextbot2.engine.PathTimers` | `TakePathTimers` | (a) | 15 | 18 |
| `nextbot2.engine.Body` | `SetBodyMeasures` | (a) | 21 | 383 |
| `nextbot2.engine.componentsRefused` | `ComponentsRefused` | (c) | 5 | 7 |
| `nextbot2.engine.actor_refused` | `OverrideComponentRefused` | (c) | 6 | 11 |
| | | **Total** | **263** | |

Follow-ups the renames imply outside this table (for the architect, not decided here):

- `Pace`: the CLuaIntention handle has its own `Pace` method (actor_bind.rs:865) and
  `lua/nextbot2/behavior/action.lua:268` reads `self.paced`; both name the same switch.
- `Actor`/`Unactor`/`Actors`: Lua's `nextbot2.player.actors`, `BOT:Actor (me, kind)` and
  `BOT:ActorOf (me, kind)` use "actor" for the same Lua table; the engine's rename leaves them
  saying it until they follow.
- `SightKeep`/`SightLeave`: their only Lua caller is `lua/nextbot2/senses/sight.lua`, which B13
  (R-01) moves to `nextbot2.vision`; doing both in one change touches the file once.

## Could not judge

- **`engine.Drive`** is no longer open: B15 (docs/api-authoring-plan.md:35) keeps it, with `DriveReport` and `DrivePathRefused`, and renames `Undrive` to `StopDriving`, GMod's own word (`drive.PlayerStopDriving`). The cost noted earlier stands: GMod's `drive` library has a player drive another entity, here orders drive a bot player.
- **`player.CreateNextBot2`** now has a verdict (KEEP, criterion 1, cost stated in its row); it is no longer left to the PROMPTER.
- **`engine.TraceLine`** is kept (same meaning as `util.TraceLine`, which the smoke run holds it
  to), but its arguments are positional where GMod's take a table; a reader may call it GMod's way.
  Recorded as a cost, not a rename.
- **`refused`** counts are both tables together: the regex cannot tell `nextbot2.engine.refused`
  from `nextsoldier.engine.refused` through a local alias.
- Button functions with 0 callers are kept on the SDK's names; their counts are by the pattern
  only, and the loop registering them (binding.rs:2713-2717) names none literally.

## Settled after the review

The survey's last review found one blocking point and one should-fix point, and the orchestrator settled
them as follows. Where this section and a row above disagree, this section holds. R-03 applies the
renames above with these changes.

| Name | Becomes | Why |
|---|---|---|
| `NextBotVision` | `SetupVision` | It is one of three installers of the same shape: each replaces one component of a CLuaNextBot (IVision, IBody, ILocomotion) with the binary's own and returns its handle (`nextbot_bind.rs` 410, 506, 548). The three are decided together with `SetupFlight` and `SetupNextBot2`. `CLuaNextBotVision` is the binary's own metatable name, not an SDK term, so criterion 1 does not keep it. It also agrees with B13's `vision`. |
| `NextBotBody` | `SetupBody` | The same family. |
| `Pace` | `SetManualUpdate` | It makes the main tree skip the engine's own turn and run only when `engine.Update` says, one way (`binding.rs` 1933). `TakeOverUpdate` would give `Take` a second meaning on a table where `TakePanics` and `TakePathTimers` mean "drain on read". `SetManualUpdate` joins the `Set` family (`SetDefaultHooks`, `SetActionObserver`). The intention handle's own `Pace` (`actor_bind.rs` 865) takes the same name. |
| `Live` | `GetActionCount` | The PROMPTER's name. It takes no bot and returns how many Lua-backed actions the engine holds across all bots (`binding.rs` 1651); its reference page says the count is the whole engine's. |
| `SightKeep` | `AddVisibleBody` | It adds an entity, or brings one already added up to date. `SetVisibleBody` could be read as setting a body's visibility. |
| `SightLeave` | `RemoveVisibleBody` | Unchanged, and now an even pair with `AddVisibleBody`. |
| `Panics` | `DrainPanicPool` | The PROMPTER's name. These are program faults, the Rust panics the binary caught in the hooks it runs for Lua, kept in a pool and emptied on read (`binding.rs` 1635). They are not the AI's panic, NextLegs' `MODE.PANIC` (`group_identity.lua` 29). The reference page says which panic it means. |
| `PathTimers` | `FreePathClocks` | The PROMPTER's name. It returns the path searches' timings and empties them on read (`timers_bind.rs` 24). Its reference page says that the call returns the readings it frees. |

The B15 decisions of the PROMPTER are `SetupNextBot2`, `IsNextBot2`, `SetupFlight`, `StopDriving`, `DrainPanicPool`, `FreePathClocks`, `GetActionCount` and `SetDefaultHooks`.
