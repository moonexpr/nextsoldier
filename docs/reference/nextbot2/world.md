# nextbot2.world

**Realm:** server · **Source:** `lua/nextbot2/world.lua`, `lua/nextbot2/world/`

The map as a walking actor meets it, which GMod's nav mesh does not describe: which clip brushes
an actor stands on, which doors close the mesh, where a path crosses from one nav area into the
next, and how far an actor walks to a goal.

These modules are pure rules over plain data (tables of `{ x, y, z }`, toggle states, lists
of outputs). The code that reads the live map and applies them belongs to the entities and the
gamemode.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextbot2.world

<!-- reference: module nextbot2.world lua/nextbot2/world.lua -->

A gamemode asks once a map which clips its actors stand on, from the classes of the entities the
map holds:

```lua
local World = nextbot2.world

local classes = {}
for _, ent in ipairs (ents.GetAll ()) do classes [#classes + 1] = ent:GetClass () end
local mask = World.ClipFor (classes) == World.CLIP_PLAYER and MASK_PLAYERSOLID or MASK_NPCSOLID
```

<!-- reference: rest nextbot2.world -->

Annotations dropped on the mesh at run time are the global library
[`nav_notes`](nav-notes.md).

## nextbot2.world.doors

Which doors close the nav mesh. A door shut and locked blocks every route through the nav
areas it overlaps, and so does a shut door that nothing an actor does can open. A door that is a
floor (flat and wide, as a drawbridge is) works the other way round: open, it blocks its span.

<!-- reference: module nextbot2.world.doors lua/nextbot2/world/doors.lua -->

The gamemode describes each door as a table and asks which team it blocks:

```lua
local Doors = nextbot2.world.doors

local door =
{
	floor = Doors.IsFloor ({ x = 8, y = 96, z = 128 }),
	closed = Doors.IsClosed (Doors.TS_AT_BOTTOM),
	locked = true,
	touchOpens = Doors.TouchOpens (Doors.SF_USE_OPENS),
	controlled = false
}
print (Doors.BlockedTeam (door) == Doors.ANY) -- true: shut and locked, it blocks everyone
```

<!-- reference: rest nextbot2.world.doors -->

## nextbot2.world.portal

Where a path crosses from one nav area into the next: a port of the engine's
`CNavArea::ComputeClosestPointInPortal`. Areas are axis-aligned rectangles
`{ lo = { x, y }, hi = { x, y } }`, and `edges [dir]` is true on an area with no neighbour on
that side.

<!-- reference: module nextbot2.world.portal lua/nextbot2/world/portal.lua -->

A path from the west half of one area into the area south of it crosses the shared edge at the
point nearest where it came from:

```lua
local Portal = nextbot2.world.portal

local from = { lo = { x = 0, y = 0 }, hi = { x = 200, y = 100 } }
local to = { lo = { x = 0, y = 100 }, hi = { x = 200, y = 300 }, edges = {} }
local x, y = Portal.ClosestPointInPortal (from, to, Portal.SOUTH, { x = 40, y = 50 })
print (x, y) -- 40 100
```

<!-- reference: rest nextbot2.world.portal -->

## nextbot2.world.travel

The spatial questions a behaviour asks without moving its actor or laying a path: how far it walks
to a goal, whether it can, which areas lie within a walk, and the area it reaches nearest a goal
it cannot. The binary walks the mesh (`nextbot2.engine.Travel`, NextBot's
`NavAreaTravelDistance`), each move priced by the actor's own spec exactly as its path's search
prices it, so a query and the path agree, except across ladders (see the limits below). A
behaviour normally asks through the bodies' methods
([base_nextbot2](base-nextbot2.md#spatial-queries),
[base_nextbot_player](base-nextbot-player.md#spatial-queries)) and seldom through this module.

<!-- reference: module nextbot2.world.travel lua/nextbot2/world/travel.lua -->

The bodies ask GMod's queries, `Default (navmesh, nextbot2.engine, Vector)`, with their own
spec. A test asks queries over ports of its own, such as a fake walk:

```lua
local Travel = nextbot2.world.travel

-- A fake walk: every goal on the mesh costs 100.
local queries = Travel.New (
	{
		Travel = function (start, bot, query, spec) return query.goal and 100 or nil end,
		AreaNear = function (p) return navmesh.GetNearestNavArea (Vector (p.x, p.y, p.z)) end,
		AreaById = navmesh.GetNavAreaByID
	}
)
print (queries:Distance (bot, {}, enemy)) -- 100, where both stand on the mesh
```

<!-- reference: rest nextbot2.world.travel -->

The walk itself is the binary's `nextbot2.engine.Travel (start, bot, query, spec)`. It walks from
the nav area `start`, priced for `bot` by `spec` as `engine.ComputePath` prices it, and cut at
`query.range` and `spec.bound`. With `query.goal` (a nav area) it returns that area's cost, or
`nil`; with `query.near` (a `Vector`) it returns the id of the area reached nearest that point,
its cost and its distance; with neither it returns a table of every area reached, from area id
to cost. Where the binary cannot read the areas' connections, `nextbot2.engine.TravelRefused`
says why there is no walk.

### The queries

<!-- reference: class nextbot2.world.travel.Queries lua/nextbot2/world/travel.lua -->

A goal is a point or an entity, where it stands. Each walk starts at the area under the actor.

<!-- reference: rest nextbot2.world.travel.Queries -->

### Limits

- **Ladders are not walked.** The path search climbs them, so where a ladder is the only way
  there, `CanReach` answers `false` and `Distance` `nil` while `engine.ComputePath` finds a path.
  An area reached only by a ladder is missing from `Areas`. Ask for a path where a ladder may be
  the way.
- **Each query costs a walk of its own.** Nothing is kept between queries: each copies the areas
  it reaches out of the engine and walks them from the start again. A query's cost grows with the
  areas within its range (or `spec.bound`), and the distance to its goal does not change it;
  `Areas` with a wide range on a large mesh is the dearest. Queries do not share the tick's path
  budget (`Path.ComputeBudgeted`, `nextbot2_path_budget_ms`): a behaviour asking every tick, or
  many actors asking in one, spends what it spends. Ask on a timer, or when what the answer rests
  on has changed, and keep `range` as short as the question allows.
- **Links priced in Lua cannot be walked.** `spec.cost` and `spec.extra` call Lua for each link,
  which the walk does not do: a spec that needs them is refused, as is a body that prices its
  links with `GetLinkCost`.

## nextbot2.world.navmesh_port

GMod's nav mesh behind the small interface a planner in Lua reads: that of
[`retreat_search`](locomotion.md#nextbot2locomotionretreat_search)'s `MESH`. To walk an actor
somewhere, use the engine's path search instead.

<!-- reference: module nextbot2.world.navmesh_port lua/nextbot2/world/navmesh_port.lua -->

A bot player plans its retreat over GMod's mesh through it:

```lua
local mesh = nextbot2.world.navmesh_port.MeshPort (navmesh, Vector, 64)
local goal, areas = nextbot2.locomotion.retreat_search.PlanRetreat (mesh, from, threat, 800, limits)
```

<!-- reference: rest nextbot2.world.navmesh_port -->
