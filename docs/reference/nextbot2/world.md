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

## nextbot2.world.navmesh_port

GMod's nav mesh behind the small interface a planner in Lua reads: that of
[`retreat_search`](locomotion.md#nextbot2locomotionretreat_search)'s `MESH`. To walk a bot
somewhere, use the engine's path search instead.

<!-- reference: module nextbot2.world.navmesh_port lua/nextbot2/world/navmesh_port.lua -->

| Name | What |
|---|---|
| `MeshPort (navmesh, Vector, reach)` | Makes a mesh object over GMod's `navmesh` library: `AreaAt (p)` (the id of the area within `reach` of `p`, or `nil`), `Neighbors (id)`, `Center (id)`, `Closest (id, p)`. `navmesh` and `Vector` are passed in so that a test can pass fakes |
