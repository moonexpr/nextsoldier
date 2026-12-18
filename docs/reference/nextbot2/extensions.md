# Extensions to navmesh and Path

**Realm:** server · **Source:** `lua/nextbot2/extensions/`

NextBot2 adds to four of GMod's own libraries and classes as it loads on the server: the
global `Path`, the `navmesh` library, and the `CNavArea` and `CNavLadder` metatables. They
are documented here because your code calls them through GMod's names.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## Path

NextBot2 replaces the global `Path` with a table that can still be called. `Path ("Follow")`
and `Path ("Chase")` are GMod's own and pass through unchanged. Three new kinds make a
`PathFollower` calibrated for a [pursuit mode](#nextbot2extensionspursuit), its lookahead and
goal tolerance set to the mode's; a number given after the kind replaces the mode's tolerance:

```lua
local path = Path ("follow")       -- a goal that stays put
local chase = Path ("chase")       -- a moving target
local exact = Path ("precise", 4)  -- a spot to stand on; 4 replaces the mode's tolerance
```

`Path.Calibrate (follower, mode, tolerance)` retunes a follower to a mode as `Path` made it,
`mode` one of the pursuit modes' settings (`Path.Mode ("chase")`). `Path.engine` is GMod's
original `Path`. Every export of
[`nextbot2.extensions.pursuit`](#nextbot2extensionspursuit) is on `Path` too (`Path.Decide`,
`Path.Lead`, `Path.NewBudget`, and the rest), so a walker asks one name for its paths and how
to keep them.

<!-- reference: methods path=Path lua/nextbot2/extensions/path.lua -->

### `Path.SharedBudget ()`

<!-- reference: entry Path.SharedBudget -->

### `Path.ComputeBudgeted (follower, bot, goal, spec)`

<!-- reference: entry Path.ComputeBudgeted -->

An actor that is refused keeps the path it has and asks again the next tick:

```lua
local found = Path.ComputeBudgeted (self.path, self, goal, spec)
if found == nil then return end -- the tick's budget is spent
```

## nextbot2.extensions.pursuit

How a path is kept to its goal, by one of three modes: **chase** (a moving target: led,
replanned often, approached straight on once close), **follow** (a goal that stands:
replanned only when it moves well away or the path grows old) and **precise** (a spot to
stand on exactly: ends within a few units, cuts no corners). Points are tables of
`x, y, z`; distances are units, times seconds.

<!-- reference: module nextbot2.extensions.pursuit lua/nextbot2/extensions/pursuit.lua -->

A walker asks, each time it wants a path, whether the one it has will do:

```lua
local Pursuit = nextbot2.extensions.pursuit

local mode = Pursuit.Mode ("chase")
print (Pursuit.Decide (mode, { valid = true, mode = mode, moved = 100, distance = 200, age = 1 })) -- plan
```

<!-- reference: rest nextbot2.extensions.pursuit -->

### The budget

<!-- reference: class nextbot2.extensions.pursuit.Budget lua/nextbot2/extensions/pursuit.lua -->

Every actor's searches share one budget, [`Path.SharedBudget ()`](#pathsharedbudget), which
`Path.ComputeBudgeted` spends.

<!-- reference: rest nextbot2.extensions.pursuit.Budget -->

## navmesh: sprint jumps

Sprint jumps are running jumps across gaps, laid on the nav mesh by whatever generates or
repairs it. An actor's path prices them and its locomotion jumps them.

<!-- reference: methods navmesh lua/nextbot2/extensions/navmesh.lua -->

<!-- reference: rest navmesh -->

## CNavArea

<!-- reference: methods CNavArea lua/nextbot2/extensions/nav_area.lua -->

<!-- reference: rest CNavArea -->

## CNavLadder

<!-- reference: methods CNavLadder lua/nextbot2/extensions/nav_ladder.lua -->

<!-- reference: rest CNavLadder -->
