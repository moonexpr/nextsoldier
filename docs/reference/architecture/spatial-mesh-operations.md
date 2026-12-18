# Spatial operations on the nav mesh

This page is about how an actor asks the nav mesh things, and why the answers come from where they
do. It assumes you have read [Getting Started](../getting-started/index.md). It does not repeat
any function's contract; those are on the libraries' pages, linked where each part comes up:
[navmesh and Path additions](../nextbot2/extensions.md), [nav_notes](../nextbot2/nav-notes.md),
[nextbot2.world](../nextbot2/world.md), [info_annotator](../nextbot2/info-annotator.md),
[func_nav_prerequisite](../nextbot2/func-nav-prerequisite.md) and the guide
[Shaping routes](../guides/route-costs.md).

Statements below come from reading the code on disk, the tree at the tip of `indev` (`ac3093c`). Where a claim is my reading
and not something the code says outright, it is marked *inference*; `[VERIFY]` marks what I could
not settle from this repository.

## The one idea

The engine owns the mesh. Areas, their links, ladders, visibility sets and the A* search
(`NavAreaBuildPath`) are GMod's, and NextBot2 does not keep a second copy of any of them in Lua.
What NextBot2 adds is knowledge the mesh lacks, handed to the engine's search as plain tables the
price of each link reads:

| Added knowledge | Held as | Read by the price as |
|---|---|---|
| Sprint jumps laid between two areas | `links[fromId][toId] = true` in `lua/nextbot2/extensions/navmesh.lua` | `spec.sprints` |
| What the map's annotations say binds this actor | `{ closed, factors, must, parts }` from `lua/includes/modules/nav_notes.lua` | `spec.annotations` (closed and factors only) |
| Whether the body's hull fits an area and a link | a verdict memo in the binary (`native/src/nb_locomotion/clearance.rs`) | `spec.clearance` |
| Tops a body goes round, not over | `passBeside[areaId]` | `spec.passBeside` |

Everything else on this page is one of two things: a question about *where* (which area is under
this point, which areas touch this volume) or a question about *how far and which way* (a priced
search). Exposure and retreat are the two places where Lua plans over the mesh itself, and they
are the exceptions the rest of the design explains.

The rule for which language runs an operation is frequency. A price is asked for every link a
search expands, so it is Rust. A drop of an annotation happens a few times a minute, so it is Lua.
The things that need the engine's memory and that the binary could not read safely stay in Lua
(the search's parent chain, see [Parts](#the-props-parts)).

## Finding areas

Every "where" question is GMod's `navmesh` library, called from Lua. This tree implements none of
the lookups; it chooses how far to reach.

| Question | Call | Reach, and who asks |
|---|---|---|
| The area under or beside a point | `navmesh.GetNearestNavArea (p, false, reach, false, true)` | 128 for spatial queries (`AREA_REACH` in `lua/nextbot2/world/travel.lua`), 120 for exposure, 200 for a goal's area after a failed search (`GOAL_AREA_REACH`), 128 before a search is tried at all (`Pursuit.GOAL_SNAP`) |
| The areas within a radius of a point | `navmesh.Find (pos, radius, radius, radius)` | `info_annotator`, when a note is dropped |
| The areas in a box | `navmesh.FindInBox (mins, maxs)` | `func_nav_prerequisite` |
| Every area | `navmesh.GetAllNavAreas ()` | the clearance memo, and the mesh's small tops (`sv_jumps.lua`) |
| One area by id | `navmesh.GetNavAreaByID (id)` | the ports below, the debugger |

Three things follow from this and are easy to miss.

**There is more than one answer to "which area is the bot in".** The engine's search starts from
the actor's last known area (`m_lastNavArea`), which the engine updates only while the actor stands on
the ground within reach of an area. An actor swimming or carried off the mesh keeps the one it left.
`native/src/nb_locomotion/path_start.rs` replaces it with the nearest area for the length of one
search when it is stale. Spatial queries (`CanReach` and the rest) start from
`GetNearestNavArea`'s answer instead, and exposure from its own. Three questions, three code paths,
which agree wherever the actor stands plainly on the floor and can differ at the edges.

**Annotations bind areas, found once.** A note's areas are looked up when it is dropped and kept as
ids (`Set:Drop` in `nav_notes.lua`). A mesh changed afterwards (areas added, split or removed) is
not seen by notes already dropped. *Inference:* a long-lived note over a mesh that is regenerated
at runtime would point at ids that no longer mean the same place; nothing in the tree revisits
them. How `navmesh.Find` measures "within radius" (to an area's centre, or its nearest point) and
what the two vertical arguments mean at the same value is GMod's, and the code passes the radius
three times. `[VERIFY: navmesh.Find's distance rule, which decides whether a big area is bound by a small note that only grazes it]`

**The granularity of every area query is the area.** A note closes the whole area that Find
returned, not the part of it in the sphere. A mesh with large areas is coarse to annotate, and no
code on this page refines that.

The mesh's complexity for these lookups is the engine's, not this tree's. I have not measured it,
and [PERFORMANCE.md](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md) does not either.

## Links: floors, ladders, gaps

The engine's search expands, from an area, the floor links in the order north, east, south, west;
each ladder up's top areas (forward, left and right, never the one behind); and each ladder down's
bottom area. `CNavArea:GetSearchNeighbors` in `lua/nextbot2/extensions/nav_area.lua` is a Lua
mirror of that order, copied from the SDK's `nav_pathfind.h` and with elevators left out because
GMod does not expose them. The mirror is used for one thing only: the route recorder, which logs
what a search read so the debugger can show it (`sv_locomotion.lua`, `RouteRecording`). No search
runs on it.

That makes three definitions of "connected" in this tree, deliberately different:

| Who | What it follows | Why |
|---|---|---|
| The engine's search (`engine.ComputePath`, `Path:Compute`) | floor links and ladders; a laid sprint jump is one of the floor links, gated by the price (below) | it is the real route |
| The native walk, `engine.Travel`, behind `CanReach`, `GetTravelDistance` and the rest | floor links only; a ladder is not walked | it reads an area's connections by their sides, as the hull's clearance does (`path_compute_bind.rs`) |
| The Lua retreat planner (`navmesh_port`'s `Neighbors`) | `GetAdjacentAreas`: outgoing floor links | the code does not say; it is the one neighbour call the port needs |

The second row is a stated limit, not an accident: [nextbot2.world](../nextbot2/world.md#limits)
lists it, and `CanReach` answers `false` where a ladder is the only way while the path search finds
one. The reason in the third row is not stated anywhere; I only observe what `navmesh_port` calls.

**Sprint jumps** are links that only a body able to sprint-jump may use. `navmesh.LaySprintJump`
keeps one by the two areas it joins, with its flight, and mirrors the pair into the plain `links`
table so that a price reads it with no call. The engine's search only expands links the mesh holds
and the price here only refuses, so the connection itself must already be in the mesh and the
table marks which connections need the jump. *Inference from the two halves; no code here creates
the connection.* Nothing in this repository lays a jump either: the only definition is the one in
`navmesh.lua`, and [`docs/layout-and-debugger-plan.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/layout-and-debugger-plan.md) plans the generator. Whoever lays them (a
mesh generator, a gamemode's pass) calls it.

Whether a given actor *makes* a laid jump depends on its run speed, jump height and gravity, so the
verdict is per actor, asked once per pair and remembered (`Jumps.SprintTold`). The memo is keyed by
those three numbers and by `navmesh.GetSprintGeneration ()`, so clearing the jumps drops every
actor's verdicts at once and an actor whose jump height changes starts afresh. In the price, a laid
jump the actor cannot make is refused outright (`-1`), not merely priced high, so a route never
leads an actor to a gap it cannot cross. A laid jump the actor can make costs the ordinary link length.

**Ladders** are geometry, not cost, once the path is laid. `CNavLadder:GetClimbPoints` and
`CNavArea:GetLandingNear` in `nav_ladder.lua` and `nav_area.lua` give the four points a climb
passes, held a standoff off the wall; `Loco:ClimbPathLadder` runs the curve through them. They are
read when a climb begins, not by any search.

## Search and pricing

A path is the engine's A*. It calls a cost for every area-to-area link it expands, with the area
entered, the area left, the ladder if any, and the link's length, and takes back the cumulative
cost or a number below zero for "not through here". That one function is everything an actor's
character contributes to a route: NextBot2's side is *what the function answers*.

The function exists twice, and the second is the first's oracle:

- `PricedInLua` in `lua/entities/base_nextbot2/locomotion/sv_model.lua`: the Lua twin, which
  `Path:Compute` can take as a generator.
- `native/src/nb_locomotion/path_cost.rs` and `path_cost_bind.rs` (`nextbot2.locomotion.path_cost`),
  and `path_compute_bind.rs` (`engine.ComputePath`): the same rules in Rust, with the engine's
  areas read as fields so that no Lua runs per link.

Both read one spec, the table `ENT:GetPathCostSpec` builds. The twin's order of questions is the
specification, and I give it because the order is where the edge cases live:

1. Past `links` links priced already: refuse. Past `bound` already spent: refuse.
2. Props' parts, if told: refuse a move the parts do not admit.
3. A registered pricer, if the spec names one: refuse a closed area, an `uncrossable` floor link
   or a hull that does not fit; otherwise the pricer prices the step.
4. Otherwise the base rule: a hull that does not fit; a rise the body cannot walk (unless the area
   is a small top it goes round, which adds the way round's length); a laid sprint jump it cannot
   make; an area the annotations close; a class's `extra` that is below zero.
5. The price: `soFar + (link + round + extra) * factor`.

The factor scales *the step*, never what was already spent. That is why an `avoid_pass` of 8 makes
a 100-unit corridor cost 800 and not the whole route up to it eight times over. The pricer path
does the same by `price_link`. The header of `path_cost.rs` says LuaJIT tests hold the native price
to its twin; `tests/` in this tree holds no such test (see the last section), and `path_cost.rs`
carries thirteen Rust unit tests of its own.

### Which side runs a search, and why

`ComputePath` in `sv_locomotion.lua` picks. The engine's own search runs priced by Rust
(`engine.ComputePath`) unless any of these holds, and then `Path:Compute` runs with the Lua
generator:

- `engine.ComputePath` is not bound (a build whose layout the binary could not verify; the
  reason is in `nextbot2.engine.ComputePathRefused`);
- the class defines `GetLinkCost` (it prices in Lua, so `GetNativePathSpec` gives none);
- the props' parts are told (see below);
- a debugger watches the costs, or a route recorder wants every link.

A bot player has no Lua twin to fall back on: `Path.ComputeBudgeted` raises an error where
`engine.ComputePath` is missing, and the native compute refuses a spec with `parts`, so props'
parts reach `base_nextbot2` only. The measured payoff is in [PERFORMANCE.md](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md) §3.2: on gm_construct under Wine, a full-mesh search
cost 112 ms with a hull trace per link, 0.82 ms priced by the Lua twin with verdicts kept, and
0.27 ms by `engine.ComputePath`; the engine's own default cost takes 0.12 ms. These are the
document's numbers from one map on one server build, not something I re-ran. The class that adds
a Lua `GetLinkCost` gives all of that back, and the cost is a function of how many links it
expands, not of the route's length.

How the engine comes to ask Rust is each build's own and fragile, and the code says so: on
Windows `Path::Compute` takes any `IPathCost` and is called with ours; on linux64 GCC inlined it,
so the binary writes its operator into the one slot of the cost object's vtable for as long as the
binding is open, and every other caller goes on to GMod's operator
(`native/src/nb_locomotion/path_compute_linux64.rs`). A GMod update that moves what is read
refuses the binding of `ComputePath` alone; it does not call a stale address. The Lua twin is the
fallback, and the reason the twin is kept.

### What bounds a search

A search can be a whole-mesh search, so it is bounded three ways, none of them in the engine:

| Bound | Where | Value |
|---|---|---|
| Cost | `Pursuit.SearchBound` | `max (4096, 4 * straight distance)` |
| Links priced | `nextbot2_path_links` | 3000; past it every link is refused and the path is made to the area nearest the goal reached |
| Searches per tick | `nextbot2_path_budget_ms` through `Path.ComputeBudgeted` | 2 ms spent per tick across all actors; a search starts while the tick has spent less, so the first always runs |

The hull's verdicts are a fourth budget, `nextbot2_clearance_ms` (2 ms a tick), but it is spent
outside any search: the search never sweeps, it reads the memo, and a move not yet measured *fits*
and is queued for measuring. Consequence worth knowing: a route is correct about hulls only as far
as the memo is warm (`clearance:IsWarm ()`).

Two interactions of these bounds with annotations come straight from the order of the price.
Neither is in the code's comments, and I have not seen either live; both are *inferences*.

- **A factor can push a near goal over the cost bound.** `bound` is compared with the cumulative
  cost, which includes factors. A 600-unit route through an `avoid_pass` of 8 costs about 4800,
  past the 4096 floor of the bound, so the search refuses the route although the goal is
  close and the detour may be long or absent. Where an `avoid_pass` is meant to be a preference,
  its factor times the stretch it covers has to stay under the bound; where the way must be shut,
  use `no_pass`. A `prefer_pass` goes the other way and widens the room.
- **A factor under 1 may cost optimality.** A* is exact only while the heuristic never exceeds the
  true remaining cost. A `prefer_pass` of 8 prices a step at an eighth of its length, which is
  below the straight-line distance the engine's heuristic uses
  *(inference: `nav_pathfind.h` uses the straight distance from an area to the goal, as
  [PERFORMANCE.md](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md)'s links to it suggest)*. Then the search may return a route that is cheap by its
  own price and not the cheapest. The code itself documents a symptom: under the props' parts a
  later, cheaper parent of an area "can break a route already built through it" (`sv_model.lua`).
  `[VERIFY: NavAreaBuildPath's heuristic and whether it reopens a closed area on a cheaper parent; neither is on disk]`

### The unreachable goal

Nothing about a search is cheap when its goal cannot be reached: it expands everything reachable
within its bounds before giving up ([PERFORMANCE.md](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md) §1.3). `GOAL_SNAP` refuses a search outright
when the goal is farther than 128 units from any area, and a goal that failed is not searched
again for `0.005 * distance` seconds, at most 2 (`Pursuit.FailWait`). A goal inside a closed area
is a goal the search can never enter; it fails like any other.

### Travel: answering without a path

`nextbot2.world.travel` asks "how far, can it, what is within reach" without laying a path. The walk
is `native/src/nb_locomotion/travel.rs`: Dijkstra from the start area with a binary heap, cut at a
bound and stopped early once a goal is settled. It is Dijkstra and not A* because the questions
with no goal (`Areas`) have none to aim at, and the ones with a goal share the code. Its price is
the same price a path's search takes, which is why a query and a path agree (except on ladders).

Costs, from the code: one walk per call, nothing kept between calls, each copying the areas it
reaches out of the engine. The walk costs in proportion to the areas inside the range or
`spec.bound`; the goal's distance does not change it. Queries do not share the tick's search
budget. `Walk::cost_of` is a linear scan of the settled list. A spec that prices
in Lua (`cost`, `extra`) cannot be walked and is refused rather than approximated.

## Annotations

`nav_notes` is the data structure and `info_annotator` its owner.

!!! note "Design note"
    The design note [`docs/nav-annotations-plan.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/nav-annotations-plan.md) records the intent; where it differs from the code below, the code is what I describe.

### Shape and cost

A `Set` is a list of notes and a version number. A note holds its position, radius, kind, factor,
parsed filter, expiry and the ids of its areas. The filter is parsed once into lookup sets, so
checking whether it binds an actor is a handful of table reads.

What the search sees is a *told*, `{ closed, factors, must, parts }`, built from the notes that
bind an audience:

- `closed` is a set of area ids. `no_pass` is the only kind that writes it.
- `factors` maps an area id to a product: an `avoid_pass` contributes its factor, a `prefer_pass`
  its reciprocal, and overlaps multiply. A closed area's factor is dropped, so `no_pass` wins over
  everything on the same area.
- `must` is the list of `must_pass` notes themselves, not areas.

A told is cached per audience (class, team, player or not) and discarded whenever the set changes
(`Set:Changed`). Actors of one audience therefore share one table, and the native price reads that
table raw, through the C API, with no copy. That is the rule that nobody may mutate a told.

What this costs, from the code:

| Operation | Cost |
|---|---|
| `Drop` | one `navmesh.Find`, one append, a version bump (every cached told dies) |
| Building a told | the sum of the areas of every note that binds the audience |
| `BriefBot`, shared audience | a string key built from class, team and player, then a table read |
| `BriefBot`, an actor some note names by entity | a scan of the notes, and a told built afresh, *on every call* |
| `FindAt` | a scan of every note (the file's comment says a map holds tens), then a sort |
| Expiry | `info_annotator` thinks every 0.25 s and scans the notes |

The entity-filter row deserves a look, because it is the one that scales against you. `BriefBot`
is called each time a move is stepped (`Loco:Leg`, through `ENT:GetAnnotations`) and for each path
spec, so
an actor named by one note's `entities` filter rebuilds its told at that rate, while an actor not named
by any note reads a cache. Naming an actor in a filter is a per-actor cost; filtering by class or team
is not. *Inference from the call sites; I did not profile it.*

Expiry has a resolution: a note whose life is over still binds for up to 0.25 s until the
annotator's next think, and neither `FindAt` nor `BriefBot` checks the clock.

### What each kind does, and where

| Kind | Acts in | Mechanism |
|---|---|---|
| `no_pass` | the price, Rust or Lua | the entered area is refused |
| `avoid_pass` | the price | the step into the area is scaled up |
| `prefer_pass` | the price | the step into the area is scaled down |
| `must_pass` | *not* the search | `Loco:Leg` changes the goal the move is aimed at |

Three things about the first three:

- They act on entering an area. An actor already standing in a `no_pass` area is not stopped from
  leaving it; the search starts from that area and prices what it enters.
- They are by area, so an annotation is as coarse as the mesh (see above).
- `base_nextbot2` and a bot player both read them, through different paths:
  `ENT:GetPricedAnnotations` and `BOT:GetPricedAnnotations`. A mode's own strategy (`spec.cost`)
  does not: `GetPathCostSpec` leaves them out, and the Lua twin raises an error if a spec has both
  (`PricedInLua`). See [Shaping routes](../guides/route-costs.md#when-a-mode-prices-its-own-routes).

### `must_pass` is not a price, and that has consequences

A `must_pass` cannot be a price: a price answers "what does this link cost", and "go through this
point first" is about the route's shape. So it is a goal-rewriter. `Loco:Leg` picks the next
unvisited note that binds the actor by `NextWaypoint` (the one whose two legs, here to it and it to
the goal, sum least), aims the move at it, and counts it visited once the actor is within its radius.
The search is then an ordinary search to the waypoint. Reaching a leg is not arriving.

Where this departs from what you would guess:

- **The legs are priced by straight-line distance**, not by a search (`NextWaypoint`'s default
  cost is `Geometry.Distance`). The header says why: GMod's `Path:Compute` searches only from the
  actor, so a waypoint-to-goal leg cannot be searched. A waypoint on the far side of a wall can win
  "cheapest", and the walk to it may be long.
- **A waypoint with no path is not dropped.** [`docs/nav-annotations-plan.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/nav-annotations-plan.md) says one whose legs
  find no path is dropped for that actor. I find no code that does it; when the search to the
  waypoint fails, `Loco:Move` answers `"unreachable"` as for any goal. *Inference from reading
  `Loco:Move` and `Loco:Leg`; not run.*
- **The visited set is never cleared** that I can find. It is a weak-keyed table on the
  locomotion, so an actor that has passed a waypoint passes it for good while its locomotion lives.
- **The volume's areas are unused.** `func_nav_prerequisite` finds the areas in its box and gives
  them to the drop, but `Tell` reads `note.areas` only for the kinds that price, and `must` is
  only `pos` and `radius`. The radius is the box's larger horizontal half-width and the visit test
  is three-dimensional, so a tall volume is visited from its centre, not from anywhere inside it.
- **A bot player does not read `must` at all.** Its annotations are `BriefPathCost`: closed areas
  and factors, nothing else.

### The props' parts

`nav_notes.Set:SetParts` tells every actor, bound or not, facts a host's analysis judged about
props on the floor: which links of an area belong to which connected component. They are not
guidance, so a disabled set still tells them. The rule (`Admits` in `sv_model.lua`) judges a move
out of a judged area by the link that area was *entered by*, which is its parent in the
engine's search. That is a Lua method call on the area (`GetParent`, `GetParentHow`) and a thing
the native cost cannot read: the binary has no verified offset for it, so `engine.ComputePath`
refuses a spec with `parts`, and such a compute runs on the Lua twin, with the finished route
checked and searched again up to three times (`Checked`, `RECHECKS`). This is the seam where the
design chose correctness over speed; the cost is the Lua twin's price on every search of every
`base_nextbot2` while parts are told.

### The annotator

`info_annotator` is a singleton on purpose: the first one a map holds is the map's, a second is
ignored. One is made at `InitPostEntity` and again after `PostCleanupMap`, since a cleanup removes
it. Everything reaches the set through `nav_notes.Annotator ()`, which makes one if none stands.

## Exposure and retreat: Lua over the mesh

These two are the places where Lua plans over the mesh instead of handing a price to the engine,
and they are Lua for the same reason the annotator is: they run on a timer, not per link.

### Exposure

`nextbot2.body.area_exposure` is L4D2's exposed-area bookkeeping (`SurvivorBot::OnNavAreaChanged`
and `LookAround`). It stores `{ id, center, size }` per area, newest last, with a set of held ids.

- Entering a new area adds every area *completely visible* from it (`EnterArea`).
- Every second, areas no longer *potentially visible* from where the actor stands are dropped
  (`PruneHidden`).
- Looking aims at the newest one; an area is cleared when it is within 100 units of the eyes, or in
  view (dot above 0.8) and the head has been steady for `0.005 * sqrt (size)` seconds, at most 1.

The visibility data is the mesh's (`GetVisibleAreas`, `IsCompletelyVisible`, `IsPotentiallyVisible`),
asked once per area change and once a second. Each is a Lua call per candidate area, and an area
with a large visible set makes `VisibleAreasFrom` build a large table. *Inference:* entering a large
open area is the expensive moment; the reading is phased by entity index and runs every 0.5 s, so
a wave does not read on one tick. The mesh must have visibility data ([PERFORMANCE.md](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md) says `nav_analyze` computes it) or the
exposure stays empty: the code treats an empty `GetVisibleAreas` as "exposes nothing, so an actor on
it looks as before" and does not warn. `[VERIFY: how large GetVisibleAreas gets on a real map and what one read costs]`

The data structure is a pair of array and set, so `EnterArea` is linear in the areas offered,
`PruneHidden` and `LookAround` linear in the areas held, and both rebuild the array in place.
`ExposedArea ()` is the sum of sizes.

It is `base_nextbot2`'s (`sv_vision.lua`). A bot player does not have it: `LegsPace` hands `pace`
an `exposedArea` of 0, with a comment that a player has no area exposure. The pace that slows a
leader through exposed ground (`pace.lua`, `EXPOSURE_WALK`) takes the exposed area as an input, and
I found no caller that passes `ENT:GetExposedArea ()` to it: the comment at the head of
`area_exposure.lua` says it is the quantity `pace` takes, which describes the intended wiring and not
a call on disk.

### Retreat

`nextbot2.locomotion.retreat_search` is L4D2's `RetreatPathBuilder` for a walker that plans in Lua.
It is Dijkstra from where the walker stands, because the goal is not known: the goal is *the
reachable area farthest from the threat*, found as the settled area with the greatest horizontal
distance to the threat, and the way there is the cheapest by length plus a climb weight of 10 a
unit of rise plus a danger term of up to 1000 for a step within 500 units of the threat.

It reads the mesh through four methods only (`MESH`: `AreaAt`, `Neighbors`, `Center`, `Closest`), so a
test passes a fake and `nextbot2.world.navmesh_port` passes GMod's. Its limits:

- It considers only areas within `range` of the start, never the threat's own area, and never an
  area *beyond* the threat: on the far side of the plane through the threat facing the walker. The
  plane is fixed at the start, and it excludes a whole half-space, including a side corridor that
  would lead round.
- A step is held to the walker's `climb` and `drop` where the two areas meet. It tests
  `rise <= climb`, while the pricing path walks `rise < jumpHeight`: one unit of disagreement at the
  boundary. *Inference; the two numbers come from different ports.*
- It reads **no annotations, no hull clearance and no sprint jumps**, and follows floor links
  only. The goal can be an area a `no_pass` closed, or one reached only across a gap. The caller
  takes only the goal's point (`LegsWayFrom` returns it; the planned areas are discarded), and the
  walk there is an ordinary search, which does read them. If the search cannot reach it, the walker
  is told "no path". This is the seam: the planner picks a *place* by geometry alone; the engine
  decides whether the place can be reached.
- The cost: the heap makes it O((V + E) log V) over the areas inside `range`
  `[VERIFY: tree.heap is foundation's, not in this repository; binary heap assumed]`, with, per
  edge, about four `GetNavAreaByID` lookups (`Center`, two `Closest`, `Center` again) and a table
  from `GetAdjacentAreas` per area. It is Lua over the engine's per-area calls, which is the
  reason `range` is a parameter and why a caller asks on a decision, not on a tick.

## Where the seams are

| Seam | What crosses | What it costs, or risks |
|---|---|---|
| Lua to GMod's `navmesh` and `CNavArea` | areas as userdata, tables of areas | one call and often one table per question; fine on a timer, not per link |
| Lua spec tables to Rust | `annotations`, `sprints`, `passBeside`, `rooms`, `uncrossable` read raw through the C API | no copy and no call, so no one may mutate a table the search holds; a table replaced between searches is seen by the next |
| Rust to the engine's memory | an area's id, cost so far, centre and attributes read as fields (`native/src/memory/area_layout.rs`) from the code of GMod's own getters | a GMod update that moves a field refuses the read (`DirectRefused`) and Lua prices instead; it never reads a stale offset |
| The engine's search to Rust | the `IPathCost` vtable (a slot patched on linux64) | the binding holds a word of read-only data until it closes and restores it |
| Rust to another binary's pricer | a handle (`spec.pricer`), priced native to native | a released handle refuses every link rather than calling a dead binary (`path_pricers.rs`) |
| Lua planners to the mesh | ports (`MESH`, `Travel`'s ports) | exists so a test can pass a fake; the real port is thin |

The pattern is the same each time: a seam is placed where the engine's data can be verified at
bind time against the running binary, and where it cannot, the Lua side stays and does the work
more slowly. The props' parts and the Lua `GetLinkCost` are the two places an actor's search leaves
the fast path.

## Known limits, in one place

- `engine.Travel` does not walk ladders, so it disagrees with a path where a ladder is the only way.
- `must_pass` is a goal-rewriter priced by straight lines; an unreachable waypoint fails the move.
- An annotation covers whole areas, found once; a regenerated mesh is not seen by notes already
  dropped.
- A cost bound compares the cumulative priced cost, so a large `avoid_pass` can make a close goal
  unreachable by the bound. (*Inference.*)
- A `prefer_pass` may break the search's optimality. (*Inference; see `[VERIFY]` above.*)
- An actor named by an entity filter rebuilds its told on every call.
- The retreat planner ignores annotations, clearance and sprint jumps, and its connectivity is floor
  links only.
- Exposure exists only on `base_nextbot2`, and needs visibility data on the mesh.
- Nothing in this repository lays sprint jumps.

## What has been checked live

[Status](../status.md) names what a running server has confirmed: bot players walked the engine's
paths on two maps (an 8v8 war on `ctf_2fort`, and `gm_construct`'s scripted moves), on one
linux64 build (27328237), and an adopted root ran on Windows under Wine. It lists two parts as
held by tests alone and not yet checked live: `nav_notes.Set` (the props' parts in particular) and
`ENT:GetPricedAnnotations`.

Everything else on this page, `engine.Travel`, exposure, the retreat planner, `must_pass`,
`func_nav_prerequisite` and the cost-bound interaction, is not named by Status as checked live. I
also found no Lua test of `nav_notes`, `retreat_search` or `area_exposure` under `tests/`; its
Lua tests there are `architecture_test.lua` and `components_test.lua`. The Rust sources of the
search and the walk carry unit tests (`path_cost.rs`, `travel.rs`). The timings above are
[PERFORMANCE.md](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md)'s, measured under Wine on one map, and [`docs/nav-annotations-plan.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/nav-annotations-plan.md) records that
a dev map and a live check of annotations were still to come when it was last edited.
