# Authoring the rest of the API, and keeping one source of truth

Plan, 2026-12-17, written on `indev` at `b205916` and revised that day at `544e389`. The evidence is
`.workbench/artifacts/api-plan/unbuilt-api.md` and `docs-state.md`, measured by
`.workbench/experiments/api-docs-drift/`. This document describes a plan; it sets no rule.

History search ("what holds the API reference pages to the source"): `e8a15ad` made the check a
comparison of names through page markers, which is kept and extended; `6ab1fb3` let only a table
headed `Name` list entries, which section 2.3 reverses for contracted sections, since that choice
leaves port and object methods unread; `8c69e71` gave the hook its realms. None bears on Part A.

## 1. Decisions (the PROMPTER, 2026-12-17)

| Id | Decided |
|---|---|
| D1 | The source owns each export's contract: description, parameters, returns and types, as LuaLS annotations in Lua and `///` on the Rust that registers Lua functions. The MkDocs hook fills them into the pages at build time; nothing generated is committed to `docs/reference`. The pages own introductions, narrative, examples and other detail. |
| D2 | jaycemod's `CLAUDE.md` index becomes a generated block, written when jaycemod bumps its pin and held by a `--check` test there. The README's engine table and line anchors are deleted in favour of links to the site. `docs/ARCHITECTURE.md` is marked design history. |
| D3 | Every fenced `lua` block compiles under LuaJIT, and every `nextbot2.*`, `nextsoldier.*`, `ENT` and `BOT` name in it is a current export with matching arity. Guides keep quoting `examples/`. |
| D4 | Finished: every function has a description, parameters and returns; a constant or field is one row; an example is owed per module section; object, handle and port methods are rows. The check enforces this, and the pages called full are brought up to it. |
| D5 | All documentation prose, source descriptions included, follows the PROMPTER's writing profile (section 2.7). |
| B1 | A named core contract both bodies answer, held by a test (section 5). `ENT:FollowPath`, `ChasePath` and `PrecisePath` become the kept move `(goal, how)`, as `BOT`'s are, and the per-update calls move to the locomotion object; callers are counted first and changed in the same pull requests. The other `ENT`-only names are documented as NPC-only. A1 to A4 fall under it. |
| B2 | A bot player's vision is opt-in by the class. The getters always exist and answer nil or false without one. |
| B3 | Attention feeds look: `nb_body::look` stays the one arbiter of the head, and `nb_attention` hands it priorities. This unblocks A6. |
| B4 | Scripted moves on a bot player: a live probe first, as an experiment. The build is sized from its result and is not committed here. |
| B5 | A NextSoldier bot player class is built now in this addon, from the generic parts of Wetsands' `player_beachbot`. It follows B1 and B2. |
| B6 | Tactical monitor: health and ammo only, through a host port. Sentries, teleporters and buffs stay blocked on jaycemod #7. |
| B7 | `ShouldAttack` and `ShouldPickUp` are wired into the engine's query vtable, each slot held to the binary. `ThreatToKeep` stays Lua's. |
| B8 | A Rust locomotion, body or vision is installed through a new versioned interface. `NextBot2Interface001` is untouched. |
| B9 | The binary's `CLuaNextBotVision` is the bot's vision. `actor.vision` is documented read-only, for debugging. Epic #2's item is closed as overtaken. |
| B10 | No packaging moves. |
| B11 | Batteries on missions are documented and left unbuilt. |
| B12 | Route replay rounding is out of scope. The orchestrator files an issue on moonexpr/foundation. |
| B13 | `nextbot2.senses` becomes `nextbot2.vision`, after NextBot's `IVision`: one component for everything a bot perceives, gunfire heard included. Its part `senses.sight` is lifted onto it (`World`, `Factions`, `Vision`), the contract field `Sight` becomes `Vision`, and `senses.md` becomes `vision.md` (the old URL is not redirected). Task R-01. |
| B14 | `nextbot2.debug.model` names no layer of a library above it. `AIWAR` leaves it, and four custom slots take its place, layers like the others in `LAYERS`: `GAME1`, the gamemode's, and `ADDON1`, `ADDON2` and `ADDON3`, the addons'. Each draws nothing until claimed with a drawer and a label for the command's help; a slot claimed twice is refused, naming its holder. A consumer asks whether a slot is vacant, and which addon slot is the first vacant, before it claims one. NextSoldier claims the first vacant addon slot and draws what is its own: squads, leaders, orders and the legs' mode. The AI war's overlay (lanes, fronts, fire teams) stays Wetsands'. Task R-02. |
| B15 | The binary's engine names are renamed where a name hides what it does or clashes with GMod's or NextBot's terms: `engine.Adopt (bot, action[, me])` becomes `engine.SetupNextBot2`, `engine.Adopted (bot)` becomes `engine.IsNextBot2` ("Player" stays the bot players'), `engine.AdoptFlight (bot, config)` becomes `engine.SetupFlight`, and `engine.Undrive` becomes `engine.StopDriving` (`engine.Drive` keeps its name). A survey proposes the rest (`.workbench/artifacts/api-plan/engine-names.md`), and its proposals are applied without a decision name by name. Task R-03, with R-01. |
| B16 | `nextbot2.player.All ()` becomes the global `player.GetNextBots (bIncludeRegularNextBots)`, on GMod's player library beside `player.GetBots`, the server's alone as `nextbot2.player` is. It returns the bot players NextBot2 drives; with `true`, also the players GMod's own `player.CreateNextBot` made that NextBot2 does not drive. It returns a new table, a list, as `player.GetBots` does. Every entry is a Player; no NPC is listed. How a GMod NextBot player is told apart from an engine bot is found on a live server first, not assumed. Task R-03. |
| B17 | Iterators after GMod's `player.Iterator` and `ents.Iterator`: `for i, value in X.Iterator () do`, `ipairs` over an array kept and rebuilt only when its set changes, so a loop builds no table. `nextbot2.NPCIterator ()` walks the live NextBot2 NPCs (`nextbot2.bots`, the `base_nextbot2` entities); `nextbot2.BotIterator ()` the bot players NextBot2 drives (those `player.GetNextBots ()` lists); `nextbot2.Iterator ()` both, the NPCs first, so a caller that needs one kind asks `IsPlayer`; `nav_notes.Iterator ()` walks the map annotator's notes (none with no annotator). A caller must not change the set inside the loop, as GMod's own iterators say. Task R-03. |
| B18 | (2026-12-18) `nextbot2.bots` becomes `nextbot2.npc`, the collection for NPCs, beside `nextbot2.player`, the collection for bot players. The iterators go on their collections: the NPCs' is `nextbot2.npc.Iterator ()` and the bot players' `nextbot2.player.Iterator ()`, and `nextbot2.Iterator ()` still walks both, the NPCs first. `bots.md` becomes `npc.md` (the old URL is not redirected). No alias is kept. |
| B19 | (2026-12-18) `nextbot2.player.actors` becomes the components on `nextbot2.player` itself. In NextBot the actor is the bot, so the tables that answer the engine as a bot player's `ILocomotion`, `IBody` and `IVision` are named for what they are: `nextbot2.player.Locomotion`, `Body` and `Vision`, and `COMPONENTS` by kind in place of `DEFAULTS`, set by `player/components.lua`, which builds no module of its own. On the input controller, `BOT:Actor (me, kind)` becomes `BOT:GetComponentClass (me, kind)`, `BOT:ActorOf (me, kind)` becomes `BOT:GetComponent (me, kind)`, `ActorComponents` becomes `SetupComponents` and `state.actors` becomes `state.components`. Natively, `nb_player::actors` becomes `nb_player::component_slots` and `actors_bind` becomes `override_bind`, `component::Actor` becomes `component::Implementation`, and the registry key `nextbot2.engine.actors` becomes `nextbot2.engine.components`; the engine's published names stay, and so does `actor_bind` (a CLuaNextBot's `actor.body`, `actor.vision`, `actor.intention`). `player-actors.md` goes into `player.md` (the old URL is not redirected). No alias is kept. |

## 2. The single-source design

### 2.1 One reader, three users

A new module, `.workbench/bin/reference_source.py`, is the only code that reads the source. It parses
Lua and Rust into frozen `Contract` values (name, kind, parameters, returns, description, literal
value, file and line, visibility) and refuses a malformed annotation by naming its file and line.
The reading functions now in `reference_check.py` (`_read_lua_definitions`, `read_rust_exports`,
`read_console_exports`) move into it; `_read_comment_above` and both `--skeleton` modes are deleted.
A second module, `reference_render.py`, turns contracts into Markdown and has no I/O. Three users
stand on them:

- `reference_site.py`, the MkDocs hook, fills each page's markers in `on_page_markdown`, before it
  draws realms as it does today, and writes the LuaLS meta into `site/meta/` in `on_post_build`. It
  already reads types from a table headed `Parameter | Type`, which is the shape the renderer emits.
- `reference_check.py` keeps its markers, its `quote` comparison and its problem list, and gains
  the checks of section 2.4. It reads the source and the raw pages and needs no build.
- `reference_tool.py` is the command line for people and for jaycemod: `--stub NAME` (the
  annotation block to paste), `--owners` (the file-to-page table), `--preview PAGE` (a page as the
  build will fill it, to standard output), `--meta DIR` and `--index`.

### 2.2 The annotation grammar

A `---` comment is the contract. A `--` comment stays an implementation note and is never
generated, so an engine citation (65 comments carry one today) is kept as a `--` line beneath.
The first sentence of a description is the summary a row shows. jaycemod's `lua_format.py` leaves
`---` lines as written (`line_comment`), so the formatter and the grammar agree.

```lua
--- Whether a door's brush is a floor.
---@param size table The brush's extents, as `{ x, y, z }`.
---@return boolean floor True for a brush flat and wide enough to walk on.
function IsFloor (size)

--- A door's toggle state, as `CBaseToggle` keeps it.      -- one description for the run;
TS_AT_TOP, TS_AT_BOTTOM, TS_GOING_UP, TS_GOING_DOWN = 0, 1, 2, 3   -- each row prints its own value

--- What a NextBot needs of the mode hosting it.
---@class nextbot2.host.NEXTBOT
---@field Movement fun(self, ent: Entity): table The movement measures of a body.
NEXTBOT = Port.New ("NextBot host", { "Movement", ... })

--- A store of charge spent by effort and recovered by rest.
---@class nextbot2.behavior.battery.Battery
local Battery = {}
--- The charge it holds now.
---@param now number The time, in seconds.
---@return number level
function Battery:Level (now)
```

| Kind | Where the contract is written | What the check requires |
|---|---|---|
| Module function | `---` block above `function Name (...)` | a description, a `@param` for each parameter in order, a `@return` or `@return nil` |
| Constant or field | `---` above the assignment; a run shares one description | a description; the value is read from the literal, `---@type` where it is an expression |
| `ENT` method or field | as a function; `self` is implied | the same; the class is declared once by `---@class` in the entity's `shared.lua` |
| `BOT` method | as a function, with `---@param me Player` first | the same |
| Port method | `---@field Name fun(...)` in the `---@class` above `Port.New` | a field for every name in the port's list, and none besides |
| Returned object | `---@class` above the table, `---` above each method; the export's `@return` names the class | every method of a class that a public `@param` or `@return` names; the file-header listing is deleted in the same commit |
| Action | `---@class` and a description at its `Extend` line; its responders in the description | one row an action; its hooks are the protocol of `action.md` and are owed no row |
| Rust function | `///` whose first line stays the Lua call (`engine.SetupLook(bot, config)`), then prose, then `/// @param` and `/// @return` in the same tag syntax | the first line's parameters equal the tags; a macro's doc string (`body_value!`) is read as the first line with `-> type`, and a `///` block inside a macro's invocation before its first argument (`forward!`) as a function's |
| Console command or convar | the help string given to `concommand.Add` or `CreateConVar`; a `COMMANDS` key takes `---` above it | a help string; the default and range are read from the call |

Types are a closed vocabulary: Lua's primitives, the GMod classes the code uses (`Entity`,
`Player`, `NextBot`, `Vector`, `Angle`, `CNavArea`, `PathFollower`, `CUserCmd`) and every `---@class`
the source declares. An unknown type name fails the check. An optional parameter is `name?`.

### 2.3 Page markers

The section markers stay (`<!-- reference: module NAME PATH -->`). Two fill markers are added, and
a section is contracted once it holds them:

```markdown
### `nextbot2.world.doors.BlockedTeam (door)`
<!-- reference: entry nextbot2.world.doors.BlockedTeam -->
Hand-written notes and an example follow here.

<!-- reference: rest nextbot2.world.doors -->
```

At build time the hook replaces an `entry` marker with the description, the parameter table and the
returns, and a `rest` marker with every export of the section that has no entry of its own:
functions in full, each under a heading, then one table of constants. The page decides which
entries have a heading and in what order, and a new export appears through `rest` without an edit
to the page. Headings made by `rest` exist before MkDocs validates anchors, so a link to one is
checked by the strict build.

Raw, on GitHub, a contracted page shows its introduction, its hand-written headings with their
notes and examples, and nothing where the markers are: no descriptions, parameters or constants.
The contract is read in the source or on the site, and each page's introduction links there. A
hand-written table of entries is refused in a contracted section, as a second copy would be, and
so is a table headed other than `Name`, which closes the 93 unread rows.

### 2.4 What `reference_check.py` gains

The check still fails a push by itself, before any build, because everything it judges is in the
source and the raw pages:

1. In a contracted section, every export has the annotations of section 2.2 (D4): a missing
   description, `@param` or `@return` is a problem naming the file, the line and `--stub NAME`. A
   legacy section keeps today's names-only comparison, so a half-migrated tree passes at every
   commit.
2. Every `entry` marker names a current export of its section, and every export of a contracted
   section is reached by an `entry` or by the section's `rest`. A section with neither `rest` nor
   an entry for each export fails.
3. D3. Each fenced `lua` block is compiled by `luajit -b`. Each qualified `nextbot2.*` or
   `nextsoldier.*` name must be an export, and a call's argument count must lie between its
   required and its total parameters. `ENT:Name` and `BOT:Name` definitions and `BaseClass` calls
   are resolved the same way. A block that is a fragment is retagged `text`. LuaJIT missing from
   the path is a named failure; the workflow installs it (`apt-get install luajit`).
4. An example is owed per contracted module section: at least one `lua` block or `quote`.
5. New section kinds for the gaps `status.md` admits: `rust-fn` for names registered one by one
   (`nextsoldier.engine`'s five and its two `Refused` fields, the seven `nextbot2.engine` functions
   outside `FUNCTIONS`, the button pattern from `input.rs`, `path_cost`'s `New`, `Direct` and
   `DirectRefused`, `attention.New`), `handle` for a Rust method table (`CLuaVision`, `CLuaBody`,
   `CLuaIntention`, `NextBotVision`, `NextBotBody`, `NextBotFlight`, `NodeRoutes`), `port` and `class`.
   Aliases and late assignments (`engine.CreateBotPlayer`, `host.current`, `nav_notes.Annotator`,
   `nextbot2.npc`) take a `---` line where they are assigned.
6. `--report` prints the counts: sections contracted and legacy, functions annotated, parameters
   typed `any`, method calls in examples whose receiver could not be resolved.

What only the build can show is a fault in the rendering itself, which `test_reference_render.py`
and the strict build cover. `.github/workflows/static.yml` adds `native/**` and the new tools to its
paths, installs LuaJIT, and runs the tools' tests, the check, the prose lint and the strict build,
in that order.

### 2.5 The LuaLS meta output

`reference_tool.py --meta DIR` writes `---@meta` files (`nextbot2.lua`, `nextsoldier.lua`,
`entities.lua`) from the same contracts, built into `site/meta/` and never committed. The source
uses `module (...)`, which LuaLS cannot follow, so the meta is an author's only completion.

### 2.6 jaycemod's index, across the repository boundary

This is the one generated text that is committed, because `CLAUDE.md` is built by nothing.
`reference_tool.py --index` prints one line a module: its name and its export names. In
jaycemod, `.workbench/bin/check/nextsoldier_index.py` runs that tool from the `addons/nextsoldier`
checkout and writes the block between `<!-- nextsoldier-index: begin COMMIT -->` and its end marker
in `CLAUDE.md`. Its `--check`, run by a test in the `tooling` group, fails when the block differs
from the tool's output or when `COMMIT` is not the gitlink. The index's opening paragraph (the
layering, the loading order) holds statements that tests in jaycemod enforce; it stays hand-written
outside the block and is corrected by hand in the same task. The first generation requires a pin
at a commit that has the tool; the pin today (`a8ba0d8`) has neither tool nor reference.

### 2.7 Applying D5

The profile was built from sixteen emails and records no documentation surface. A writer loads the
`my-writing-style` skill and carries over register and mechanics only: formal and complete
sentences, few contractions, one move a paragraph, em dashes closed up, no "not X but Y", no
corporate words, no question or exclamation marks, never a greeting or a sign-off.

`.workbench/bin/reference_prose.py` checks what a pattern can: a contraction list, a spaced em
dash, the "not ... but" construction, the banned words, `?` and `!` outside code, a description
with no full stop. Register and the one move of a paragraph cannot be checked mechanically, so the
pilot is the calibration: what the PROMPTER changes on it is folded into the profile first.

### 2.8 Costs, on their merits

- **Annotation mass on a busy branch.** About 1,150 entries and up to 499 methods gain `---`
  blocks across roughly 130 files, on a branch that took 99 commits in the seven days before this
  plan, nine of them in `base_nextbot_player.lua` alone, and three more since by another session
  on the same ground. Every later commit that adds an export to a contracted section must annotate
  it or the deploy stops. `--stub NAME` prints the block to paste, and the failure names that
  command. A change to an existing contract needs no further step: the next build shows it.
- **Pages that are thin on GitHub.** A contracted page read raw has no contract on it. A reviewer
  of a pull request sees the annotation change in the source and must run `--preview PAGE` or the
  build to see the page. This is the price of having nothing generated in git.
- **Which text wins.** 148 stub and 86 full entries are reworded or unlike their comment, and the
  report found no page stating something false. The page's text is the starting draft for those
  234, the comment for the 298 copies, and the code for the 336 with no comment. D5 requires full
  sentences, so nearly every description is rewritten once in any case.
- **Invented types.** The Lua declares none, so each type is a reading of the code. Three things
  catch a wrong one: the closed vocabulary; LuaLS over `examples/` against the meta (T-07's probe,
  `.workbench/experiments/luals-examples/`, keeps it out of CI until GMod's globals are declared and
  the meta's module tables can be classed); and a witness in jaycemod's
  harness that wraps annotated exports while the `nextsoldier` group runs and fails on a value
  whose `type ()` contradicts its tag (T-08). The witness reaches only what the tests reach and
  reports how many functions it saw. An undetermined type is written `any` and counted by
  `--report`; the count may only fall. One exception is recorded: 4005e40 raised it from 30 to 40,
  where the witness found an Order's `member` (`Staged`, `StagedAt`, `Decoy`, `Breached`, `Lead`,
  `Leave`, `Casualty`, `Seat`, `Hideout`) and `OwnedOrphan`'s `me` and `who` typed `table` while the
  tests name a member by a string. The code keeps a member as a key and compares it by identity
  alone, so `any` is what it takes. A soldier in the game is an Entity, a Player or a table; typing
  the member so would change the tests' stand-ins, which the owner's instruction of 2026-12-18 (no
  new tests and no test file changed) rules out for now. The count is 40 from that commit and may
  only fall from there.

## 3. Existing facilities

| Need | What covers it | Use |
|---|---|---|
| A contract two bodies answer | foundation's `core.port`; `lua/nextbot2/locomotion/move.lua` (the kept move) | used and extended |
| A bot player's vision | `nextbot2.vision.Vision (bot, sight)`, either body | used |
| Attention's verbs and enum | `nextbot2.body.attention` and `nb_attention`; `core.enum` | extended |
| Annotations drawn live | `nextbot2.debug`'s layers, `nav_notes`, GMod's `debugoverlay` | extended |
| Health and ammo for the monitor | `nextsoldier.host`'s `PORT` | extended |
| Registering a Rust component | the pattern of `NextBot2PathPricers001` in `nextbot2_api` | a new interface on that pattern (B8) |
| A soldier on a player | `player_beachbot` (386 lines), `nextbot2.player`'s class loader, `lua/nextbots/` | lifted |
| A document held to code | `reference_check.py`, `reference_site.py`, the pattern of `dt devtools/index` | extended |
| Type checking | LuaLS itself | used; no checker of our own is written |

## 4. Migration order

1. **Tools first** (T-01 to T-06), on the pages as they are. Nothing is contracted yet, so the
   check passes on legacy sections and the site deploys unchanged.
2. **One pilot, end to end** (D-01 for every Lua form, D-02 for Rust on the smallest page). The
   PROMPTER reads both before phase 4 opens.
3. **Batches**, each on its own branch, each leaving every section it touches contracted.
4. **Closing**: the other copies, the stale claims, and the legacy path removed from the check.

A section is legacy or contracted by its own markup, so mixed mode is supported and every commit deploys.

## 5. Part A: what is built

**B1, the core contract.** `lua/nextbot2/contract.lua` declares `CORE`, a `core.port` over: the move
intents (`FollowPath`, `ChasePath`, `PrecisePath`, `GetMove`, `StopMoving`, `IsMoving`,
`HasArrivedAt`, `DistanceTo`, `FaceTowards`), enemies and sight (`GetEnemy`, `HasEnemy`,
`CanSeeEntity`, `Vision`) and relations (`JoinFaction`, `LeaveFaction`, `GetFactions`,
`GetDisposition`). The test, `tests/nextbot2_body_contract_test.lua` in jaycemod, holds that `ENT`
and `BOT` each define every name, that a `BOT` method's parameters are the `ENT` method's with `me`
first, and that both answer alike in the cases it sets up with fakes. The failure reasons of A2
are part of the contract: a reason neither body emits (`FAIL_FELL_OFF` today) is removed from it.

The names clashed, and the PROMPTER settled it (2026-12-17). `ENT:FollowPath (goal, tolerance)`,
`ENT:ChasePath (target)` and `ENT:PrecisePath (goal)` are the older per-update calls
(`sv_locomotion.lua:586-596`); they become the kept move `(goal, how)`, as `BOT`'s are
(`base_nextbot_player.lua:483-485`), and the per-update calls stay on the locomotion object alone
(`Loco:Follow`, `Loco:Precise`). A-02 counts the callers in this addon, sandcastle and wartactics
first and changes them in the same pull requests. A first count by pattern
(`:FollowPath (`, `:ChasePath (`, `:PrecisePath (` on anything but a `loco`) found none in `lua/`,
`examples/`, sandcastle, wartactics or jaycemod's tests; A-02 repeats it by reading.

**What `b205916..544e389` already did** (another session, three commits):

- A1 is done. A bot player's path is laid to its move's tolerance each time a move is laid:
  `Path.Calibrate (moving.path, Path.Mode (move.kind), move.tolerance)`,
  `lua/nextbots/base_nextbot_player.lua:527-528`.
- A3 is done in Lua. `Path.Mode (move.kind)` gives a precise move the `precise` mode's goal
  tolerance and lookahead on the same line, and `base-nextbot-player.md` now says so. Not yet seen
  on a live server; `BOT:NewPath` still makes `Path ("follow")` (`:465`), calibrated afterwards.
- Six names arrived on both bodies at once: `CanReach`, `GetTravelDistance`, `GetReachableAreas`,
  `GetNearestReachableArea`, `GetTravelSpec` and `GetPaths` (`sv_travel.lua:23-45`,
  `base_nextbot_player.lua:562-590`), over a new module, `nextbot2.world.travel`, and
  `nextbot2.behavior.action.Paths` and `PathsOf`. They already answer alike, so the contract test
  holds them too; adding them to `CORE` beyond B1's list is a judgment call the PROMPTER may undo.
- Unchanged: A2 (`OUTCOMES`, `:462`, every failure still `FAIL_STUCK`) and A4 (`BOT:GetLinkCost`,
  `:701`; `BehaveStart` and `BehaveUpdate`, `:315-316`).
- The pilot's page, `world.md`, gained a fifth section (`nextbot2.world.travel`, line 95).
- The baseline holds: `reference_check.py` prints `the reference and the source agree` at
  `544e389`. The counts of docs-state.md are from `b205916` and are a few entries low.

**Placed on their merits.** A9 (PR #14) is rebased first, because its names land in files three
batches annotate. A7 is built, small and specified. Left out, and still listed in
`unbuilt-api.md`: A5 (water routes need a swimmer's locomotion that nothing has, and no Lua caller
reaches the refusal), A8 (`must_pass` pricing needs a search from an arbitrary point) and A10
(inspect and trace, two lines of intention on the largest stub page).

## 6. Tasks

Tests for `lua/` live in jaycemod's `tests/` (group `nextsoldier`); `LUA` below is
`.workbench/bin/check/check_lua.sh nextsoldier`, run from jaycemod with `addons/nextsoldier` at the
task's branch. `RUST` is `cargo test && cargo clippy -- -D warnings` in `native/`. `REF` is
`python3 .workbench/bin/reference_check.py && python3 .workbench/bin/reference_prose.py &&
mkdocs build --strict`. Each task ends with the
architect evaluating it against its acceptance command. Sizes: S under a day, M days, L a week.

### Phase 0: preconditions (the orchestrator)

| Id | What | State |
|---|---|---|
| P-01 | LuaJIT 2.1 installed; jaycemod, sandcastle, wartactics and foundation checked out at their `indev` and linked into `jaycemod/addons/` as symlinks (skip-worktree, never committed). | done 2026-12-17: `LUA` gives 2032 passed, 2 failed (see A-00) |
| P-02 | Both native workspaces build for linux64; `cargo test --workspace --release` passes (593 + 49 + 51). Docker runs. GMod's linux64 and win64 servers are downloading to `/home/user/.gmod/{linux,windows}` (`NEXTSOLDIER_SERVER_SO`, `NEXTSOLDIER_SERVER_DLL`). | done but for the downloads |
| P-03 | File the foundation issue for B12. Close epic #2's `actor.vision` item as overtaken (B9). | open: two links recorded in this file |
| P-04 | Decide PR #14's fate if A-01 finds the rebase larger than M: rebase or close. | open: a line in this file |
| P-05 | Agree with the other session on `indev` who holds `base_nextbot_player.lua`, `sv_travel.lua` and `world/travel.lua` while A-02 to A-05 run. | open |

The binaries unblock A-08 (the query slots and the `CKnownEntity` layout, on both engines), A-09
and T-10. A linux64 live server unblocks A-12, the live halves of A-01, A-03 and A-13, and C5's
linux64 items. A win64 live server with clients stays out of reach, so PR #14's win64 checks and
C1 remain owed.

### Phase 1: tooling (parallel with phase 3; touches `.workbench/` and the workflow only)

| Id | What | Role | Written first | Acceptance | After | Size |
|---|---|---|---|---|---|---|
| T-01 | `reference_source.py`: the Lua and Rust readers and the `Contract` types of section 2.2 | programmer | `test_reference_source.py`: one case per kind in the grammar table, and one refusal per malformed tag | the test prints `OK`; `test_reference_check.py` still `OK` | | M |
| T-02 | `reference_render.py` (contracts to Markdown), the hook's fill of `entry` and `rest` markers in `on_page_markdown`, and `reference_tool.py` with `--stub`, `--owners`, `--preview` | programmer | `test_reference_render.py`: an entry rendered, `rest` omitting placed entries, the same input giving the same text; cases in `test_reference_site.py` for a filled page still drawing its realms | both tests print `OK`; `mkdocs build --strict` passes on the untouched tree, which has no fill marker | T-01 | M |
| T-03 | `reference_check.py`: D4 on contracted sections, the marker rules, the new section kinds, `--report`; it reads no built file | programmer | cases added to `test_reference_check.py` for each numbered point of section 2.4 | `OK`; the check prints `the reference and the source agree` | T-01 | M |
| T-04 | D3: compile, names and arity for fenced blocks | programmer | cases: a block that fails to compile, a name that is no export, too many arguments, a `text` block skipped | `OK`; the check lists today's failures among the 92 blocks under a `--examples` switch that is off by default until D-13 | T-03 | M |
| T-05 | `reference_prose.py`, the D5 lint; and `.workbench/README.md` by `dt devtools/index` | programmer | `test_reference_prose.py`: one case per pattern of section 2.7 | `OK`; `dt devtools/index --check` exits 0 | | S |
| T-06 | The workflow: `native/**`, the new tools, LuaJIT, the order of section 2.4 | programmer | none (configuration) | a push to the branch runs the job green; a change to `native/src/engine/binding.rs` alone triggers it | T-02, T-03, T-05 | S |
| T-07 | `--meta`, the `on_post_build` hook writing `site/meta/`, and a probe of LuaLS over `examples/` | researcher, then programmer | the probe is an experiment, `.workbench/experiments/luals-examples/`; then a test that the meta of the pilot modules parses | `mkdocs build --strict` leaves `site/meta/nextbot2.lua`; the probe's README states whether LuaLS joins CI | D-01 | M |
| T-08 | The type witness in jaycemod's harness | programmer | a test with one export annotated wrongly on purpose, which the witness must fail | `LUA` exits 0 and prints the count of functions witnessed | D-01 | M |
| T-09 | Classify the 69 tables with methods as public or private, by whether a public `@return` or a page reaches them | researcher | none (a list, `.workbench/artifacts/api-plan/tables.md`) | the architect approves the list; it fixes D4's method count | | S |
| T-10 | Does the unbound build publish the whole `nextbot2.engine` table under the harness. If it does, a native-pass test compares the names it publishes with the reader's; if it does not, a `cargo test` walks the registration tables | researcher, then programmer | the comparison test | `LUA` or `RUST` exits 0 with the test present | T-01 | S |

### Phase 2: the pilot

| Id | What | Role | Written first | Acceptance | After | Size |
|---|---|---|---|---|---|---|
| D-01 | `nextbot2/world.md` (five sections now, `travel` and its `Queries` object among them), `nextbot2/behavior.md`, `nextbot2/host.md` contracted (about 70 entries, two objects, one port) | writer | the fill markers on the three pages, failing the check until the source is annotated | `REF` passes; `--report` shows 0 legacy sections on the three pages; `comment_only` (section 7) passes | T-01 to T-05, T-09 | M |
| D-02 | `nextsoldier/engine.md` contracted from Rust (five functions, two fields) | programmer and writer | the `rust-fn` section on the page | `REF` and `RUST` pass | T-03 | S |
| G-01 | The PROMPTER reads the pilot's pages; his edits update the profile and the lint | PROMPTER | | his word in conversation | D-01, D-02 | |

### Phase 3: Part A, the build (tests first in every task)

| Id | What | Role | Written first | Acceptance | After | Size |
|---|---|---|---|---|---|---|
| A-00 | `tests/nextbot2_native_open_test.lua:38` (jaycemod) still expects the engine to refuse linux64 and fails twice with "server.so is not loaded"; hold it to what the build does now | programmer | the test itself, corrected, failing for the right reason first | `LUA` gives 0 failed | | S |
| A-01 | A9: rebase PR #14 onto `indev` | programmer | its own tests, carried over | `LUA`, `RUST`, `REF` pass; its two live checks listed as owed | P-01 | M |
| A-02 | B1: `nextbot2.contract`; the `ENT` trio as the kept move and the per-update calls on `Loco` alone, callers counted and changed in the same pull requests (this addon, sandcastle, wartactics); the missing `BOT` names; relations on a bot player; the six spatial queries held | programmer | `nextbot2_body_contract_test.lua` | `LUA` passes with the new test in it; `check_lua.sh ws features war` passes | A-00, A-01, P-05 | M |
| A-03 | A1 and A3, built in `544e389`: what remains is to hold them. Cases in the contract test for `how.tolerance` and for a precise goal on both bodies, and one live check on linux64 of how close the engine's follower stands a player | gmod:test-engineer | the cases, which should pass as written; a case that fails is reported, and fixed only then | `LUA` passes; the live distance recorded on `base-nextbot-player.md` | A-02 | S (was M) |
| A-04 | A2 and A4: the failure reasons each body reports; `BOT:GetLinkCost`, `BehaveStart` and `BehaveUpdate`, which nothing calls, removed | programmer | cases for each reason on each body; a test that the three names are gone | `LUA` passes | A-02 | S |
| A-05 | B2: opt-in vision on `base_nextbot_player`; the four getters answer nil or false without it | programmer | cases with and without a vision | `LUA` passes | A-02 | M |
| A-06 | B3 and A6: `AttendTo`, `Disregard`, `IsAwareOf`, `AwareFor`, `SIGNIFICANCE` in both twins, feeding `look` | programmer | the twins' tests, the same cases in both passes | `LUA` and `RUST` pass | | M |
| A-07 | A7: `nb2_debug` draws live annotations | programmer | a test of the layer's model | `LUA` passes | A-01 | S |
| A-08 | B7: `ShouldAttack` and `ShouldPickUp` in the query vtable. `ShouldAttack` takes a `CKnownEntity`, whose layout no check holds, so a layout check on both engines comes first | programmer | the slot tests against the binaries | `RUST` passes with `NEXTSOLDIER_SERVER_SO` and `NEXTSOLDIER_SERVER_DLL` set; the linux64 firing seen live, the win64 one listed as owed | P-02 | M to L |
| A-09 | B8: `NextBot2Components001` in `nextbot2_api`, with a test component as its consumer | programmer | a test that registers a component and sees it answer | `RUST` passes; `NextBot2Interface001`'s layout test unchanged | P-02 | M |
| A-10 | B6: health and ammo in `TacticalMonitor` through two methods on the soldier's host port | programmer | the monitor's tests; the port's test | `LUA` and `RUST` pass | | M |
| A-11 | B9: the mutating methods of `CLuaVision` are listed; the page says read-only | researcher | none | the list is in D-12's brief | | S |
| A-12 | B4: the live probe, `.workbench/experiments/bot-player-scripted-moves/` | gmod:test-engineer | the experiment's README with its question | its README states what the engine's follower does on a ladder, a hop, a vault and a sprint jump, with the data | P-02 | M |
| A-13 | B5: `player_nextsoldier` in `lua/nextbots/`, lifted from `player_beachbot`; Wetsands' class derives from it. Of its dependencies, `WS.Feature`, `features.aiwar.*` and `npc.nextbot` stay Wetsands' | programmer, then gmod:test-engineer | `tests/nextsoldier_bot_player_test.lua`; `addons_nextsoldier_test.lua` still holds the layering | `LUA` passes; `check_lua.sh ws features` passes in jaycemod; a live 8v8 check is owed | A-02 to A-05 | L |

### Phase 4: Part B, the documentation batches

Sizes weigh a function or method as one, a constant as a quarter (docs-state §6). Every batch is
written by a writer, with a programmer for Rust, and is accepted by `REF`, `--report` showing no
legacy section on its pages, and `comment_only` on its Lua.

| Id | Pages | Weight | After |
|---|---|---|---|
| D-03 | `senses`, `extensions`, `nav-notes`, `info-annotator`, `func-nav-prerequisite`, `bots` | 70 | G-01, A-01 |
| D-04 | `nextbot2/body`, `components`, `player`'s components | 140 | G-01, A-06 |
| D-05 | `nextbot2/locomotion`, `nextsoldier/locomotion` | 110 | G-01, A-01, A-04 |
| D-06 | `debug`, `console` | 150 | G-01, A-07 |
| D-07 | `action`, `action-registry`, `npc-pathfollower`, `nextbot-cscanner` | 135 | G-01 |
| D-08 | `nextsoldier/behavior` (the soldier port, `Order`); B11's paragraph on batteries and missions | 155 | G-01 |
| D-09 | `nextsoldier/squad` | 100 | G-01 |
| D-10 | `nextsoldier/body`, `base-nextsoldier`, `nextsoldier/host`, the new bot class's page | 135 | G-01, A-10, A-13 |
| D-11 | `base-nextbot-player`, `player`, `usercmd`, `player-walker`; the NPC-only list of B1 | 120 | A-03, A-04, A-05 |
| D-12 | `nextbot2/engine`: 52 functions, the buttons, 102 handle methods | 155 | A-06, A-08, A-09, A-11, T-10 |
| D-13 | `base-nextbot2` (141 entries, the busiest files) | 150 | A-02, A-06 |
| D-14 | Getting started, the three guides, `index`: every block to D3; `--examples` turned on | 92 blocks | D-03 to D-13 |

D-03 to D-09 run in parallel once the pilot is accepted. D-10 to D-13 wait for Part A.

### Phase 5: the other copies, and closing

| Id | What | Role | Acceptance | After |
|---|---|---|---|---|
| C-01 | README: the engine table and the 22 line anchors deleted, the layout table corrected, links to the site | writer | `grep -c '#L[0-9]' README.md` prints `0` | D-12 |
| C-02 | `docs/ARCHITECTURE.md` headed as design history; the 14 stale claims of section D corrected where they stand (README, `ARCHITECTURE.md`, `batteries.md`, `gmod-player-bot.md`, `nav-annotations-plan.md`); the issue items among them (#2, jaycemod #25) listed for the orchestrator to close | writer | a script in the drift experiment finds none of the 14 quoted sentences | A-13 |
| C-03 | jaycemod: the pin bumped, `nextsoldier_index.py` and its test, the index paragraph corrected by hand | programmer (the bump is the orchestrator's) | `nextsoldier_index.py --check` exits 0; `check_lua.sh tooling` passes | D-14 |
| C-04 | The legacy path removed from the check; `status.md` reduced to what was checked live, its page lists generated from `--report` | programmer | `--report` prints `0 legacy`; `REF` passes | D-14 |

Count: 5 precondition (2 done), 10 tooling, 3 pilot, 14 build, 12 documentation and 4 closing tasks; 48 in all.

### Phase 3b: the renames (after phase 3 merges; one at a time, in this order)

| Id | What | Role | Written first | Acceptance | After | Size |
|---|---|---|---|---|---|---|
| R-01 | B13: `nextbot2.senses` becomes `nextbot2.vision`, `senses.sight` lifted onto it, the contract field `Sight` becomes `Vision` on both bodies and every class, `senses.md` becomes `vision.md` with no redirect; every caller in the four repositories changed, no alias kept | programmer | a test that `nextbot2.vision` publishes `World`, `Factions`, `Vision` and `HeardLookAt` and that `nextbot2.senses` is gone; the contract test naming `Vision` | `LUA` with `ws features war`, `REF` and `RUST` pass; no old name left outside history | phase 3 | M |
| R-03 | B15, B16, B17: the engine renames of `engine-names.md`; `player.GetNextBots (bIncludeRegularNextBots)` in place of `nextbot2.player.All`; the iterators of B17 and `nav_notes.Iterator`, the debug loops on them (B18 then put the NPCs' and the bot players' on their collections) | programmer | the registration test naming the new names and refusing the old; the iterators' tests (order, a set changed between loops, no table built by a loop); `GetNextBots`' cases | as R-01; a live probe first says how a GMod NextBot player is told from an engine bot | R-01 | L |
| R-02 | B14: `AIWAR` leaves `nextbot2.debug.model`; `GAME1`, `ADDON1` to `ADDON3` with `Claim`, `IsVacant`, `FirstVacant`, `Release`; Wetsands' overlay claims `GAME1`; NextSoldier's layer (squads, leaders, orders, the legs' mode) claims the first vacant addon slot | programmer | the slots' cases (claim, a second holder refused naming the first, the same holder replacing its claim, release); NextSoldier's layer model | as R-01 | R-03 | M |

## 7. Working beside daily commits

- A batch is a branch off `indev`, rebased before every push and at least daily, and merged within
  two days. A batch larger than that is merged page by page.
- `reference_tool.py --owners` maps each source file to its pages. Two open batches may not share
  a file; the orchestrator regroups where it shows an overlap (388 functions feed 415 page slots).
- A documentation commit changes comments in `lua/` and markers and prose in `docs/reference`,
  and nothing generated, so two batches never conflict over rendered text.
  `.workbench/bin/comment_only.py BASE..HEAD` strips comments from both sides of each Lua file,
  sets aside the spacing between its tokens (a run of `=` realigned by `lua_format.py` once a
  contract splits it), and prints `comments only` when the rest is identical. A run of constants that needs a sentence a
  name is split in a separate commit, which runs `LUA`.
- Another session is working `base_nextbot_player.lua`, `sv_travel.lua` and `world/travel.lua`
  today (P-05). A contract it changes costs a batch nothing: the page follows the source.
- The busiest files (`base_nextbot_player.lua`, `sv_locomotion.lua`, `sv_vision.lua`, `sv_model.lua`,
  `player.lua`) belong to D-11 and D-13, which come last and are merged a file at a time.

## 8. Acceptance

| Phase | Command | Expected |
|---|---|---|
| 1 | `for t in .workbench/bin/test_reference_*.py; do python3 $t; done` | `OK` from each of five files (`check`, `site`, `source`, `render`, `prose`) |
| 1 | `python3 .workbench/bin/reference_check.py` | `the reference and the source agree` |
| 2 | `python3 .workbench/bin/reference_check.py --report` | no legacy section on the four pilot pages |
| 0 | `LUA` in jaycemod | today `2032 passed, 2 failed`; after A-00, `0 failed` |
| 3 | `LUA` in jaycemod; `cargo test --workspace --release` in `native/` | exit 0, with `nextbot2_body_contract_test` among the tests run; the Rust counts no lower than 593 + 49 + 51 |
| 4 | `REF` | exit 0 after every batch |
| 5 | `python3 .workbench/bin/reference_check.py --report` | `sections: 0 legacy`, every function annotated |
| 5 | `grep -rc -- '---@param' lua \| awk -F: '{s+=$2} END {print s}'` | above 600 (597 functions carry parameters or none today) |
| 5 | `git grep -c 'Parameter \| Type' -- docs/reference \| wc -l` | `0`: no rendered table is in git |
| 5 | `mkdocs build --strict && grep -c 'class="sig"' site/nextbot2/world/index.html` | exit 0, and a count above 30 |
| 5 | in jaycemod, `.workbench/bin/check/nextsoldier_index.py --check` | exit 0 |
| whole | the `reference` workflow on `indev` | green, and the site shows a parameter table under `nextbot2.world.doors.BlockedTeam` |

## 9. Blocked, and what unblocks each

| Item | Unblocked by |
|---|---|
| C1, lag compensation | reverse engineering, perhaps a detour; a Windows `server.dll`; a live server with clients |
| C2, `OnSound` and `OnWeaponFired` from the engine | a decision to fan them out ourselves or leave hearing to the host |
| C3, events without Valve's arguments | each layout held by a check on both engines |
| C4, unbound platforms | a binding for 32-bit; more than one linux64 build read |
| C5, live checks owed | a live server; A-01, A-08 and A-13 add to this list and say so on their pages. A-01 (PR #14's parts): a NextBot2 bot end to end under parts, and a ladder or drop pair under parts (`base-nextbot2.md`, `nav-notes.md`). A-08: `ShouldAttack` and `ShouldPickUp` seen to fire on win64, as `query_smoke.lua` saw them on linux64 (`engine.md`). A-13: an 8v8 match of WetSands' `player_beachbot` on `player_nextsoldier`, and a plain `player_nextsoldier` walking on the kept move under a mode that steers it, looks and tells it its sight each look (`player-nextsoldier.md`) |
| C6, performance items | none is specified as API |
| B4's build | A-12's result |
| B6's sentries, teleporters and buffs | jaycemod #7 |
| A5, A8 | a swimmer's locomotion; a search from an arbitrary point |

## 10. Risks

- **Half-migrated and left there.** This is the likeliest end: the check carries two modes for
  good. The cheapest stopping point is the end of phase 2, with the tools, four contracted pages
  and a coherent site. Each batch after that is a stopping point of the same kind.
- **Other sessions meet the check.** A session that adds an export to a contracted section and
  does not annotate it stops the deploy. The site stays at its last good build, so the harm is a
  red branch, and the failure names the command that prints the block to paste. Three commits
  landed on this ground while the plan was being written, so this will happen.
- **The contract is invisible in review.** With nothing generated in git, a wrong description is
  seen only in the source diff or on the built site.
- **Two sessions on one body.** A-02 redefines three `ENT` names in files another session is building on; without P-05 they collide.
- **Prose at volume.** About 1,650 descriptions are rewritten by agents and read by the PROMPTER
  on the pilot alone. The lint catches mechanics and nothing of register.
- **Wrong types that pass.** An untested function's types are held by the vocabulary only.
- **Part A and the servers.** A win64 live server with clients is out of reach, so the win64
  halves of A-01 and A-08 stay owed and their pages say so.
- **B5 across three repositories.** A-13 changes this addon, sandcastle and jaycemod, after four
  other tasks. It is the task most likely to slip, and D-10's bot class page slips with it.
- **The pin.** jaycemod's index stays 64 commits stale until someone bumps the pin, which this
  plan cannot do for them. C-03 is last for that reason, and nothing else waits on it.
