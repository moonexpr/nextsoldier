# nextbot2.locomotion

**Realm:** server · **Source:** `lua/nextbot2/locomotion/`

How an actor gets from one place to another.

- A **`base_nextbot2` entity** moves by three intents, `ENT:FollowPath`, `ENT:ChasePath` and
  `ENT:PrecisePath`, documented under [base_nextbot2](base-nextbot2.md#movement): a behaviour
  asks once, its locomotion keeps the move, and the behaviours hear how it ends
  (`nextbot2.locomotion.move`, below). The same verbs are on `me.loco`. Its paths are GMod's
  `PathFollower`, calibrated by [pursuit mode](extensions.md#nextbot2extensionspursuit).
- A **bot player** is walked by the engine's own path follower. See below.
- A **flyer** (a physics body, as HL2's scanner) uses `nextbot2.locomotion.flight`.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, the Lua's as annotations and the binary's in its Rust, and the site fills it in
under each section. On GitHub, where nothing is filled in, the page shows only the overview and
the examples.

## Walking a bot player with the engine's follower

A bot player's path across the nav mesh is searched for and followed by the binary module.
Nothing of the walk runs in Lua: no route is planned, no steering is done, and no user
command is composed while its virtual inputs (VInputs) are dispatched. The calls, as a class on `base_nextbot_player` makes
them in one of its methods (`self` the input controller, `me` the bot player), as
[`nextbot_walker`](nextbot-walker.md) does:

```lua
local profile = self.LocomotionDefaults

-- 1. Search for the path. Path ("follow") is a PathFollower calibrated to follow.
local path = Path ("follow")
local found = self:ComputePath (
	me,
	path,
	goal,
	{
		clearance = self:PathClearance (me),
		jumpHeight = profile.MaxJumpHeight,
		deathDropHeight = profile.DeathDropHeight
	}
)

-- 2. Dispatch the bot's VInputs along it. From here its keys are the engine's.
if found and path:IsValid () then
	self:DispatchVInputs (
		me,
		{
			now = CurTime (),
			interval = engine.TickInterval (),
			speed = profile.RunSpeed,
			pan = { frequency = 2, damping = 1, pursuit = 1 },
			path = path
		}
	)
end

-- 3. Later: how it ended, and letting go.
local outcome = nextbot2.engine.PathOutcome (me) -- "arrived", "failed", "stuck", or nil while under way
nextbot2.engine.StopDispatchingVInputs (me)
```

Notes on those calls:

- The class never tells the binary its body's measures. Its base gives them
  ([`BOT:GetBodyMeasures`](base-nextbot-player.md#paths)) once a life, before the life's first
  search or dispatch, and `BOT:ComputePath` fills the spec's `fit` with them, so the path is laid
  where that body fits. The raw calls, `nextbot2.engine.SetBodyMeasures` and a spec's `fit` passed
  to `nextbot2.engine.ComputePath`, are for a bot player with no class, such as one
  `nextbot2.engine.CreateBotPlayer` makes alone.
- `BOT:ComputePath` searches under the per-tick budget every actor's searches share
  ([`Path.ComputeBudgeted`](extensions.md#pathcomputebudgeted-follower-bot-goal-spec)), so it
  answers `nil` where this tick's budget is spent: ask again the next tick.
- The engine's calls are on [`nextbot2.engine`](engine.md) and exist only where the binary is
  bound, on win64 and linux64 servers. On linux64, following a path has been checked live on two
  maps, `ctf_2fort` and `gm_construct`.
- `engine.DispatchVInputsPathRefused` is set when the binary could not read GMod's own
  `Path:Update` in the running server, or when that server's path cost reads a nav ladder's length
  at another offset than an actor's climb reads it. It says why, and `engine.DispatchVInputs` then
  takes no `path`; it refuses only the path, and commands with a `target` are still dispatched. No
  bot player is made on such a server ([`nextbot2.player.Refused`](player.md#nextbot2playerrefused)),
  so an actor's class need not check it.
- `engine.ComputePath` returns a second value where `fit` was given: how many points were
  moved to fit the body, or a string saying why the path was left as the engine laid it.
- While an actor's VInputs are dispatched, its class must not write its own user command: `nextbot_walker`
  returns early from `BOT:StartCommand` while it follows.
- `path:IsValid ()` turns false when the follower lets the path go, whether it arrived, failed
  or was given up stuck; `engine.PathOutcome` says which.
- A ladder on the path is climbed by the dispatched VInputs, up or down. A nav ladder is taken down only from
  a top area that lists it at its down side; NavGen+'s repair lists each ladder where its areas
  lack it (`navgenplus.mesh.ladders.Reconnect`).
- A search for a bot player in water, or off the mesh, starts from the area nearest it in place
  of the last area it stood in. Where the binary could not find that last area in the running
  server, `engine.PathStartRefused` says why, and every search starts from the last area however
  far behind. Where the actor's `GetPos` or `navmesh.GetNearestNavArea` raises, `engine.ComputePath`
  raises an error naming it.
- `interval` is the server's tick interval, from GMod's own `engine.TickInterval ()`.

## nextbot2.locomotion.clearance

Where a body's hull fits the nav mesh: whether it stands in each area, and crosses each link
into the next. The binary module measures it with the engine's own traces, a part of each tick
(`nextbot2_clearance_ms`), and keeps every verdict; a path search reads them without calling
Lua. Only the world and the brushes that never move (`func_brush`, `func_wall`) count. A door,
a prop or a player across the way does not.

A search measures nothing itself. An area or link not measured yet is taken to fit, and is
measured first in the ticks after, so a path found before its body's clearance is warm may lead
where the body does not fit. Ask `IsWarm ()` first where that matters.

<!-- reference: module nextbot2.locomotion.clearance lua/nextbot2/locomotion/clearance.lua -->

A body's path spec carries its clearance, and the mode hosting NextBot2 tells the module when
the mesh changes:

```lua
local Clearance = nextbot2.locomotion.clearance

local spec = { clearance = Clearance.OfBody (bot, MASK_NPCSOLID), jumpHeight = 64, deathDropHeight = 200 }

-- A func_brush was switched off: every verdict is measured again.
Clearance.ForgetVerdicts ()
```

<!-- reference: rest nextbot2.locomotion.clearance -->

### The clearance

<!-- reference: handle HullClearance native/src/nb_locomotion/clearance_bind.rs -->

`OfBody` returns a handle of the binary's. Its answers are the ones a search reads.

<!-- reference: rest HullClearance -->

## nextbot2.locomotion.flight

A physics flyer's locomotion, as HL2's physics flying NPCs move: the binary flies a physics
box toward where the actor is asked to go, over the map's air nodes, keeping a hover height.
It plans no nav path and climbs nothing. The entity
[`nextbot_cscanner`](nextbot-cscanner.md) is built on it.

<!-- reference: module nextbot2.locomotion.flight lua/nextbot2/locomotion/flight.lua -->

A class makes it as its locomotion component, in place of the base's, as `nextbot_cscanner`
does:

```lua
local Flight = nextbot2.locomotion.flight

ENT.NextBotOverrideComponents =
{
	locomotion =
	{
		make = function (bot)
			return Flight.New (
				bot,
				{
					speed = 400,
					hover = 64,
					mins = Vector (-8, -8, -8),
					maxs = Vector (8, 8, 8),
					hull = HULL_TINY_CENTERED,
					random = math.random,
					look = function (bot) return nil end,
					alarmed = function (bot) return false end
				}
			)
		end
	}
}
```

<!-- reference: rest nextbot2.locomotion.flight -->

### The locomotion

<!-- reference: class nextbot2.locomotion.flight.Locomotor lua/nextbot2/locomotion/flight.lua -->

Its methods answer the locomotion interface of
[`nextbot2.components`](components.md), so the actor asks them as it asks a walker's. Its orders
are its own: `Cmd_FlyTo` and `Cmd_Hover`.

<!-- reference: rest nextbot2.locomotion.flight.Locomotor -->

## nextbot2.locomotion.move

The move a behaviour asks its locomotion for, and how it settles. A behaviour gives an intent
once (`me:FollowPath (goal)`, on either body) and hears how it ended. Its locomotion holds the
path, steps it each tick and tells the behaviours one of two events:

- `OnMoveToSuccess (me, move)` where it arrived.
- `OnMoveToFailure (me, move, reason)` where it cannot get there, `reason` one of the `FAIL_*`.
  Both bodies give the reason their engine gives: `FAIL_NO_PATH_EXISTS` where the search finds
  no way, and `FAIL_STUCK` where an entity's locomotion is stuck (GMod's `IsStuck`), where the
  engine's follower lets a bot player's path go short of its end, or where the dispatched VInputs give
  the path up after the actor was stuck for 3 s.

`move` is the value the intent returned, so an action tells its own move from one asked before
it. A move replaced by another, or stopped, ends quietly. Where `move` is `nil`, the event came
from a path the action follows itself (GMod's `PathFollower` raising Valve's events), and not
from its locomotion. Nothing obliges a behaviour to use this: an action may still keep its own
`PathFollower`, or take one step each update through its locomotion component
(`me.state.loco:Follow (goal, tolerance, now)`) for its status.

<!-- reference: module nextbot2.locomotion.move lua/nextbot2/locomotion/move.lua -->

An action asks once as it starts, and tells its own move by the value it kept:

```lua
local Move = nextbot2.locomotion.move

function Patrol:OnStart (me)
	self.move = me:FollowPath (self.post, { tolerance = 32, route = Move.DEFAULT_ROUTE })
	return self:Continue ()
end

function Patrol:OnMoveToFailure (me, move, reason)
	if move ~= self.move then return self:TryContinue () end
	if reason == Move.FAIL_STUCK then return self:Done ("Stuck on the way") end
	return self:Done ("No way to my post")
end
```

<!-- reference: rest nextbot2.locomotion.move -->

### The mover

<!-- reference: class nextbot2.locomotion.move.MoverClass lua/nextbot2/locomotion/move.lua -->

Each body keeps one mover, which its locomotion starts and settles. A behaviour never holds it:
it asks the body's intents, which answer with the move the mover keeps.

<!-- reference: rest nextbot2.locomotion.move.MoverClass -->

## Moves a locomotion keeps

A `base_nextbot2` entity's locomotion (`me.loco`) keeps a move for its behaviours, on
[nextbot2.locomotion.move](#nextbot2locomotionmove): the same move the entity's own intents keep
(`ENT:FollowPath`). A step taken through its locomotion component (`me.state.loco:Follow`,
`Chase`, `Precise`) takes the wheel back, and the kept move ends quietly. On a NextBot not on
`base_nextbot2`, or whose locomotion keeps no move, each verb raises an error saying so.

<!-- reference: methods LocoMeta=loco lua/entities/base_nextbot2/locomotion/sv_locomotion.lua -->

```lua
local move = me.loco:ChasePath (enemy)
print (me.loco:GetMove () == move) -- true, until it settles or is stopped
me.loco:StopMoving ()
```

<!-- reference: rest loco -->

## nextbot2.locomotion.retreat_search

Where to retreat to from a threat, over a nav mesh: Left 4 Dead 2's retreat search. The
reachable area farthest from the threat is the goal, and the walk there the cheapest by its
length, its climbs and how near the threat it passes. A walker that plans in Lua asks it, as
NextSoldier's bot player does.

<!-- reference: module nextbot2.locomotion.retreat_search lua/nextbot2/locomotion/retreat_search.lua -->

GMod's own mesh answers `MESH` through
[navmesh_port](world.md#nextbot2worldnavmesh_port):

```lua
local RetreatSearch = nextbot2.locomotion.retreat_search

local mesh = nextbot2.world.navmesh_port.MeshPort (navmesh, Vector, 128)
local goal, areas = RetreatSearch.PlanRetreat (mesh, bot:GetPos (), enemy:GetPos (), 1500, { climb = 64, drop = 200 })
if goal then bot:FollowPath (Vector (goal.x, goal.y, goal.z)) end
```

<!-- reference: rest nextbot2.locomotion.retreat_search -->

## nextbot2.locomotion.straight_walk

Two checks for a body that walks straight at a near goal where it can: where the floor under
the walk is looked for, and whether a computed path is only a straight line. Points are
`{ x, y, z }`.

<!-- reference: module nextbot2.locomotion.straight_walk lua/nextbot2/locomotion/straight_walk.lua -->

A walk of 120 units is looked at for a floor every 24:

```lua
local StraightWalk = nextbot2.locomotion.straight_walk

local points = StraightWalk.Footing ({ x = 0, y = 0, z = 0 }, { x = 120, y = 0, z = 0 })
print (#points, points [1].x) -- 4 24
```

<!-- reference: rest nextbot2.locomotion.straight_walk -->

## nextbot2.locomotion.path_cost

Published by the binary module, and by no Lua file, so it exists only where the module is
installed. `engine.ComputePath` prices a path by the same spec in the engine's own search, so a
class seldom needs a cost function of its own.

<!-- reference: rust-fn nextbot2.locomotion.path_cost native/src/nb_locomotion/path_cost_bind.rs -->

```lua
local PathCost = nextbot2.locomotion.path_cost

if PathCost and PathCost.Direct then
	path:Compute (bot, goal, PathCost.New ({ jumpHeight = 64, deathDropHeight = 200 }))
end
```

### `nextbot2.locomotion.path_cost.New (spec)`

<!-- reference: entry nextbot2.locomotion.path_cost.New -->

The spec's fields are those of [`ENT:GetPathCostSpec`](base-nextbot2.md#path-cost).

### `nextbot2.locomotion.path_cost.Direct`

<!-- reference: entry nextbot2.locomotion.path_cost.Direct -->

<!-- reference: rest nextbot2.locomotion.path_cost -->
