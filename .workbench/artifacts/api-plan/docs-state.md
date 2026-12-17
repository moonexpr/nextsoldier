# The state of the API reference against the source

Evidence for two questions: what it takes to write the rest of `docs/reference`, and what one
source of truth between the source and the hand-written pages would have to cover. Measured on
`indev` at b205916 (2026-12-17) by the scripts in `.workbench/experiments/api-docs-drift/`
(`drift.py`, `detail.py`, `survey.py`; their README says how each counts and where it over-counts).
No recommendation is made here. What was judged by reading, not counted, is marked **read**; what
could not be checked is marked **unverified**.

## 0. The numbers in one table

| | |
|---|---|
| Entries `reference_check.py` holds to the source | 1,152: 686 in `module` sections, 399 in `methods`, 45 `rust`, 22 `console` |
| On stub pages | 849 entries on 21 pages (847 table rows, 2 headings); the 22nd stub, `nextsoldier/engine.md`, has 5 rows and no checked entry |
| On full pages | 297 entries on 8 pages (82 headings, 215 table rows); the other 6 "full" pages are getting-started pages and `bots.md`, with no checked entry |
| On neither list | `nextbot2/nav-notes.md` (6 entries, 76 lines) is in `mkdocs.yml` and absent from `status.md` |
| Stub descriptions that are a copy or near-copy of the source comment | 298 of 782 Lua entries (54 copy, 244 near-copy); 74 reworded, 74 unlike it, 336 with no source comment |
| Stub rows that admit "read from its name" | 24, against 336 with no comment |
| Signature mismatches today, Lua | 0 of 597 function entries |
| Signature mismatches today, `nextbot2.engine` against its Rust `///` line | 9 of 44 (7 name the first parameter `bot` where Rust says `soldier`) |
| Constant values quoted on a page | 96 of 342 plain-literal constants, all 96 equal to the source today; 50 `Key = value` defaults, all 50 equal |
| Fenced `lua` blocks | 50 quoted from `examples/` and checked (886 lines); 92 free-standing (542 lines), run by no test |
| Lua names Rust registers | 188 (164 by table or `set_function`, 24 buttons by name at open); 45 of them checked |
| Member functions in the documented files that are no export | 522; 199 named nowhere in `docs/reference` |
| LuaLS/EmmyLua tags in `lua/` and `examples/` | 0 in 130 files |
| README line anchors | 22 local: 7 still right, 2 shifted but overlapping, 13 wrong or broken (**read**) |
| jaycemod's pin of this addon | a8ba0d8 (2026-12-13), 64 commits behind indev; no `docs/reference`, `examples/` or `mkdocs.yml` at that commit |

The caller's count of about 957 "Name" rows on the stubs was not reproduced: tables headed
`Name` hold 847 rows on stub pages, 215 on full pages and 6 on `nav-notes.md` (1,068 in all).
Stub pages hold a further 93 code-span rows in tables headed otherwise (`Function` 20, `Method`
35, `Method of the runs` 5, other 33), which the check does not read; 847 + 93 = 940.

## 1. Duplication

### Stub pages (782 Lua entries; `drift.py`, `detail.py crosstab`)

Description against the comment `reference_check.py --skeleton` reads for that name:

| Comment form in the source | copy | near-copy | reworded | unlike | no comment |
|---|---|---|---|---|---|
| `--` line(s) directly above | 54 | 213 | 56 | 41 | |
| the comment opening a run of definitions | 0 | 27 | 17 | 28 | |
| the file's header block, adjacent | 0 | 4 | 1 | 5 | |
| none | | | | | 336 |

- 298 entries (38%) repeat a source comment; with the reworded ones, 372 (48%) derive from one.
- 336 (43%) have no comment: 201 of 357 functions and 135 of 425 constants and fields. Of the
  336, 182 are named somewhere in their file's header block, 11 have a trailing `--` on their own
  line (which the reader ignores), and 144 have neither. Only 24 rows say "read from its name"
  (18 on `debug.md`), and one of those has a comment. So about 120 descriptions exist only on
  the page, with no comment under them and no note saying so.
- The 45 `nextbot2.engine` rows: 41 copy or near-copy of the Rust `///` doc, 4 reworded.
- The 22 console rows were not compared with their help strings (**unverified**).
- A file-header listing in the style `battery:Level(now)   its charge now` exists in the source
  (170 header lines shaped that way across 116 files that open with a header), and is the only
  place most object methods are described.

The page already differs from the comment in systematic ways:

- **The subject is renamed.** 12 entries on `nextbot2/` pages have a source comment that says
  "soldier"; none of the 12 page descriptions does.
- **Provenance is dropped.** 65 comments cite an engine class or function (`CFoo`, `Foo::Bar`);
  6 page descriptions keep one.
- **Values are added.** 96 constants carry their value on the page; no comment does.
- **A shared comment is split.** Where one comment stands over a run of constants, the reader
  hands each name the whole of it, or a neighbour's: 28 of the 72 run-form stub entries are
  unlike the comment attributed to them.

Ten rows where page and comment disagree today (**read**, chosen from the 104 "unlike" entries):

| Page row | Page says | The comment the reader finds |
|---|---|---|
| `nextbot2/world.md:52` `TouchOpens (spawnflags)` | "Whether a bot opens the door by touching or using it" | `lua/nextbot2/world/doors.lua:34` "Whether a soldier opens the door by touching or using it." |
| `nextbot2/senses.md:21` `HEARING_RANGE` | "`3000`: how far away a shot is heard, in units" | `lua/nextbot2/senses.lua:10` "Hearing gunfire (TF2's CTFBot::OnWeaponFired): a soldier who hears a shot within HEARING_RANGE (tf_bot_notice_gunfire_range) turns to look..." |
| `nextsoldier/body.md:89` `ALLY_DOWN_RANGE` | "How near a falling teammate must be for a soldier to call the loss" | `lua/nextsoldier/body/responserules.lua:61` "A bot warning someone off (HL2's metrocop's AnnounceHarrassment), heard by all near." (another definition's comment) |
| `nextbot2/debug.md:105` `NO_SELECTION` | "The index meaning no bot is selected" | `lua/nextbot2/debug/model.lua:458` "The field widths of the nbdebug feature's game events..." (another definition's) |
| `nextbot2/debug.md:128` `SOURCE_ROUTE` | "A path report's source: a Lua route search" | `model.lua:548` "Who searched: the engine's Path:Compute ... or foundation.graph.pathfinder for an NPC that cannot use it." |
| `nextsoldier/behavior.md:194` `VERY_FAR` | "Within this range a boss is dangerous" | `lua/nextsoldier/behavior/danger.lua:27` "L4D2's: very close (a common in our face), sb_threat_medium_range, ... a pack is iManyThreats within 250." |
| `nextsoldier/behavior.md:127` `PATROL_REST` | "How long a patrol rests at a spot" | `gib_behaviors.lua:76` "The war's own: a defender's rounds near its post, an attacker's wander in setup." |
| `nextbot2/world.md:43` `TS_GOING_UP` | "`2`. A door's toggle state" | `doors.lua:19` "CBaseToggle's m_toggle_state" |
| `nextbot2/nextbot-cscanner.md:42` `ENT.HULL_MINS` | "`Vector (-8, -8, -4)`: its hull's lower corner" | `nextbot_cscanner/shared.lua:42` "HULL_TINY_CENTERED (ai_hull.cpp): about its middle, not on its feet as the base's." |
| `nextbot2/npc-pathfollower.md:48` `ENT:FinishProbe ()` | "Reports its probe, then removes itself" | `npc_pathfollower/init.lua:256` "Done: its report printed, saved and told; then it goes." |

None of the ten is a page stating something false about the code. No such case was found, and
none was searched for beyond the value and signature comparisons in section 2.

### Full pages (297 Lua entries; `detail.py full`)

- Description against comment: 9 copy, 103 near-copy, 56 reworded, 30 unlike, 99 with no comment.
- The 82 heading entries average 12.6 lines (median 11, longest 35) and 34 prose words, over a
  source comment of 13 words (median 10); 18 have no comment. On average 38% of an entry's
  prose words are also in its comment.
- Of the 82: 56 say what is returned, 46 have a `lua` block, 22 have a parameter table, 12 have
  all three. Of the 59 that are functions with parameters, 22 have a parameter table.
- What the source holds of that: the comment names every parameter for 17 of those 59
  functions and says what is returned for 3 of 74. The 53 parameter rows that give a type have
  no counterpart: the Lua declares no types. None of the 92 free-standing examples is in the
  source.
- The 215 row entries on full pages are one line each: 8 description words over an 11-word
  comment.

## 2. What the check does not see

`reference_check.py` compares names. Measured today, for each thing that can change without it
failing:

| What | State today | How measured |
|---|---|---|
| Lua parameter lists | 597 function entries, 0 differ. 8 mark optional parameters with `[ ]`, which the source does not say | `drift.py`: the page's code span against the `function` line |
| `nextbot2.engine` parameter lists | 44 of 45 Rust docs open with `engine.Name(args)`; 35 agree with the page, 7 differ by name (`bot` for `soldier`), 2 by shape (`Look`, `SetFactions`, `ProbeResponder` spell out a table or a choice the page names) | `survey.py rustsig` |
| Descriptions | section 1: 148 stub and 86 full entries already reworded or unlike | |
| Parameter and return tables | 57 parameter rows on full pages, none in the source | `survey.py tables` |
| Constants' values | 96 quoted, 96 equal; 246 plain-literal constants not quoted; 146 whose value is a table or expression | `survey.py values` |
| Defaults quoted as `Key = value` | 50, all found as written in the source folder | one-off, in this file only |
| Realm | derived by `reference_site.py` from the loader lines; not written on the page | |
| Examples | 50 `lua` blocks quoted from `examples/` (886 lines, compared whole); 92 free-standing (542 lines): 79 on full pages, 10 on stubs, 3 elsewhere | `survey.py blocks` |
| Tables not headed `Name` | 76 `Method` rows, 20 `Function`, 5 `Service`, 102 other code-span rows | `survey.py tables` |

No test executes a free-standing block. `tests/lua/` holds two tests
(`architecture_test.lua`, `components_test.lua`); neither they nor `test_reference_*.py` read a
page's code. `docs/example-live-checks.md` says the examples' "rules are tested under LuaJIT";
no test of `examples/` is in this repository or in jaycemod's `tests/` (**unverified** where
else).

The workflow that runs the check (`.github/workflows/static.yml`) triggers on `lua/**`,
`examples/**`, `docs/reference/**`, `mkdocs.yml` and the two scripts. It does not trigger on
`native/**`, so a change to `FUNCTIONS` in `binding.rs` runs no check until something else does.

Names used on the pages that the check's reader cannot resolve, because they are defined where
it does not look (`survey.py names`: 593 qualified names used, 74 occurrences of 19 unresolved,
10 of them real API names):

| Name | Uses | Defined at |
|---|---|---|
| `nextbot2.engine.CreateBotPlayer` | 8 | an alias made in `lua/nextbot2/sh_init.lua:28` for `player.CreateNextBot2` |
| `nextbot2.host.current` | 8 | assigned inside `Install`, `lua/nextbot2/host.lua:27` |
| `nav_notes.Annotator` | 8 | `lua/entities/info_annotator.lua:38`, on another module's table |
| `nav_notes.FindAt` | 5 | `lua/entities/info_annotator.lua:33` |
| `nextbot2.locomotion.path_cost`, `.New`, `.Direct` | 7 | the binary: `native/src/nb_locomotion/path_cost_bind.rs:838-841` |
| `nextbot2.bots`, `.ACTIVE_TARGET` | 5 | `lua/nextbot2/sh_init.lua:44`, no `module` line |

### The gaps `status.md` admits, located

**`nextsoldier.engine`** (5 functions, page under `reference: none`):

| Name | Registered at |
|---|---|
| `TacticalMonitor` | `native/nextsoldier/src/nb_intention/monitor_nextsoldier_tactical.rs:35` (`Act::NAME`), set by `native/api/src/engine/lift.rs:132-133` |
| `ScenarioMonitor` | `monitor_nextsoldier_scenario.rs:135` |
| `NextLegs` | `main_nextlegs.rs:22` |
| `CreatePathWalker` | `native/nextsoldier/src/engine/path_walker_bind.rs:125` |
| `CreateSearchWalker` | `path_walker_bind.rs:103` |

All five have `///` docs. The page ends "Whether other functions are published on this table was
not determined"; the scan found no other, and the field `refused`.

**`nextbot2.engine` outside `FUNCTIONS`** (the table is 45 names, `binding.rs:2212`):

| Name | Registered at | On the page |
|---|---|---|
| `ComputePath` | `native/src/nb_locomotion/path_compute_bind.rs:940` | in a `Function` table |
| `Components` | `native/src/engine/actor_bind.rs:900` | in a `Function` table |
| `PathTimers` | `native/src/debug/timers_bind.rs:39` | in a `Function` table; its fn has no `///` |
| `HullClearance`, `ReadNavAreas`, `MeasureClearances`, `ForgetClearances` | `native/src/nb_locomotion/clearance_bind.rs:341-344` | in a `Function` table |
| 24 `Press<X>Button` / `Release<X>Button` | `binding.rs:2685-2687`, names from `native/src/nb_player/input.rs:74` | one row, as a pattern |
| `player.CreateNextBot2` | `binding.rs:2699` | named in prose |
| fields `refused`, `DrivePathRefused`, `ComputePathRefused`, `HullClearanceRefused`, `actor_refused` | `binding.rs:2680,2692,2711`, `unbound.rs:30`, `path_compute_bind.rs:943`, `clearance_bind.rs:338`, `actors_bind.rs:1116` | named |
| field `componentsRefused` | `actor_bind.rs:903` | named nowhere |

**`nextbot2.locomotion.path_cost`**: `New`, `Direct`, `DirectRefused` at
`native/src/nb_locomotion/path_cost_bind.rs:838-844`; `DirectRefused` is named nowhere on the site.
`nextbot2.body.attention.New` is published the same way (`native/src/nb_attention/attention_bind.rs:123`).

**Methods of the handles Rust returns** (`survey.py rust`):

| Handle | Methods | Named nowhere in `docs/reference` |
|---|---|---|
| `CLuaVision` (`actor_bind.rs:537`) | 21 | 20 |
| `CLuaBody` (`actor_bind.rs:778`) | 17 | 14 |
| `CLuaIntention` (`actor_bind.rs:840`) | 14 | 0 (each forwards to an `engine.*` function) |
| `NextBotVision` (`nextbot_bind.rs`) | 23 | 14 |
| `NextBotBody` (`nextbot_bind.rs`) | 7 | 1 |
| `NextBotFlight` (`flight_bind.rs`) | 9 | 5 |
| `NodeRoutes` (`flight_bind.rs`) | 2 | 1 |
| `HullClearance`, `AttentionData`, chart methods | 3, 3, 3 | 0 |

55 of 102 handle methods are named nowhere. "Named" is lenient: the word occurs in some code
span or block, so a same-named method of another object counts.

**Ports** (10 `Port.New` sites, 107 method names; none is a checked entry):
`lua/nextbot2/host.lua:23` NEXTBOT 6; `lua/nextsoldier/host.lua:19` SOLDIER 3 and `:22` PORT 9;
`lua/nextsoldier/behavior.lua:144` PORT 43; `lua/nextsoldier/squad/interactions/director.lua:26`
PORT 1; `lua/nextbot2/player.lua:44` SERVICES 5 and `:65` LOADER 2;
`lua/nextbot2/debug/subjects.lua:22` SUBJECT 6; `lua/entities/nextbot_cscanner/behavior.lua:53`
PORT 24; `lua/entities/base_nextbot2/locomotion/sv_motion.lua:30` ENGINE 8, of which 5 (`Place`,
`ClimbsLadder`, `Valid`, `VisibleEnemy`, `Face`) are named nowhere.

**Methods of the objects Lua exports return** (`survey.py objects`): the documented files define
522 member functions that are no required export. 9 have a checked entry (`nextsoldier.host`'s
`DEFAULT`), 323 are named in some code span, 199 are named nowhere; 275 have no source comment.
By name, 92 of the 522 are action hooks (`OnStart`, `Update`, `On*`, `Should*`), 25 are `ENT`/`BOT`
methods defined inside a block, and 405 are methods of 69 other tables. The largest:

| File | Table | Methods | With a comment | Named in the reference |
|---|---|---|---|---|
| `lua/nextsoldier/behavior/group_identity.lua:127` | `Order` | 31 | 29 | 10 |
| `lua/entities/base_nextbot2/locomotion/sv_locomotion.lua:61` | `Loco` | 25 | 23 | 11 |
| `lua/nextbot2/components/standins.lua:28,65` | `BLIND`, `Still` | 36 | 0 | 17 |
| `lua/nextbot2/player/actors.lua:25,69,91` | `Locomotion`, `Body`, `Vision` | 38 | 27 | 16 |
| `lua/nextbot2/locomotion/flight.lua:111` | `Locomotor` | 18 | 15 | 12 |
| `lua/nextsoldier/squad/behaviors/occupy.lua:60` | `Hold` | 16 | 4 | 2 |
| `lua/entities/base_nextbot2/body/sv_body.lua:43` | `BodyHost` | 15 | 4 | 1 |
| `lua/includes/modules/responserules_script.lua:68` | `Parser` | 15 | 10 | 3 |
| `lua/nextbot2/debug/trace.lua:252` | `Session` | 13 | 5 | 4 |
| `lua/entities/base_nextbot2/locomotion/sv_jumps.lua:43` | `Jumps` | 12 | 12 | 1 |
| `lua/includes/modules/nav_notes.lua:103` | `Set` | 12 | 7 | 12 |
| `lua/nextbot2/behavior/battery.lua:62` | `Battery` | 6 | 1 | 6 |

Which of the 69 tables are objects an addon author holds, and which are private, the scripts
cannot tell (**unverified**); the full list is `results/survey.txt` after a run.

## 3. The other copies

`survey.py copies`, `gone`, `anchors`. The measure of a copy's API names is the code-span words
shaped like one (CamelCase or CONSTANT), which over-counts; the columns that follow narrow it.
indev requires 1,078 exports (971 distinct short names) across 65 modules.

| Copy | Lines | Code words | Of them indev export names | In no indev source file | Were in the source at a8ba0d8 | Modules it names (of 65) | Export names it never mentions (of 971) |
|---|---|---|---|---|---|---|---|
| `README.md` | 266 | 116 | 70 | 6 (5 placeholders in its example) | 0 | 14 | 898 |
| `CLAUDE.md` | 70 | 9 | 0 | 0 | 0 | 0 | 968 |
| `docs/ARCHITECTURE.md` | 1,334 | 515 | 142 | 70 | 10 | 13 | 814 |
| jaycemod `CLAUDE.md`, the nextbot2 and nextsoldier index | 88 | 277 | 164 | 13 | 7 | 42 | 802 |
| `docs/reference` | 7,395 | 1,615 | 949 | 44 (names its examples invent) | | 65 | 0 |

- **`CLAUDE.md`** (this repository) describes no API: it is the Rust project's rules. Unchanged
  since the pin.
- **`README.md`**, "Using it" and the engine table: its table names 26 of the 52 functions on
  `nextbot2.engine` (the 24 buttons aside) and omits 26. It calls the bot player constructor
  `nextbot2.engine.CreateBotPlayer`, the alias. Its layout table lists `world`, `senses`,
  `player` and `base` under `lua/nextsoldier/`; that folder holds `behavior`, `body`,
  `locomotion`, `squad` and `host.lua` (**read**). 5 commits touched it since the pin.
- **README anchors** (22 to files here, 2 to jaycemod on GitHub at a fixed commit):

  | Verdict (**read**) | Count | Which |
  |---|---|---|
  | Still what it claims | 7 | file-header ranges: `base_nextbot2/init.lua#L1-L10`, `base_nextsoldier/init.lua#L1-L5`, `host.lua#L1-L40`, `unbound.rs#L1-L7`, `sv_main.lua#L1-L35`, `action_registry.lua#L1-L26`, `layout.rs#L1-L5` |
  | Shifted, still overlapping | 2 | `base_nextbot2/init.lua#L57-L107`, `base_nextsoldier/init.lua#L61-L80` |
  | No such file | 1 | `lua/nextbot2/locomotion/pursuit.lua#L24-L53` (now `lua/nextbot2/extensions/pursuit.lua`) |
  | Past the end of the file | 3 | `sh_init.lua#L13-L82` (72 lines), `act_bind.rs#L380-L385` and `#L435-L436` (274 lines) |
  | Lines hold something else | 9 | `binding.rs#L1546-L1580` "the function table" (it is at 2212); `binding.rs#L1476-L1506` "Look" (`look_config` is at 2134); `act_bind.rs#L255-L257` "tactical" (now `impl Bind for NextLegs`; `TacticalMonitor` is at 74); `Cargo.toml#L12` (the foundation dependency is line 16); `sh_init.lua#L42-L51` "attention" (now `lua/nextbot2/sh_init.lua:78`); `image.rs#L257-L274`, `reach.rs#L93-L104`, `root.rs#L158-L179` "tests that read server.dll" (at `image.rs:455`, `reach.rs:430,504`, `root.rs:299,402`); `binding.rs#L1710-L1735` "events and queries wired" (at 912-990) |

- **`docs/ARCHITECTURE.md`**: of its 70 code words absent from indev, 10 were in the source at
  the pin and are gone since (`CustomClimbing`, `DrainVision`, `GetScriptDesc`, `HSCRIPT`,
  `HasLastKnownPositionBeenSeen`, `OnCommandPause`, `OnCommandResume`, `OnSpokeConcept`,
  `UpdateUnbound`, `VisionLook`), 29 were in history before the pin only, 31 never were (SDK and
  other engines' names). It names 5 qualified names indev does not define
  (`nextbot2.engine.actions`, `nextbot2.engine.actors`, `nextbot2.locomotion.pursuit`,
  `nextsoldier.base`, `...path_cost.DirectRefused`) and `engine.ExperimentFollowPath`,
  `engine.ExperimentFollowReport`. Whether each is described as history or as current was not
  read (**unverified**). 18 commits touched it since the pin.
- **jaycemod `CLAUDE.md`** is at jaycemod's `main` (9ddb489, 2026-12-13), whose
  `addons/nextsoldier` gitlink is a8ba0d8: an ancestor of indev, 64 commits behind (31 touching
  `lua/`, 14 `native/`; 103 files, +12,967 -1,659 under those two). The submodule is not
  checked out in this container. Of the index's 13 code words absent from indev: 7 were true at
  its pin and are gone on indev (`Avoid`, `DropBelow`, `StepOff`, `StandPoints`, `RoundCorners`,
  `StandOnRoute`, `PricedAnnotations`), 2 were already gone at the pin (`Errand`, `UpdateGroup`),
  4 are other repositories' names. It names 42 of indev's 65 modules and 11 of the 52 engine
  functions. No test in jaycemod reads that index: `grep CLAUDE.md tests/*.lua` finds nothing.

**Who reads which** (from how each is loaded; not measured):

| Copy | Reader | When |
|---|---|---|
| jaycemod `CLAUDE.md` index | every agent session opened in jaycemod, whole, in context | each session; this session's own context carried all 572 lines |
| nextsoldier `CLAUDE.md` | every agent session opened here | each session; no API in it |
| `README.md` | whoever opens the repository on GitHub; agents when they read it | on demand |
| `docs/ARCHITECTURE.md` | contributors and agents | on demand |
| `docs/reference` | addon authors, at moonexpr.github.io/nextsoldier | published by the workflow from `main` and `indev`; the live `nextsoldier/squad/` page matched indev's 83 entries when fetched |

## 4. Annotation conventions in the source

- **LuaLS/EmmyLua**: 0 `---@param`, `---@return`, `---@class` or any `---@` tag, 0 `---` lines
  and 0 `--[[` blocks in 130 Lua files (`lua/` and `examples/`). There are 4,642 `--` comment
  lines.
- **Comment form on the 1,085 documented Lua exports**: functions (597): 296 a `--` block
  directly above, 24 a run's comment, 277 none. Constants and fields (488): 246 above, 72 a
  run's, 10 header-adjacent, 160 none. Of the 320 commented functions, 25 say what is returned
  (`Returns`, `->`, `→`), and 103 of the 240 with parameters name every parameter.
- **Three typical forms, verbatim.** A sentence above a function, parameters and returns in
  prose where given (`lua/nextbot2/world/doors.lua:50-54`):

      -- door = { floor, closed, locked, touchOpens (TouchOpens), controlled (an
      -- enabled trigger overlaps it), owner (the team its trigger's filter admits,
      -- or nil) }. Returns the team the door blocks routes for (ANY for
      -- everyone), or nil.
      function BlockedTeam (door)

  One comment over a run of constants (`doors.lua:18-19`):

      -- CBaseToggle's m_toggle_state
      TS_AT_TOP, TS_AT_BOTTOM, TS_GOING_UP, TS_GOING_DOWN = 0, 1, 2, 3

  An object's methods listed in the file's header, the methods themselves bare
  (`lua/nextbot2/behavior/battery.lua:13-18`):

      --   New{ capacity, recharge, empty, recovered }   full; all in its own units (seconds for time)
      --   battery:Level(now)          its charge now
      --   battery:Fraction(now)       its charge as a share of its capacity, 0 to 1
      --   battery:Draw(now, amount)   spends what it can of amount; what it spent
      --   battery:Reward(now, amount) recharges by amount, up to its capacity
      --   battery:Exhausted(now)      whether it is spent and not yet recovered

- **Rust**: of the 164 Lua names registered by a table or `set_function`, 148 have `///` on
  their function and 16 do not. By file: `native/src/engine/binding.rs` 50 of 50;
  `actor_bind.rs` 50 of 53 (the three `__tostring`); `nextbot_bind.rs` 22 of 30 (`Look`, `Enemy`,
  `Hurt`, `Stress`, `Tick`, `IsCrouching`, `SetCrouching`, `Forget`); `flight_bind.rs` 11 of 11;
  `clearance_bind.rs` 7 of 7; `attention_bind.rs` 0 of 4; `timers_bind.rs` 0 of 1;
  `native/nextsoldier/src/engine/path_walker_bind.rs` 2 of 2; `act_bind.rs` registers no function
  itself (its three kinds' constructors are `lift.rs`'s, each kind documented). The Rust docs
  follow one shape: 44 of the 45 `FUNCTIONS` docs open with the Lua call, as
  `/// engine.Look(soldier, { settle, steady_rate, ... }): from now its head is Rust's.`
  (`binding.rs:2134`). 11 `CLuaBody` methods take their doc as a macro argument
  (`body_value!(..., "body:GetHullWidth() -> units")`, `actor_bind.rs:669`).
  One doc is wrong about its own table: `actor_bind.rs:896` says `provide` adds to
  `nextsoldier.engine`; `binding.rs:2694` calls it on `nextbot2.engine` (**read**).
- **LuaLS meta generation**: none here. jaycemod's `.workbench/bin/luals_meta.py` (55 lines)
  reads foundation's indexes' `Twin` lines only and writes
  `.workbench/artifacts/luals/foundation.lua`, a `---@meta` file of `name = require ("module")`
  lines; it reads no comment and nothing of nextbot2 or nextsoldier.

## 5. Prior art for a document held to code

- **`jaycemod/tests/dev_library_index_test.lua`** (101 lines): a check, both ways, of names
  only. It greps the workbench's Lua for `function dev.x (`, `dev.x =` and `dev.Command ("x"`,
  and the skill's `SKILL.md` (231 lines) for `` `dev.x( `` and `` `dev_x ``; a function missing
  from the index or an index name the code lacks fails. The prose, arguments and return shapes
  in the index are hand-written and unchecked. Cost: the test is patterns over two files and
  needs a line only when a new local table carries functions (its `TABLES` map); every new
  function costs a hand-written index line. It is the same mechanism as `reference_check.py`,
  smaller.
- **`jaycemod/tests/foundation_index_test.lua`** (251 lines): a check of structure, not of a
  document. It runs each namespace's index under LuaJIT and holds the loader, the indexes and
  the folders to one another (every index named in a loader, every module of a folder
  published, load order, no loop or scan, no `require` of a published module by name). It does
  not read `CLAUDE.md`: the index tables there, and their API cells, are held to the code by
  nothing. Cost: none per module beyond the index line it enforces.
- **`jaycemod/tests/fgd_sandcastle_test.lua`** (92 lines): a check one way, by presence. It
  parses the FGD's classes and requires each keyvalue, input and output name to occur, as text,
  in the entity's Lua (with its base's). The FGD is hand-written; an entity key the FGD omits
  passes, and so does a name that occurs only in a comment. Cost: an `ENGINE` map entry for an
  engine class read elsewhere.
- **`dt devtools/index`** (`/home/user/claude-config2/bin/devtools/devtools-index.py`, 157
  lines, with a 101-line test): generation, with a check mode. It writes
  `.workbench/README.md` from each tool's own first line (a `dt-brief:` tag, else the
  docstring's first line, else the first comment) and each experiment's `**Question:**`;
  `--check` writes nothing and fails while the file is stale or a tool has no line. The file
  says it is generated. Cost: nothing is written twice; the one line lives in the tool. It is
  the only one of the four where the description has a single home. This repository has no
  `.workbench/README.md`, so the index was not run for the experiment added here.

The history of each (how often it broke, how often the index was edited) could not be read:
jaycemod's checkout holds 133 commits and one commit per test file (**unverified**).

## 6. Sizing

Per stub page (`detail.py sizing`). "Other member functions" are the functions the page's
source files define on tables that are no export (objects, action classes), each counted once a
page; "no comment" is of those.

| Page | Lines | Entries | Functions (with parameters) | Constants, fields | No source comment | Other member functions (no comment) |
|---|---|---|---|---|---|---|
| `nextbot2/debug.md` | 238 | 146 | 63 (60) | 83 | 81 | 42 (29) |
| `nextsoldier/behavior.md` | 234 | 103 | 19 (19) | 84 | 28 | 72 (19) |
| `nextsoldier/squad.md` | 213 | 83 | 32 (31) | 51 | 46 | 55 (42) |
| `nextsoldier/body.md` | 132 | 64 | 20 (17) | 44 | 21 | 29 (14) |
| `nextbot2/body.md` | 195 | 58 | 23 (19) | 35 | 25 | 22 (21) |
| `nextsoldier/base-nextsoldier.md` | 117 | 52 | 41 (25) | 11 | 30 | 3 (2) |
| `nextbot2/nextbot-cscanner.md` | 95 | 46 | 32 (10) | 14 | 25 | 13 (10) |
| `nextbot2/engine.md` | 147 | 45 | 45 Rust | 0 | 0 | 7 more functions, 24 buttons, 102 handle methods |
| `nextbot2/world.md` | 94 | 36 | 18 (18) | 18 | 6 | 4 (4) |
| `nextbot2/npc-pathfollower.md` | 49 | 31 | 21 (7) | 10 | 9 | 4 (4) |
| `nextbot2/extensions.md` | 112 | 30 | 20 (14) | 10 | 9 | 2 (0) |
| `nextbot2/locomotion.md` | 229 | 30 | 14 (10) | 16 | 5 | 75 (17) |
| `nextsoldier/locomotion.md` | 98 | 27 | 15 (15) | 12 | 15 | 0 |
| `nextbot2/console.md` | 66 | 22 | 22 console | 0 | not measured | 0 |
| `nextbot2/nextbot-walker.md` | 67 | 18 | 9 (9) | 9 | 6 | 2 (2) |
| `nextbot2/behavior.md` | 79 | 15 | 7 (5) | 8 | 13 | 10 (9) |
| `nextbot2/info-annotator.md` | 45 | 15 | 13 (8) | 2 | 4 | 2 (0) |
| `nextbot2/components.md` | 73 | 12 | 2 (2) | 10 | 8 | 42 (40) |
| `nextbot2/func-nav-prerequisite.md` | 25 | 8 | 6 (2) | 2 | 5 | 0 |
| `nextbot2/player-actors.md` | 42 | 4 | 0 | 4 | 0 | 38 (11) |
| `nextbot2/senses.md` | 38 | 4 | 2 (2) | 2 | 0 | 0 |
| `nextsoldier/engine.md` | 58 | 0 checked | 5 Rust | 0 | 0 | 0 |
| **Stubs** | **2,446** | **849** | **357 Lua (273), 45 + 5 Rust, 22 console** | **425** | **336** | **415 (224)** |

The 415 is 388 unique functions (some files feed two pages): 73 action hooks by name, 25
`ENT`/`BOT` methods defined inside a block, 290 methods of 50 other tables (167 with no comment).
Port methods a page would add: 107 across 10 ports, 74 of them in stub pages' sources (the soldier port 43, the city scanner's 24, the debug subject 6, the director 1).

The full pages, for the ratio:

| Page | Lines | Entries | Headings | Rows | Lines per entry |
|---|---|---|---|---|---|
| `nextbot2/base-nextbot2.md` | 535 | 141 | 12 | 129 | 3.8 |
| `nextbot2/base-nextbot-player.md` | 376 | 72 | 16 | 56 | 5.2 |
| `nextbot2/action.md` | 342 | 22 | 8 | 14 | 15.5 |
| `nextbot2/player.md` | 327 | 23 | 16 | 7 | 14.2 |
| `nextbot2/usercmd.md` | 216 | 12 | 12 | 0 | 18.0 |
| `nextbot2/action-registry.md` | 200 | 11 | 11 | 0 | 18.2 |
| `nextsoldier/host.md` | 118 | 14 | 5 | 9 | 8.4 |
| `nextbot2/host.md` | 78 | 2 | 2 | 0 | 39.0 |
| **Full** | **2,192** | **297** | **82** | **215** | **7.4** |

- A heading entry is 12.6 lines on average (median 11); a row entry is one line. Stub pages run
  at 2.8 lines an entry.
- A page whose every entry is a heading runs at 18 lines an entry with its introductions
  (`usercmd.md`, `action-registry.md`); the two entity pages, which keep 80 to 90% of their
  entries as rows, run at 3.8 and 5.2.
- The 849 stub entries at those three observed densities: 3,200 lines at `base-nextbot2.md`'s
  3.8; 6,300 at the full pages' mean of 7.4; 15,300 at 18. A heading for each of the 407
  functions (357 Lua, 45 + 5 Rust) at 12.6 lines and a row for each of the other 447 is 5,600
  lines. None of these counts the 290 object methods, the 102 handle methods or the 107 port
  methods.
- "Full" as `status.md` defines it (description, parameters and returns, an example) is met by
  12 of the 82 heading entries on the pages called full.

## 7. Tooling

| Command | Result here | Time |
|---|---|---|
| `python3 .workbench/bin/test_reference_check.py` | 20 tests, OK | 0.07 s |
| `python3 .workbench/bin/test_reference_site.py` | 17 tests, OK | 0.09 s |
| `python3 .workbench/bin/reference_check.py` | "the reference and the source agree" | 0.14 s |
| `pip install mkdocs-material==9.8.2` | installed; the network allowed it (mkdocs 1.6.1, Python 3.13.18; the workflow uses 3.12) | 4.2 s |
| `mkdocs build --strict -d <scratchpad>` | built, 45 HTML pages, no warning that fails `--strict`; MkDocs prints a notice about MkDocs 2 | 1.3 s |

The install went into this container's system Python as root; nothing in the repository
changed. `luajit` is not on this container's path, so no Lua was run. The experiment's scripts
take about 1 s each (`survey.py gone`, which asks git per word, 7 s).
