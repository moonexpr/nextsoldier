# nextbot2.debug

**Realm:** `model` is shared; `trace`, `route_record` and `subjects` are server only ·
**Source:** `lua/nextbot2/debug/`

The debug layer behind the `nb2_*` [console commands](console.md): overlays of a bot's
path, its path search's costs, its action stack, where it looks and what it sees, the live nav
annotations near it and what they brief it, plus
step tracing and path-search recording. These modules are the layer's pure rules (parsing
a command's tokens, building the lines an overlay shows, deciding what to record). You are
unlikely to call them unless you extend the layer; the hooks a bot offers the layer
(`ENT:DebugStack`, `ENT:DebugStep`, ...) are on [base_nextbot2](base-nextbot2.md#debugging).

A gamemode whose bots the engine knows only as players offers them to the layer through
the hook `NextBot2DebugBots (found)`, setting `found [ent]` to a subject (see
`nextbot2.debug.subjects`).

NextBot2 names no layer of a library above it. Four custom slots stand in their place, layers
like the others: `GAME1` is the gamemode's, and `ADDON1` to `ADDON3` are the addons'. A slot draws
nothing until a library claims it with `Claim (slot, holder, label, draw)`, on each realm: on the
server its drawer is called each tick of the layer with the players who show the slot, so it can
send them what to draw, and on a client it is called each frame the slot is shown, in the world
pass. A library asks `FirstVacant (kind, holder)` or `IsVacant (slot)` before it claims one. A slot
held by another holder is refused, naming that holder; the same holder claiming again replaces
its own claim, so a live reload of the library is safe, and a live reload of the layer keeps every
claim (`Shared`). NextSoldier claims the first vacant addon slot for its
squads ([`nextsoldier.squad.overlay`](../nextsoldier/squad.md#nextsoldiersquadoverlay)), and
Wetsands claims `GAME1` for the AI war's overlay.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet. Where a constant has
    no comment in the source, its description is read from its name and its neighbours and
    says so.

## nextbot2.debug.model

<!-- reference: module nextbot2.debug.model lua/nextbot2/debug/model.lua -->

### Layers, filters and selection

| Name | What |
|---|---|
| `PATH` | The layer showing the computed path by move type, its cost and timing |
| `COST` | The layer showing every area the search considered, by cost so far |
| `BEHAVIOR` | The layer showing the action stack and its recent changes |
| `LOOK_AT` | The layer showing its attention's focus |
| `VISION` | The layer showing its field of view, what is in sight, and its enemy |
| `NAV` | The layer showing nav areas near the bot |
| `NOTES` | The layer showing the live nav annotations near the selected bot, and what they brief it |
| `GAME1` | The gamemode's custom slot |
| `ADDON1` | An addon's custom slot, the first |
| `ADDON2` | An addon's custom slot, the second |
| `ADDON3` | An addon's custom slot, the third |
| `SLOTS` | The custom slots, in order |
| `SLOT_KINDS` | Each custom slot's kind: `"game"` for the gamemode's, `"addon"` for an addon's |
| `MARKS` | The layer marking each time the system stepped in on the bot's movement |
| `LAYERS` | The layers, in order |
| `ALL_TOKEN` | A token meaning every layer |
| `ALL_SHORTHAND` | `*`, the same |
| `OFF_TOKEN` | A token meaning no layer |
| `HELP_TOKEN` | The token that asks `nb2_debug` for its help, the claimed slots and their labels among it |
| `ParseLayers (current, tokens)` | The layers after an `nb2_debug` command: no token turns all off; `HELP`, the whole word, toggles nothing; a layer's name or any prefix of it toggles it. Returns the new set, the tokens that named no layer, and whether `HELP` was among them |
| `LayerNames (layers)` | The layers that are on, in `LAYERS`' order |
| `DescribeLayers (layers)` | The layers that are on, as text (read from its name) |
| `NewFilter ()` | Makes an empty filter |
| `ParseFilter (current, tokens)` | No token clears the filter; otherwise each token is added: a positive integer as an entity index, anything else as a name |
| `FilterMatches (filter, bot)` | Whether a bot passes the filter; an empty filter matches every bot |
| `DescribeFilter (filter)` | The filter as text (read from its name) |
| `ParseIndex (tokens)` | The entity index a command's first token names: `nil` without one, `NO_SELECTION` for 0 |
| `BotAt (bots, index)` | The bot with this entity index, or `nil` |
| `SELECT_MIN_DOT` | Picking by crosshair: within this cosine of it |
| `Pick (eye, forward, candidates)` | The nearest live candidate within the crosshair's cone, or `nil` |
| `Subscription` | The class of an admin's subscription: its layers, filter and selection |
| `NewSubscription ()` | Makes a subscription |
| `PathWatch (subscriptions, bot)` | What to record of a bot's path searches: `nil` when no subscription wants it, else `{ costs }` |
| `WatchesLookAt (subscriptions, bot)` | Whether some subscription shows the bot's `LOOK_AT` (read from its name) |
| `WatchesVision (subscriptions, bot)` | Whether some subscription shows the bot's `VISION` (read from its name) |
| `WatchesBehavior (subscriptions, bot)` | Whether some subscription shows the bot's `BEHAVIOR` |

### Custom slots

| Name | What |
|---|---|
| `Slots` | The class of a set of custom slots and their claims |
| `NewSlots ()` | Makes a set of custom slots, every one vacant |
| `Shared` | The layer's own set of slots, which the libraries above it claim from. A live reload of the file keeps it, so every claim on it stays |
| `Claim (slot, holder, label, draw)` | Claims one of the layer's slots for a holder, its label shown by `nb2_debug HELP` and its drawer called from then on. A slot held by another holder, or an unknown slot, is refused |
| `IsVacant (slot)` | Whether one of the layer's slots is free, and its holder when it is not |
| `FirstVacant (kind, holder)` | The layer's first free slot of a kind (`"game"` or `"addon"`), or the one the holder already holds of it; `nil` when none is left |
| `Release (slot, holder)` | Frees one of the layer's slots; another holder's release is refused, naming the holder |
| `Claims ()` | The layer's claims in `SLOTS`' order, each `{ slot, holder, label, draw }` |
| `Help ()` | What `nb2_debug HELP` prints: every layer, then each claimed slot with its label |
| `CommandHelp ()` | The help the engine shows for `nb2_debug`. The engine keeps a command's help from its first registration, so this one names no claim and points to `nb2_debug HELP` for them |

### Marks

| Name | What |
|---|---|
| `MARK_RECOVERED` | A mark's kind: the bot was recovered |
| `MARK_HOP` | A mark's kind: it hopped |
| `MARK_SIDESTEP` | A mark's kind: it was sent aside |
| `MARK_REPATH` | A mark's kind: its path was planned again |
| `MARK_PASS` | A mark's kind (read from its name) |
| `MARK_DETOUR` | A mark's kind (read from its name) |
| `MARK_GAVE_UP` | A mark's kind (read from its name) |
| `MARK_DOOR` | A mark's kind (read from its name) |
| `MARK_CART` | A mark's kind (read from its name) |
| `MARK_KINDS` | The kinds of mark |
| `MARK_SECONDS` | How long a mark stays drawn, fading out |
| `MarkLabel (kind)` | A kind's label |
| `MarkLine (mark)` | A mark's line: `"#195 RECOVERED: stranded"` for `{ index, kind, detail }` |
| `MarkAlpha (age)` | How opaque a mark `age` seconds old is drawn; `nil` once gone |

### Vision and cost overlays

| Name | What |
|---|---|
| `FIELD_OF_VIEW` | The native vision's field of view, used where a class sets none |
| `NOTICE_NEAR` | The native vision's notice range, used where a class sets none |
| `CONE_LENGTH` | How long the field-of-view cone is drawn (read from its name) |
| `SIGHTINGS_RADIUS` | The radius within which what is in sight is shown (read from its name) |
| `GetVisionCone (overrides)` | A bot's field of view and notice, drawn as its cone: those of `overrides` (what its subject's `GetVisionParameters ()` answers) where set, else the native vision's |
| `ConeEdges (eyes, yaw, fov, length)` | The ends of a field of view's two edges from `eyes` |
| `CostRecorder` | The class of a path search's cost recorder |
| `NewCostRecorder ()` | Makes one. What a host's `PathDebug ()` object must offer |
| `Decimate (explored, keepIds, limit)` | At most `limit` of the explored areas: the path's own, then an even spread over the rest. Returns the kept areas and how many were dropped |
| `COST_RAMP` | The cost colours, cheapest to dearest: blue, cyan, green, yellow |
| `IMPASSABLE_COLOR` | Red, for an impassable area |
| `CostRange (areas)` | The lowest and highest cost of the passable areas |
| `CostColor (cost, lo, hi)` | `r, g, b` for a cost within `lo..hi` |

### Annotations

What the `NOTES` layer draws of the selected bot: the notes [`nav_notes`](nav-notes.md) holds near
it, each a sphere of its radius in its kind's colour and dim where it binds another bot, and the
nav areas its brief closes, prices by a factor or judges into parts, each once, outlined in its
first brief's colour and labelled with every brief it is under. The
model decides all of it from the map's annotator, so the view only draws; a map with no
annotator yields nothing.

| Name | What |
|---|---|
| `NOTES_RADIUS` | How far round the selected bot the layer looks, for notes and briefed areas alike |
| `MAX_NOTES` | The most notes the layer yields, the nearest |
| `MAX_BRIEFED_AREAS` | The most briefed areas the layer yields, the nearest |
| `BRIEF_CLOSED` | Why a briefed area is drawn: closed to the bot |
| `BRIEF_FACTOR` | Why a briefed area is drawn: its cost multiplied by a factor |
| `BRIEF_PARTS` | Why a briefed area is drawn: judged into the parts the props on it leave |
| `NOTE_COLORS` | Each annotation kind's colour |
| `BRIEF_COLORS` | Each brief's colour |
| `Annotations (annotator, bot, origin, radius, centerOf, now)` | The notes within `radius` of the bot, nearest first, each with whether it binds it, and the areas within `radius` its brief names; `nil` with no annotator |
| `NoteLabel (note)` | A note's label: its kind, factor, radius and name, whom it binds, whether it binds the bot, and its life left |
| `BriefLabel (area)` | A briefed area's label: its id and every brief it is under, as `#5 closed, parts` |

### Wire sizes

Field widths of the layer's net messages, and the most a list of each width holds.

| Name | What |
|---|---|
| `INDEX_BITS` | Bits of an entity index |
| `NO_SELECTION` | The index meaning no bot is selected |
| `LAYER_COUNT_BITS` | Bits of a count of layers |
| `POINT_COUNT_BITS` | Bits of a count of path points |
| `MOVE_BITS` | Bits of a move type |
| `AREA_COUNT_BITS` | Bits of a count of areas |
| `TOTAL_BITS` | Bits of a total (read from its name) |
| `AREA_ID_BITS` | Bits of a nav area id |
| `NPC_COUNT_BITS` | Bits of a count of bots |
| `LINE_COUNT_BITS` | Bits of a count of text lines |
| `ATTRIBUTE_COUNT_BITS` | Bits of a count of area attributes |
| `CORNER_COUNT_BITS` | Bits of a count of corners |
| `MAX_POINTS` | The most path points sent |
| `MAX_NPCS` | The most bots sent |
| `MAX_LINES` | The most lines sent |
| `NET_BUDGET_BYTES` | The size a snapshot must fit: one net message |
| `COST_AREA_BYTES` | The size of one area on the wire |
| `MAX_COST_AREAS` | The most cost areas a snapshot carries |

### Paths

| Name | What |
|---|---|
| `SOURCE_ENGINE` | A path report's source: the engine's search |
| `SOURCE_ROUTE` | A path report's source: a Lua route search |
| `SEGMENT_ON_GROUND` | A path segment's type, as GMod's path segments carry it |
| `SEGMENT_DROP_DOWN` | A path segment's type |
| `SEGMENT_CLIMB_UP` | A path segment's type |
| `SEGMENT_JUMP_OVER_GAP` | A path segment's type |
| `SEGMENT_LADDER_UP` | A path segment's type |
| `SEGMENT_LADDER_DOWN` | A path segment's type |
| `MOVE_GROUND` | A move type the PATH layer colours |
| `MOVE_DROP` | A move type |
| `MOVE_CLIMB` | A move type |
| `MOVE_JUMP` | A move type |
| `MOVE_LADDER` | A move type |
| `MOVE_NAMES` | The move types' names |
| `MOVE_COLORS` | The move types' colours, the engine's own `Path::Draw` colours |
| `MoveOfSegment (segmentType)` | The move type of a path segment type |
| `IsVector (v)` | Whether `v` is a position: a `{ x, y, z }` table or an engine Vector |
| `NewPathReport (fields)` | Makes a path report from its reporter's fields; a missing or ill-typed field is an error |
| `PathLines (report, now)` | The PATH layer's lines for a report |

### Behaviour

| Name | What |
|---|---|
| `BEHAVIOR_LOG_SIZE` | How many entries a behaviour log keeps (read from its name) |
| `RESULT_NAMES` | The names of an action's result types |
| `BehaviorLog` | The class of a behaviour log |
| `NewBehaviorLog (clock, capacity)` | Makes one; `clock:Now ()` stamps each entry |
| `BehaviorLines (name, frames, entries, now)` | The BEHAVIOR layer's lines: the behaviour's name, its stack indented by depth, then the log's entries with how long ago each was |
| `EMPTY_STACK` | What is shown for a bot running nothing (read from its name) |
| `Obn (frames)` | One of the two notations `nb2_behavior_print` writes a stack in. Which is which was not determined |
| `Tdbn (frames)` | The other notation; it leaves passthrough monitors out |
| `UNWATCHED` | The text shown where recent changes would be, when nobody watches the behaviour |
| `BehaviorReport (title, name, frames, entries, now)` | `nb2_behavior_print`'s lines |

### Nav areas and dumps

| Name | What |
|---|---|
| `NAV_RADIUS` | How far from the bot nav areas are shown (read from its name) |
| `MAX_NAV_AREAS` | The most nav areas shown |
| `NearestFirst (items, limit)` | The first `limit` items by distance |
| `NavLabel (id, attributes)` | An area's label: its id, then its attributes' names |
| `DUMP_DIR` | The folder `nb2_dump` writes to (read from its name) |
| `DumpPath (map, entIndex, stamp)` | The file a dump is written to (read from its name) |
| `DumpDocument (npc, report)` | A dump's contents. `npc` is `{ map, index, class, variant }` |

## nextbot2.debug.trace

The rules of the step-tracing commands (`nb2_select`, `nb2_track`, `nb2_watch`,
`nb2_report`, `nb2_probe`). A *step* is one thing a bot did, as `ENT:DebugStep` reports it:
`{ t, component, kind, detail }`.

<!-- reference: module nextbot2.debug.trace lua/nextbot2/debug/trace.lua -->

| Name | What |
|---|---|
| `COMPONENTS` | The components a step can be of: behavior, vision, locomotion, body |
| `STEP_CAP` | The steps one bot's buffer keeps; the oldest are dropped past it |
| `RECENT` | The last steps an alert keeps of its bot |
| `ANY` | `"*"`: any kind, or any detail, in a watch |
| `ParseSelection (tokens)` | A selection: nothing (the aimed bot's), an entity index, a class, or `"all"`; or `nil` and why |
| `Selects (selection, bot)` | Whether a selection includes a bot |
| `DescribeSelection (selection)` | A selection as text |
| `PROBE_USAGE` | `nb2_probe`'s usage text (read from its name) |
| `ParseProbe (tokens)` | What a probe walks: `{ kind = "points", points }` or `{ kind = "path" }`; else `nil` and why |
| `ParseComponents (tokens)` | A set of components (all when none is named; a prefix names one), or `nil` and the unknown token |
| `ParseWatch (tokens)` | A watch: `{ component, kind, pattern }`, or `nil` and why |
| `Matches (watch, step)` | Whether a step matches a watch |
| `ParseStatePath (text)` | A path into a bot's `self.state` (`"loco.motion.climb"`), or `nil` |
| `StackSteps (before, after)` | The behaviour steps between two action stacks, for a binary without `engine.SetActionObserver` |
| `ObservedStep (event, name, reason, other)` | The behaviour step for what the engine tells `engine.SetActionObserver`'s observer |
| `Session` | The class of a session: one admin's selection, tracking, watches and what they recorded |
| `NewSession (cap)` | Makes a session |
| `REPORT_KEY` | A key used by reports. Its use was not determined |
| `Report (session, options)` | The play-by-play, as lines. `options`: `{ map, now, seconds, names }` |
| `ReportJson (session, options)` | One step a line, as JSON |

## nextbot2.debug.route_record

Records `base_nextbot2`'s path searches as the server ran them (`nb2_routes`), so that they
can be replayed outside the game. A record is `{ map, searches }`.

<!-- reference: module nextbot2.debug.route_record lua/nextbot2/debug/route_record.lua -->

| Name | What |
|---|---|
| `FORMAT` | The format name a written record carries |
| `VERSION` | The format's version |
| `New (map)` | Makes a record |
| `Add (record, search)` | Adds a search to a record |
| `NewSearch (fields)` | Makes a search to record into, from `{ t, bot, strategy, start, goal, goalPos }` |
| `Area (search, id, centre, blocked, neighbors)` | Records an area the search met |
| `Price (search, to, from, soFar, cost)` | Records a price the cost function answered |
| `RouteOf (areaIds)` | The route: each run of one area folded to one |
| `Finish (search, found, areaIds)` | Records the search's result |
| `Write (record)` | The record as bytes |
| `Read (bytes)` | A record from bytes; refuses another format or version |
| `Replay (search)` | Replays a search from its recorded prices: `{ found, route, asked, stray }` |
| `Matches (search, replayed)` | Whether a search and its replay did the same, and why not |

## nextbot2.debug.subjects

What the debug layer shows of a bot, whatever runs it: its *subject*.

<!-- reference: module nextbot2.debug.subjects lua/nextbot2/debug/subjects.lua -->

| Name | What |
|---|---|
| `SUBJECT` | The port a subject answers: `Stack ()`, `Watch (log)`, `PathWatch (watch)`, `Vision ()`, `GetVisionParameters ()`, `Look ()`. `Vision ()` is its vision itself; `GetVisionParameters ()` the keys its vision is made with (reaction, range, field of view, notice), or `nil` |
| `Of (ent, inputController)` | The subject of a bot: from its input controller when it has one, else from its entity |
| `Collect (own, offered, inputControllerOf)` | Entity → subject, for the layer's own bots and those a host offered through `NextBot2DebugBots` |
