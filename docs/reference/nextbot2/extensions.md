# Extensions to navmesh and Path

**Realm:** server · **Source:** `lua/nextbot2/extensions/`

NextBot2 adds to four of GMod's own libraries and classes as it loads on the server: the
global `Path`, the `navmesh` library, and the `CNavArea` and `CNavLadder` metatables. They
are documented here because your code calls them through GMod's names.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## Path

NextBot2 replaces the global `Path` with a table that can still be called. `Path ("Follow")`
and `Path ("Chase")` are GMod's own and pass through unchanged. Three new kinds make a
`PathFollower` calibrated for a pursuit mode (its lookahead and goal tolerance):

```lua
local path = Path ("follow")       -- a goal that stays put
local chase = Path ("chase")       -- a moving target
local exact = Path ("precise", 4)  -- a spot to stand on; 4 replaces the mode's tolerance
```

<!-- reference: methods path=Path lua/nextbot2/extensions/path.lua -->

### `Path.SharedBudget ()`

Returns the one budget every bot's path searches share in a tick, as the convar
`nextbot2_path_budget_ms` says now.

### `Path.ComputeBudgeted (follower, bot, goal, spec)`

Computes `follower`'s path for `bot` (a NextBot or a bot player) to `goal` with the engine's
own search (`nextbot2.engine.ComputePath`), priced by `spec`, under the tick's shared
budget. Returns whether it found the goal, or `nil` when the tick's searches have spent the
budget: ask again next tick. No Lua search stands in for the binary's: where
`engine.ComputePath` is missing, calling this is an error.

<!-- reference: none -->

| Also on `Path` | What |
|---|---|
| `Path (mode, tolerance)` | Makes a follower for `"chase"`, `"follow"` or `"precise"`; GMod's own kinds pass through |
| `Path.Calibrate (path, mode, tolerance)` | Retunes a follower to a mode |
| `Path.engine` | GMod's original `Path` |
| pursuit's rules | The header of `path.lua` says `Path` also holds the rules of `nextbot2.extensions.pursuit` (`Path.Decide`, `Path.Lead`, `Path.NewBudget`, ...). Exactly which were copied was not determined |

## nextbot2.extensions.pursuit

How a path is kept to its goal, by one of three modes: **chase** (a moving target: led,
replanned often, approached straight on once close), **follow** (a goal that stands:
replanned only when it moves well away or the path grows old) and **precise** (a spot to
stand on exactly: ends within a few units, cuts no corners). Points are tables of
`x, y, z`; distances are units, times seconds.

<!-- reference: module nextbot2.extensions.pursuit lua/nextbot2/extensions/pursuit.lua -->

| Name | What |
|---|---|
| `LEAD_MAX` | The most a chased target is led by, in seconds ahead |
| `FAIL_WAIT` | After a path finds no way, no other is computed for that goal for this long per unit of distance to it (TF2's 0.005) |
| `FAIL_WAIT_MAX` | The longest that wait can be |
| `SEARCH_SPAN` | A search gives up on a route costing more than this many times the straight distance to its goal |
| `SEARCH_MIN` | The least that bound can be |
| `SEARCH_LINKS` | The most links one search prices; past it the path is made to the nearest area it reached |
| `GOAL_SNAP` | A goal farther than this from any nav area is not searched for at all |
| `AGE_JITTER` | Bots' paths age out at slightly different rates (from 1 to 1 + this), so bots made together do not all repath on one update |
| `MODES` | The three modes' settings: goal tolerance, lookahead, how far the goal may move and how old the path may grow before it is made again, how young a path is never remade, and for a chase how near and level its target must be to approach it directly |
| `Mode (name)` | The mode named; an error for a name that is not one of the three |
| `Lead (at, velocity, distance, speed)` | Where to chase a target at `at` moving at `velocity`: led by the time it takes to get there, at most `LEAD_MAX`, along the ground |
| `Away (mode, moved, distance)` | Whether a goal has moved away from the one a path was made for |
| `FailWait (distance)` | How long no path is computed again for a goal that none reached |
| `SearchBound (distance)` | The most a route to a goal `distance` away may cost before the search gives up |
| `Decide (mode, path)` | What becomes of a path when one is asked for in `mode`: `"keep"`, `"retune"` (same goal, another mode) or `"plan"` (compute again). `path` is what is known of the current one: `valid`, `mode`, `moved`, `distance`, `age`, `failing`, `ageScale` |
| `PATH_BUDGET` | What the path searches of one tick may spend together, in seconds; 0 or less is no limit |
| `NewBudget (seconds)` | Makes a tick's budget: `Allows (tick)`, `Spend (tick, seconds)` |
| `AgeScale (index)` | A bot's scale on its paths' age limit, from its entity index |
| `Direct (mode, distance, rise)` | Whether a chaser goes straight at its target instead of along its path |

## navmesh: sprint jumps

Sprint jumps are running jumps across gaps, laid on the nav mesh by whatever generates or
repairs it. A bot's path prices them and its locomotion jumps them.

<!-- reference: methods navmesh lua/nextbot2/extensions/navmesh.lua -->

| Name | What |
|---|---|
| `navmesh.LaySprintJump (jump)` | Lays one: `{ a, b, from, to, flight, ... }`, where `a` and `b` are the ids of the areas it leaves and enters |
| `navmesh.GetSprintJump (from, to)` | The jump laid from one area into another (areas or their ids), or `nil` |
| `navmesh.GetSprintJumps ()` | Every jump laid, a list |
| `navmesh.GetSprintLinks ()` | The same as `links [fromId] [toId] = true`: the table itself, not a copy |
| `navmesh.GetSprintGeneration ()` | How many times the jumps were cleared; what is cached from them elsewhere is kept by this number |
| `navmesh.ClearSprintJumps ()` | Forgets every jump, as when the mesh's links are made anew |

## CNavArea

<!-- reference: methods CNavArea lua/nextbot2/extensions/nav_area.lua -->

| Name | What |
|---|---|
| `CNavArea:GetLandingNear (point, inset)` | The point of the area closest to `point`, moved in by `inset` toward its centre and no farther |
| `CNavArea:GetSearchNeighbors ()` | The areas the engine's path search prices from this one, in its order: floor links north, east, south, west; each ladder up's top areas; each ladder down's bottom. One area may appear more than once |

## CNavLadder

<!-- reference: methods CNavLadder lua/nextbot2/extensions/nav_ladder.lua -->

| Name | What |
|---|---|
| `CNavLadder:GetClimbPoints (from, standoff, landing, down, lip)` | The points a climb of the ladder passes, from where the walker stands onto the landing, held `standoff` off the ladder's wall and passing `lip` above its head |
