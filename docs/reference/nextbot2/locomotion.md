# nextbot2.locomotion

**Realm:** server · **Source:** `lua/nextbot2/locomotion/`

How a bot gets from one place to another.

- A **`base_nextbot2` entity** moves by three intents, `ENT:FollowPath`, `ENT:ChasePath` and
  `ENT:PrecisePath`, documented under [base_nextbot2](base-nextbot2.md#movement): a behaviour
  asks once, its locomotion keeps the move, and the behaviours hear how it ends
  (`nextbot2.locomotion.move`, below). The same verbs are on `me.loco`. Its paths are GMod's
  `PathFollower`, calibrated by [pursuit mode](extensions.md#nextbot2extensionspursuit).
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
local measures = controller:GetBodyMeasures (bot)
nb2.SetBodyMeasures (bot, measures)

-- 2. Search for the path. Path ("follow") is a PathFollower calibrated to follow.
local path = Path ("follow")
local found = nb2.ComputePath (
	path,
	bot,
	goal,
	{
		clearance = nextbot2.host.current:PathClearance (bot),
		annotations = controller:GetPricedAnnotations (bot),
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
local outcome = nb2.PathOutcome (bot) -- "arrived", "failed", "stuck", or nil while under way
nb2.StopDriving (bot)
```

Notes on those calls:

- All of them are on [`nextbot2.engine`](engine.md) and exist only where the binary is bound,
  on win64 and linux64 servers. On linux64, following a path has been checked live on one map
  only, `ctf_2fort`.
- `engine.DrivePathRefused` is set when the binary could not read GMod's own `Path:Update` in
  the running server; it says why, and `engine.Drive` then takes no `path`. No bot player is
  made on such a server ([`nextbot2.player.Refused`](player.md#nextbot2playerrefused)), so a
  bot's class need not check it.
- `engine.ComputePath` returns a second value where `fit` was given: how many points were
  moved to fit the body, or a string saying why the path was left as the engine laid it.
- While a bot is driven, its class must not write its own user command: `nextbot_walker`
  returns early from `BOT:StartCommand` while it follows.
- `path:IsValid ()` turns false when the follower lets the path go, whether it arrived, failed
  or was given up stuck; `engine.PathOutcome` says which.
- A ladder on the path is climbed by the drive, up or down. A nav ladder is taken down only from
  a top area that lists it at its down side; NavGen+'s repair lists each ladder where its areas
  lack it (`navgenplus.mesh.ladders.Reconnect`).
- A search for a bot player in water, or off the mesh, starts from the area nearest it, not the
  last area it stood in.
- To share the per-tick search budget with every other bot, call
  [`Path.ComputeBudgeted`](extensions.md#pathcomputebudgeted-follower-bot-goal-spec) or
  [`BOT:ComputePath`](base-nextbot-player.md#paths) instead of `engine.ComputePath`.
- `interval` is the server's tick interval, from GMod's own `engine.TickInterval ()`.

## nextbot2.locomotion.clearance

Where a body's hull fits the nav mesh: whether it stands in each area, and crosses each link
into the next. The binary module measures it with the engine's own traces, a part of each tick
(`nextbot2_clearance_ms`), and keeps every verdict; a path search reads them without calling
Lua. Only the world and the brushes that never move (`func_brush`, `func_wall`) count: a door,
a prop or a player across the way does not.

A search measures nothing itself. An area or link not measured yet is taken to fit, and is
measured first in the ticks after, so a path found before its body's clearance is warm may lead
where the body does not fit. Ask `IsWarm ()` first where that matters.

<!-- reference: module nextbot2.locomotion.clearance lua/nextbot2/locomotion/clearance.lua -->

| Name | What |
|---|---|
| `OfBody (entity, mask[, climb])` | The clearance of the entity's hull (a player's standing one, any other entity's collision bounds) under a trace mask: what a path's `spec.clearance` takes. Where the entity has a `CrouchHeight`, it is measured crouched where the mesh says to crouch. `climb`: how high it climbs over what stands across a link. `nil` where the binary measures none, for the reason in `nextbot2.engine.HullClearanceRefused` |
| `ForgetVerdicts ()` | Drops every verdict at once, to be measured again. Call it whenever what stands on the mesh has changed: a brush switched on or off, moved, made or removed |
| `RereadMesh ()` | Has the mesh read again at the next tick, as its links changed. What is as it was keeps its verdicts. The mesh is read again without it when its areas are more or fewer, and within a second of a search meeting a link it lacks |

The clearance `OfBody` returns answers:

| Method | Returns |
|---|---|
| `clearance:Area (area)` | `fits`, `measured`: whether the body stands in the area, and whether that has been measured yet |
| `clearance:Link (from, to)` | `fits`, `measured`: whether the body crosses from one area into the other |
| `clearance:IsWarm ()` | Whether every area and link of the mesh has been measured |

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

## nextbot2.locomotion.move

The move a behaviour asks its locomotion for, and how it settles. A behaviour gives an intent
once (`me:FollowPath (goal)`, on either body) and hears how it ended; its locomotion holds the path, steps
it each tick and tells the behaviours:

| Event | |
|---|---|
| `OnMoveToSuccess (me, move)` | It arrived |
| `OnMoveToFailure (me, move, reason)` | It cannot get there; `reason` one of the `FAIL_*` below. Both bodies give the reason their engine gives: `FAIL_NO_PATH_EXISTS` where the search finds no way, `FAIL_STUCK` where an entity's locomotion is stuck (GMod's `IsStuck`), or the engine's follower lets a bot player's path go short of its end, or the drive gives it up after the bot was stuck for 3 s |

`move` is the value the intent returned, so an action tells its own move from one asked before
it. A move replaced by another, or stopped, ends quietly. Where `move` is `nil`, the event came
from a path the action follows itself (GMod's `PathFollower` raising Valve's events), not from
its locomotion. Nothing obliges a behaviour to use this: an action may still keep its own
`PathFollower`, or take one step each update through its locomotion component
(`me.state.loco:Follow (goal, tolerance, now)`) for its status.

<!-- reference: module nextbot2.locomotion.move lua/nextbot2/locomotion/move.lua -->

| Name | What |
|---|---|
| `CHASE` | A move toward a moving target: led and planned again often |
| `FOLLOW` | A move toward a goal that stands |
| `PRECISE` | A move to a spot to stand on exactly |
| `DEFAULT_ROUTE` | The route a move takes when it names none: its body's own pricing |
| `SUCCESS` | `"OnMoveToSuccess"` |
| `FAILURE` | `"OnMoveToFailure"` |
| `FAIL_NO_PATH_EXISTS` | `0`: there is no way there |
| `FAIL_STUCK` | `1`: it got stuck on the way |
| `Arrived (pos, goal, within, height)` | **Returns** whether a body at `pos` has come to `goal`: within `within` units across the ground, `goal` no further below its feet than `height` nor further above them than `within`. The one rule both bodies arrive by (`HasArrivedAt`) |
| `Mover (tell[, routes])` | A bot's mover. `tell (event, move, reason)` raises the event; `routes` is the set of route names it takes (`{ default = true }` where not given). Its methods: `Start (kind, goal[, how])` → the move (`how`: `tolerance`, `route`; an unknown kind or route refused; the same kind, route and goal again answers the move under way), `Current ()`, `Stop ()` (ends it quietly), `Settle (status[, reason])` (a status of a locomotion's step: `"reached"` tells success; `"unreachable"` tells failure with `FAIL_NO_PATH_EXISTS`, `"obstacle"` with `FAIL_STUCK`, and `"failed"` with the reason given, `FAIL_NO_PATH_EXISTS` where none is; the move is cleared before it tells) |

## Moves a locomotion keeps

A `base_nextbot2` entity's locomotion (`me.loco`) keeps a move for its behaviours, on
[nextbot2.locomotion.move](#nextbot2locomotionmove): the same move the entity's own intents keep
(`ENT:FollowPath`). A step taken through its locomotion component (`me.state.loco:Follow`,
`Chase`, `Precise`) takes the wheel back: the kept move ends quietly. On a NextBot not on
`base_nextbot2`, or whose locomotion keeps no move, each verb raises an error saying so.

<!-- reference: methods LocoMeta=loco lua/entities/base_nextbot2/locomotion/sv_locomotion.lua -->

| Name | |
|---|---|
| `loco:FollowPath (goal[, how])` | Keeps a move to `goal` (a Vector or an entity). `how`: `tolerance`, `route` (a name in `ENT.Routes`). **Returns** the move; asked again with the same goal and route, the move under way |
| `loco:ChasePath (target[, how])` | Keeps a chase of `target` |
| `loco:PrecisePath (goal[, how])` | Keeps a move to stand on `goal` exactly |
| `loco:StopMoving ()` | Ends the kept move quietly |
| `loco:GetMove ()` | **Returns** the kept move, or `nil` |

## nextbot2.locomotion.retreat_search

Where to retreat to from a threat, over a nav mesh: Left 4 Dead 2's retreat search. The
reachable area farthest from the threat is the goal, and the walk there the cheapest by its
length, its climbs and how near the threat it passes.

<!-- reference: module nextbot2.locomotion.retreat_search lua/nextbot2/locomotion/retreat_search.lua -->

| Name | What |
|---|---|
| `MESH` | The methods a mesh must answer: `AreaAt (p)`, `Neighbors (id)`, `Center (id)`, `Closest (id, p)`, as [navmesh_port](world.md#nextbot2worldnavmesh_port)'s does |
| `DANGER_RANGE` | A step within this range of the threat costs extra, most at the threat and nothing at the range |
| `DANGER_WEIGHT` | What a step at the threat costs |
| `CLIMB_WEIGHT` | What each unit of height a step climbs or drops costs |
| `PlanRetreat (mesh, from, threat, range, limits)` | The goal's point and the walk's area ids, or `nil` where there is nowhere to go. Considers the areas within `range` of `from`, never the threat's own area nor one beyond it; each step held to `limits.climb` and `limits.drop`, the most it rises or falls from one area onto the next. An error where `mesh` lacks a method of `MESH` |

## nextbot2.locomotion.straight_walk

Two checks for a body that walks straight at a near goal where it can: where the floor under
the walk is looked for, and whether a computed path is only a straight line. Points are
`{ x, y, z }`.

<!-- reference: module nextbot2.locomotion.straight_walk lua/nextbot2/locomotion/straight_walk.lua -->

| Name | What |
|---|---|
| `RADIUS` | `48`: a path's first point is where its body stands when it is within this |
| `FOOTING_SPACING` | `24`: how far apart the floor under a straight walk is looked for |
| `FOOTING_MAX` | `12`: the most places it is looked for; a longer walk spaces them wider |
| `Footing (from, to)` | The points between `from` and `to`, evenly spaced and at the line's height, at which to look for a floor. A clear line has a floor all along it, not only room to pass |
| `Trivial (points, from, near)` | Whether a computed path is the one `Path:Compute` builds when it finds no way: two points, the first within `RADIUS` of `from` and the goal farther than `near`. Walking it runs the body straight into whatever lies between |

## nextbot2.locomotion.path_cost

Published by the binary module, not by a Lua file, so it exists only where the module is
installed.

<!-- reference: none -->

| Function | What |
|---|---|
| `nextbot2.locomotion.path_cost.New (spec)` | Makes a path cost function from a spec ([`ENT:GetPathCostSpec`](base-nextbot2.md#path-cost)), for `Path:Compute` |
| `nextbot2.locomotion.path_cost.Direct` | Present where the binary reads the engine's nav areas directly. `base_nextbot2` uses the native cost only when this is set and the class asks (`ENT.NativePathCost`). What it is beyond a flag was not determined |
