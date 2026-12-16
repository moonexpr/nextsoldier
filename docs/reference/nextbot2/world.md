# nextbot2.world

**Realm:** server · **Source:** `lua/nextbot2/world.lua`, `lua/nextbot2/world/`

The map as a walking bot meets it: what GMod's nav mesh does not say. Which clip brushes a
bot stands on, which doors close the mesh, where a path crosses from one nav area into the
next, and annotations dropped on the mesh at run time.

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

`nextbot2.world.Annotator ()` is also on this table, put there by the entity
[`info_annotator`](other-entities.md#info_annotator): it returns the map's annotator,
making it if there is none.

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

## nextbot2.world.annotations

Annotations dropped on the nav mesh at run time to guide bots. Each covers the nav areas
within its radius, binds the bots its filter names (every bot when it names none), and
lasts for its life or until removed. The kinds: `no_pass` (its areas are closed),
`avoid_pass` (a step into them costs `factor` times as much), `prefer_pass` (divided by
`factor`), `must_pass` (a route goes through it).

The map's set is held by the entity [`info_annotator`](other-entities.md#info_annotator)
and reached through `nextbot2.world.Annotator ()`.

<!-- reference: module nextbot2.world.annotations lua/nextbot2/world/annotations.lua -->

| Name | What |
|---|---|
| `KINDS` | The set of annotation kinds: `no_pass`, `avoid_pass`, `prefer_pass`, `must_pass` |
| `FILTER_KEYS` | The set of keys a filter may have: `classes`, `entities`, `players`, `teams` |
| `AVOID_FACTOR` | `8`: an `avoid_pass`'s factor when it gives none |
| `PREFER_FACTOR` | `8`: a `prefer_pass`'s factor when it gives none |
| `New (ports)` | Makes an empty, enabled set. `ports` is `{ areasNear (pos, radius) → area ids, defaults = { avoid, prefer } }` |

| Method of the set | What |
|---|---|
| `set:Drop (spec, now)` | Drops an annotation: `spec` is `{ kind, pos, radius, life?, factor?, filter?, name?, reason?, areas? }`. Returns it (it has `Remove ()`), or is refused |
| `set:Remove (note)` | Removes an annotation |
| `set:RemoveByName (name)` | Removes the annotations of a name |
| `set:RemoveAll ()` | Removes every annotation |
| `set:Expire (now)` | Removes those whose life is over |
| `set:SetEnabled (enabled)` | Turns the whole set on or off |
| `set:Count ()` | How many annotations it holds |
| `set:Version ()` | A number that changes whenever the set does |
| `set:Notes ()` | Its annotations, a list |
| `set:BriefBot (who)` | What binds a bot: `{ version, closed, factors, must }` |

## nextbot2.world.navmesh_port

GMod's nav mesh behind the small interface the Lua route planners read.

<!-- reference: module nextbot2.world.navmesh_port lua/nextbot2/world/navmesh_port.lua -->

| Name | What |
|---|---|
| `MeshPort (navmesh, Vector, reach)` | Makes a mesh object over GMod's `navmesh` library: `AreaAt (p)` (the id of the area within `reach` of `p`, or `nil`), `Neighbors (id)`, `Center (id)`, `Closest (id, p)`. `navmesh` and `Vector` are passed in so that a test can pass fakes |

!!! note "Used by modules that are being removed"
    The Lua route planners that read this port
    ([`nav_route`](locomotion.md#being-removed)) are being retired in favour of the
    engine's path search. Prefer the engine's.
