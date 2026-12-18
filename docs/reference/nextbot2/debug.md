# nextbot2.debug

**Realm:** `model` is shared; `trace`, `route_record` and `subjects` are server only ·
**Source:** `lua/nextbot2/debug/`

The debug layer behind the `nb2_*` [console commands](console.md): overlays of an actor's
path, its path search's costs, its action stack, where it looks and what it sees, the live nav
annotations near it and what they brief it, plus
step tracing and path-search recording. These modules are the layer's pure rules (parsing
a command's tokens, building the lines an overlay shows, deciding what to record). You are
unlikely to call them unless you extend the layer; the hooks an actor offers the layer
(`ENT:DebugStack`, `ENT:DebugStep`, ...) are on [base_nextbot2](base-nextbot2.md#debugging).

A gamemode whose actors the engine knows only as players offers them to the layer through
the hook `NextBot2DebugBots (found)`, setting `found [ent]` to a subject (see
`nextbot2.debug.subjects`).

NextBot2 names no layer of a library above it. Four custom slots stand in their place, layers
like the others: `GAME1` is the gamemode's, and `ADDON1` to `ADDON3` are the addons'. A slot draws
nothing until a library claims it with `Claim (slot, holder, label, draw)`, on each realm: on the
server its drawer is called each tick of the layer with the players who show the slot, so it can
send them what to draw, and with an empty list while nobody shows it; on a client it is called
each frame the slot is shown, in the world pass. A library asks `FirstVacant (kind, holder)` or
`IsVacant (slot)` before it claims one. A slot held by another holder is refused, naming that
holder; the same holder claiming again replaces its own claim, so a live reload of the library is
safe, and a live reload of the layer keeps every claim (`Shared`). NextSoldier claims the first
vacant addon slot for its squads ([`nextsoldier.squad.overlay`](../nextsoldier/squad.md#nextsoldiersquadoverlay)), and
Wetsands claims `GAME1` for the AI war's overlay.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextbot2.debug.model

The layers, the filter, the selection and each superadmin's subscription, and the lines and colours
each overlay draws. The server's controller decides what to record and send by it, and a
client's view draws what it is sent.

<!-- reference: module nextbot2.debug.model lua/nextbot2/debug/model.lua -->

A library claims the first addon slot left as it loads on each realm, with a drawer for each:
the server's is called each tick with the players who show the slot and the time, so it can send
them what to draw, and a client's with nothing, each frame the slot is shown:

```lua
local Debug = nextbot2.debug.model

local Draw
if SERVER then
	Draw = function (viewers, now) print (#viewers, now) end
else
	Draw = function () print ("drawn") end
end

local slot = Debug.FirstVacant ("addon", "my_addon")
if slot then Debug.Claim (slot, "my_addon", "my addon's markers", Draw) end
```

### The custom slots

The four functions below act on `Shared`, the layer's own set of slots. A claim by a holder
that already holds the slot replaces its own, and `FirstVacant` gives a holder the slot it
already holds, so a library that claims again as it is reloaded keeps its slot.

### `nextbot2.debug.model.Claim (slot, holder, label, draw)`

<!-- reference: entry nextbot2.debug.model.Claim -->

### `nextbot2.debug.model.IsVacant (slot)`

<!-- reference: entry nextbot2.debug.model.IsVacant -->

### `nextbot2.debug.model.FirstVacant (kind, holder)`

<!-- reference: entry nextbot2.debug.model.FirstVacant -->

### `nextbot2.debug.model.Release (slot, holder)`

<!-- reference: entry nextbot2.debug.model.Release -->

### The rest of the model

What the `NOTES` layer draws of the selected actor comes from `Annotations`: the notes
[`nav_notes`](nav-notes.md) holds near it, each a sphere of its radius in its kind's colour and
dim where it binds another actor, and the nav areas its brief closes, prices by a factor or judges
into parts, each once, outlined in its first brief's colour and labelled with every brief it is
under. The model decides all of it from the map's annotator, so the view only draws; a map with
no annotator yields nothing.

The constants ending in `_BITS` are the field widths of the layer's net messages, and each
`MAX_` constant beside them the most a list of that width holds.

<!-- reference: rest nextbot2.debug.model -->

### A set of slots

A test makes its own set with `NewSlots`, so that it claims nothing of `Shared`.

<!-- reference: class nextbot2.debug.model.Slots lua/nextbot2/debug/model.lua -->

<!-- reference: rest nextbot2.debug.model.Slots -->

### A subscription

<!-- reference: class nextbot2.debug.model.Subscription lua/nextbot2/debug/model.lua -->

A superadmin's subscription is what they asked the layer for: the layers they show, their filter
and the actor they selected. The server makes one for each superadmin with `NewSubscription` the first
time they use one of the overlays' commands (`nb2_debug`, `nb2_debug_filter`, ...), and sends each only
what theirs shows.

<!-- reference: rest nextbot2.debug.model.Subscription -->

### A cost recorder

<!-- reference: class nextbot2.debug.model.CostRecorder lua/nextbot2/debug/model.lua -->

A cost recorder keeps what a watched path search paid for each area it priced, which the
`COST` layer draws. NextBot2 does not make one itself: `base_nextbot2` asks the host's
`PathDebug ()` for its `NewCostRecorder ()` (NextBot2's own is this module's) when a search is
watched for its costs and priced in Lua, and wraps the search's cost function so that each call
is recorded. A search the engine prices with no Lua a link records nothing.

<!-- reference: rest nextbot2.debug.model.CostRecorder -->

### A behaviour log

<!-- reference: class nextbot2.debug.model.BehaviorLog lua/nextbot2/debug/model.lua -->

A behaviour log is the watcher of one actor's behaviour, which the `BEHAVIOR` layer and
`nb2_behavior_print` read. The server makes one with `NewBehaviorLog` when a superadmin watches the
actor's behaviour, hands it to the actor's subject (`Watch (log)`), and lets it go once nobody
watches.

<!-- reference: rest nextbot2.debug.model.BehaviorLog -->

## nextbot2.debug.trace

The rules of the step-tracing commands (`nb2_select`, `nb2_track`, `nb2_watch`,
`nb2_report`, `nb2_probe`). A *step* is one thing an actor did, as `ENT:DebugStep` reports it:
`{ t, component, kind, detail }`.

<!-- reference: module nextbot2.debug.trace lua/nextbot2/debug/trace.lua -->

A watch names a component and a kind of step. The start of a component's name, in lower case,
names the first in `COMPONENTS`' order that begins with it:

```lua
local Trace = nextbot2.debug.trace

local watch = Trace.ParseWatch ({ "loco", "stuck" })
print (Trace.Matches (watch, { component = "locomotion", kind = "stuck" })) -- true
```

<!-- reference: rest nextbot2.debug.trace -->

### A session

<!-- reference: class nextbot2.debug.trace.Session lua/nextbot2/debug/trace.lua -->

A session is one superadmin's tracing, or the console's: the server makes one with `NewSession` the
first time they use a tracing command, and each step an actor reports passes through it.

<!-- reference: rest nextbot2.debug.trace.Session -->

## nextbot2.debug.route_record

Records `base_nextbot2`'s path searches as the server ran them (`nb2_routes`), so that they
can be replayed outside the game. A record is `{ map, searches }`.

<!-- reference: module nextbot2.debug.route_record lua/nextbot2/debug/route_record.lua -->

`nb2_routes dump` writes a record under `garrysmod/data/nextbot2/routes/`. Read back, each
search is replayed and held to what the engine did:

```lua
local Record = nextbot2.debug.route_record

local function Check (bytes)
	for _, search in ipairs (Record.Read (bytes).searches) do
		local same, why = Record.Matches (search, Record.Replay (search))
		if not same then print (search.bot.class, why) end
	end
end
```

<!-- reference: rest nextbot2.debug.route_record -->

## nextbot2.debug.subjects

What the debug layer shows of an actor, whatever runs it: its *subject*. The layer makes one for
each actor of its own, a `base_nextbot2` entity or a bot player NextBot2 drives. A gamemode whose
actors the engine knows only as players offers them through the hook `NextBot2DebugBots (found)`,
setting `found [ent]` to a subject of its own.

<!-- reference: module nextbot2.debug.subjects lua/nextbot2/debug/subjects.lua -->

```lua
local Subjects = nextbot2.debug.subjects

local subject = {}
function subject:Stack () return "my_bot", {} end
function subject:Watch (log) end
function subject:PathWatch (watch) end
function subject:Vision () return nil end
function subject:GetVisionParameters () return nil end
function subject:Look () return nil end

hook.Add ("NextBot2DebugBots", "my_mode", function (found)
	for _, ply in ipairs (player.GetBots ()) do found [ply] = Subjects.SUBJECT:Check (subject) end
end)
```

<!-- reference: rest nextbot2.debug.subjects -->

### The subject port

A subject answers each of these, `self` the subject.

<!-- reference: port nextbot2.debug.subjects.SUBJECT lua/nextbot2/debug/subjects.lua -->

<!-- reference: rest nextbot2.debug.subjects.SUBJECT -->
