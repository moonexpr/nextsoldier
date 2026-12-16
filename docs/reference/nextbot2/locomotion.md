# nextbot2.locomotion

**Realm:** server · **Source:** `lua/nextbot2/locomotion/`

How a bot gets from one place to another.

- A **`base_nextbot2` entity** moves with its own three tools, `ENT:FollowPath`,
  `ENT:ChasePath` and `ENT:PrecisePath`, documented under
  [base_nextbot2](base-nextbot2.md#movement). They are built on GMod's `PathFollower`,
  calibrated by [pursuit mode](extensions.md#nextbot2extensionspursuit).
- A **bot player** is walked by the engine's own path follower. See below.
- A **flyer** (a physics body, as HL2's scanner) uses `nextbot2.locomotion.flight`.

!!! warning "Stub"
    Apart from the section on the engine's follower, this page lists every exported name
    with its signature and a one-line description from the source. Parameters, returns and
    examples are not written yet.

## Walking a bot player with the engine's follower

A bot player's path across the nav mesh is searched for and followed by the binary module.
Nothing of the walk runs in Lua: no route is planned, no steering is done, and no user
command is composed while it is driven. The calls, as
[`nextbot_walker`](nextbot-walker.md) makes them:

```lua
-- named nb2 here so that GMod's own `engine` library stays in reach
local nb2 = nextbot2.engine
local controller = nextbot2.player.InputController (bot)
local profile = controller.LocomotionDefaults

-- 1. Tell the binary the body's measures (once a life: its hull is set as it spawns).
local measures = controller:BodyMeasures (bot)
nb2.Body (bot, measures)

-- 2. Search for the path. Path ("follow") is a PathFollower calibrated to follow.
local path = Path ("follow")
local found = nb2.ComputePath (
	path,
	bot,
	goal,
	{
		clearance = nextbot2.host.current:PathClearance (bot),
		annotations = controller:PricedAnnotations (bot),
		jumpHeight = profile.MaxJumpHeight,
		deathDropHeight = profile.DeathDropHeight,
		fit = measures
	}
)

-- 3. Drive the bot along it. From here its keys are the engine's.
if found and path:IsValid () then
	nb2.Drive (
		bot,
		{
			now = CurTime (),
			interval = engine.TickInterval (),
			speed = profile.RunSpeed,
			pan = { frequency = 2, damping = 1, pursuit = 1 },
			path = path
		}
	)
end

-- 4. Later: how it ended, and letting go.
local outcome = nb2.PathOutcome (bot) -- "arrived", "failed", or nil while under way
nb2.Undrive (bot)
```

Notes on those calls:

- All four are on [`nextbot2.engine`](engine.md) and exist only where the binary is bound.
  `engine.DrivePathRefused`, when set, says why this build's `engine.Drive` takes no
  `path`.
- While a bot is driven, its class must not write its own user command: `nextbot_walker`
  returns early from `BOT:StartCommand` while it follows.
- `path:IsValid ()` turns false when the follower lets the path go, whether it arrived or
  failed; `engine.PathOutcome` says which.
- To share the per-tick search budget with every other bot, call
  [`Path.ComputeBudgeted`](extensions.md#pathcomputebudgeted-follower-bot-goal-spec) or
  [`BOT:ComputePath`](base-nextbot-player.md#paths) instead of `engine.ComputePath`.
- `interval` is the server's tick interval, from GMod's own `engine.TickInterval ()`.

## nextbot2.locomotion.flight

A physics flyer's locomotion, as HL2's physics flying NPCs move: the binary flies a physics
box toward where the bot is asked to go, over the map's air nodes, keeping a hover height.
It plans no nav path and climbs nothing. The entity
[`nextbot_cscanner`](nextbot-cscanner.md) is built on it.

<!-- reference: module nextbot2.locomotion.flight lua/nextbot2/locomotion/flight.lua -->

| Name | What |
|---|---|
| `Routes (hull)` | The map's air routes for a hull (`HULL_*`), read from `maps/graphs/<map>.ain` once a map; `nil` where the map has none |
| `New (bot, config)` | Makes the bot's flight locomotion; an error where the binary cannot fly it, which refuses the spawn. `config`: `speed` (its top), `hover` (its height over the floor), `mins` and `maxs` (its box), `hull`, `random` (draws from 0 to 1, for its bob), `look (bot)` → where it faces, `alarmed (bot)` → whether it has an enemy; optional `force` and `turn` |

Its orders, `Cmd_FlyTo (p)` and `Cmd_Hover ()`, and its ways to move (`Pursue`, `Follow`,
`Precise`, `Chase`) are methods of the locomotion `New` returns; they are not listed here
yet.

## nextbot2.locomotion.retreat_search

Where to retreat to from a threat, over a nav mesh: Left 4 Dead 2's retreat search. The
reachable area farthest from the threat is the goal, and the walk there the cheapest by its
length, its climbs and how near the threat it passes.

<!-- reference: module nextbot2.locomotion.retreat_search lua/nextbot2/locomotion/retreat_search.lua -->

| Name | What |
|---|---|
| `DANGER_RANGE` | A step within this range of the threat costs extra, most at the threat and nothing at the range |
| `DANGER_WEIGHT` | What a step at the threat costs |
| `CLIMB_WEIGHT` | What each unit of height a step climbs or drops costs |
| `PlanRetreat (mesh, from, threat, range, limits)` | The goal's point and the walk's area ids, or `nil` where there is nowhere to go. Considers the areas within `range` of `from`, never the threat's own area nor one beyond it; each step held to `limits.climb` and `limits.drop`. `mesh` answers `AreaAt`, `Neighbors`, `Center`, `Closest` ([navmesh_port](world.md#nextbot2worldnavmesh_port)) |

## nextbot2.locomotion.path_cost

Published by the binary module, not by a Lua file, so it exists only where the module is
installed.

<!-- reference: none -->

| Function | What |
|---|---|
| `nextbot2.locomotion.path_cost.New (spec)` | Makes a path cost function from a spec ([`ENT:PathCostSpec`](base-nextbot2.md#path-cost)), for `Path:Compute` |
| `nextbot2.locomotion.path_cost.Direct` | Present where the binary reads the engine's nav areas directly. `base_nextbot2` uses the native cost only when this is set and the class asks (`ENT.NativePathCost`). What it is beyond a flag was not determined |

## Being removed

!!! danger "Do not build on these"
    The two modules below are a Lua path follower and route planner for bot players. They
    are being retired, together with the convars `nb2_walker_follow_engine` and
    `ns_bots_follow_engine` that choose between them and the engine. Use the engine's
    follower, described at the top of this page. They are listed so that the reference
    matches the source; they are not documented in depth.

### nextbot2.locomotion.path_delegate

TF2's `PathFollower` re-made in Lua for a body that is not a NextBot: follows a list of
points and hands each tick's point to a walker.

<!-- reference: module nextbot2.locomotion.path_delegate lua/nextbot2/locomotion/path_delegate.lua -->

| Name | What |
|---|---|
| `RADIUS` | A tuning distance of the follower. Being removed |
| `ON` | A tuning distance of the follower. Being removed |
| `LOOKAHEAD` | How many waypoints ahead it looks for a clear line. Being removed |
| `REACH_HEIGHT` | The height within which a waypoint counts as stood on. Being removed |
| `LINE_OFF` | A tuning distance for being off the route's line. Being removed |
| `LINE_LEAD` | How far ahead on the line it is led back onto it. Being removed |
| `PROGRESS` | The progress it must make in `STALL_TIME` not to have stalled. Being removed |
| `STALL_TIME` | See `PROGRESS`. Being removed |
| `FOOTING_SPACING` | How far apart the floor under a straight walk is looked for. Being removed |
| `FOOTING_MAX` | The most places it is looked for. Being removed |
| `MOVING` | A status `Update` returns. Being removed |
| `REACHED` | A status `Update` returns. Being removed |
| `STUCK` | A status `Update` returns. Being removed |
| `WALKER` | The port a walker answers: `Position`, `Clear`, `Steer`, `Approach`. Being removed |
| `Trivial (points, from, near)` | Whether a planned route is the engine's two-point "no way found" path. Being removed |
| `Footing (from, to)` | The points at which the floor under a straight walk is looked for. Being removed |
| `Route (points)` | A route over waypoints. Being removed |
| `New (points, walker)` | A delegate following `points` for `walker`. Being removed |

### nextbot2.locomotion.nav_route

A route over the nav mesh planned in Lua.

<!-- reference: module nextbot2.locomotion.nav_route lua/nextbot2/locomotion/nav_route.lua -->

| Name | What |
|---|---|
| `MESH` | The port a mesh answers: `AreaAt`, `Neighbors`, `Center`, `Closest`. Being removed |
| `IMPASSABLE` | The cost of a step the walker cannot take. Being removed |
| `Plan (mesh, from, to, limits)` | The route's points and area ids, or `nil`. Being removed |
