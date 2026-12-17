# nextbot2.world

**Realm:** server · **Source:** `lua/nextbot2/world.lua`, `lua/nextbot2/world/`

The map as a walking bot meets it: what GMod's nav mesh does not say. Which clip brushes a
bot stands on, which doors close the mesh, where a path crosses from one nav area into the
next.

These modules are pure rules over plain data (tables of `{ x, y, z }`, toggle states,
lists of outputs). The code that reads the live map and applies them is the entities' and
the gamemode's.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextbot2.world

<!-- reference: module nextbot2.world lua/nextbot2/world.lua -->

| Name | What |
|---|---|
| `CLIP_PLAYER` | The clips of a map made for players: a body stands on player clips (`MASK_PLAYERSOLID`) |
| `CLIP_NPC` | The clips of a map made for NPCs (`MASK_NPCSOLID`) |
| `ClipFor (classes)` | The clips for a map that has entities of these classes (a list of class names): a map is a players' map by its entities |
| `BrushSweep (nw, ne, se, sw, sizeX, sizeY)` | The hull sweep that tests whether a solid `func_brush` stands in a nav area (TF2's `TestAndBlockOverlappingAreas`). Corners are `{ x, y, z }`. Returns the sweep: `from`, `to` and the hull's `mins`, `maxs` |

Annotations dropped on the mesh at run time are the global library
[`nav_notes`](nav-notes.md).

## nextbot2.world.doors

Which doors close the nav mesh. A door shut and locked blocks every route through the nav
areas it overlaps, and so does a shut door nothing a bot does can open. A door that is a
floor (flat and wide, a drawbridge) is the other way round: open, it blocks its span.

<!-- reference: module nextbot2.world.doors lua/nextbot2/world/doors.lua -->

| Name | What |
|---|---|
| `TS_AT_TOP` | `0`. A door's toggle state (`CBaseToggle`'s `m_toggle_state`) |
| `TS_AT_BOTTOM` | `1`. A door's toggle state |
| `TS_GOING_UP` | `2`. A door's toggle state |
| `TS_GOING_DOWN` | `3`. A door's toggle state |
| `ANY` | `"any"`: the "team" a door blocks when it blocks everyone |
| `FLOOR_THICKNESS` | `16`. A door this thin, and at least `FLOOR_WIDTH` wide both ways, is a floor |
| `FLOOR_WIDTH` | `48`. See `FLOOR_THICKNESS` |
| `IsFloor (size)` | Whether a door's brush is a floor; `size` is its `{ x, y, z }` extents |
| `SF_USE_OPENS` | `func_door`'s spawnflag "Use Opens" |
| `SF_NO_NPCS` | `func_door`'s spawnflag "NPCs Can't" |
| `SF_TOUCH_OPENS` | `func_door`'s spawnflag "Touch Opens" |
| `TouchOpens (spawnflags)` | Whether a bot opens the door by touching or using it |
| `IsClosed (toggleState)` | Whether a toggle state is shut or shutting (`TS_AT_BOTTOM`, `TS_GOING_DOWN`) |
| `StaysShut (toggleState)` | Whether a door a bot found shut is still to be routed round: until it is seen open; a door with no toggle state (`nil`, a prop door) stays as found |
| `BlockedTeam (door)` | The team a door blocks routes for (`ANY` for everyone), or `nil`. `door` is `{ floor, closed, locked, touchOpens, controlled, owner }` |
| `IsWall (door)` | Whether the door walls ground in: shut, and no trigger opens it |
| `Blocks (blockedTeams, team)` | Whether a list of blocked teams (or `nil`) blocks `team` |
| `Changed (before, after)` | The nav areas whose blocking differs between two blocked maps (area id → blocked teams): id → `true` |
| `Opens (outputs, doorName)` | Whether any of a list of map outputs (`{ target, input }`) sends the door named `doorName` an opening input. Targets match by name or by a trailing `*` wildcard; an unnamed door is opened by none |

## nextbot2.world.portal

Where a path crosses from one nav area into the next: a port of the engine's
`CNavArea::ComputeClosestPointInPortal`. Areas are axis-aligned rectangles
`{ lo = { x, y }, hi = { x, y } }`.

<!-- reference: module nextbot2.world.portal lua/nextbot2/world/portal.lua -->

| Name | What |
|---|---|
| `NORTH` | `0`. A nav direction; north is -y |
| `EAST` | `1`. East is +x |
| `SOUTH` | `2` |
| `WEST` | `3` |
| `MARGIN` | `25`: how far a crossing keeps from an end of an opening with no neighbour beyond it (the nav generation step) |
| `ClosestPointInPortal (from, to, dir, fromPos)` | The crossing from `from` into `to`, which lies in direction `dir`, for a path coming from `fromPos`. Returns `x, y` |
| `MiddleOfPortal (from, to, dir)` | The middle of the opening's usable span on the shared edge. Returns `x, y` |
| `Past (x, y, dir, out)` | The point `out` units beyond `(x, y)` in direction `dir`. Returns `x, y` |
| `INSET` | How far inside an area a walk through an opening starts and ends |
| `Inside (area, x, y)` | `(x, y)` held `INSET` inside `area`. Returns `x, y` |
| `Exit (from, x, y, dir)` | The crossing `(x, y)` on `from`'s side `dir`, as left from inside `from`. Returns `x, y` |
| `Entry (to, x, y, dir)` | The crossing `(x, y)` into `to`, as entered at its near edge. Returns `x, y` |

## nextbot2.world.travel

The spatial questions a behaviour asks without moving its bot or laying a path: how far it walks
to a goal, whether it can, which areas lie within a walk, and the area it reaches nearest a goal
it cannot. The binary walks the mesh (`nextbot2.engine.Travel`, NextBot's
`NavAreaTravelDistance`), each move priced by the bot's own spec exactly as its path's search
prices it, so a query and the path agree, except across ladders (see the limits below). You
normally ask through the
bodies' methods ([base_nextbot2](base-nextbot2.md#spatial-queries),
[base_nextbot_player](base-nextbot-player.md#spatial-queries)), not this module.

<!-- reference: module nextbot2.world.travel lua/nextbot2/world/travel.lua -->

| Name | What |
|---|---|
| `PORTS` | What the queries read: `Travel (start, bot, query, spec)` (the binary's walk; `nil` where there is none, `Refused` saying why), `AreaNear (p)`, `AreaById (id)` |
| `New (ports)` | Queries over the ports: `Distance (bot, spec, goal[, range])` → the walk's cost to the goal's area, or `nil`; `CanReach (bot, spec, goal[, range])`; `Areas (bot, spec, range)` → area id → cost; `Nearest (bot, spec, goal[, range])` → the area reached nearest the goal, its cost, and how far the goal is from its floor, or `nil`. A goal is a point or an entity. The walk starts at the area under the bot. Without the binary's walk each is refused, saying why |
| `Default (navmesh, engine, Vector)` | GMod's queries, made once: the binary's walk and GMod's `navmesh` |
| `AREA_REACH` | `128`: how far beside a point its area is looked for |

The walk itself, on the engine table where the binary is bound:

| Function | What |
|---|---|
| `engine.Travel (start, bot, query, spec)` | Walks from the nav area `start`, priced for `bot` by `spec` as `engine.ComputePath` prices it, cut at `query.range` and `spec.bound`. `query.goal` (a nav area) → its cost or `nil`; `query.near` (a Vector) → the id of the area reached nearest it, its cost, and its distance; neither → area id → cost of every area reached |
| `engine.TravelRefused` | Why there is no walk, where the binary cannot read the areas' connections |

### Limits

- **Ladders are not walked.** The path search climbs them, so where a ladder is the only way
  there, `CanReach` answers `false` and `Distance` `nil` while `engine.ComputePath` finds a path.
  An area reached only by a ladder is missing from `Areas`. Ask for a path where a ladder may be
  the way.
- **Each query costs a walk of its own.** Nothing is kept between queries: each copies the areas
  it reaches out of the engine and walks them from the start again. A query's cost grows with the
  areas within its range (or `spec.bound`), not with the distance to its goal, and `Areas` with a
  wide range on a large mesh is the dearest. Queries do not share the tick's path budget
  (`Path.ComputeBudgeted`, `nextbot2_path_budget_ms`): a behaviour asking every tick, or many
  bots asking in one, spends what it spends. Ask on a timer, or when what the answer rests on
  changed, and keep `range` as short as the question allows.
- **Links priced in Lua cannot be walked.** `spec.cost` and `spec.extra` call Lua for each link,
  which the walk does not do: a spec that needs them is refused, as is a body that prices its
  links with `GetLinkCost`.

## nextbot2.world.navmesh_port

GMod's nav mesh behind the small interface a planner in Lua reads: that of
[`retreat_search`](locomotion.md#nextbot2locomotionretreat_search)'s `MESH`. To walk a bot
somewhere, use the engine's path search instead.

<!-- reference: module nextbot2.world.navmesh_port lua/nextbot2/world/navmesh_port.lua -->

| Name | What |
|---|---|
| `MeshPort (navmesh, Vector, reach)` | Makes a mesh object over GMod's `navmesh` library: `AreaAt (p)` (the id of the area within `reach` of `p`, or `nil`), `Neighbors (id)`, `Center (id)`, `Closest (id, p)`. `navmesh` and `Vector` are passed in so that a test can pass fakes |
