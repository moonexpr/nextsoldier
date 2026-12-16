# nextsoldier.locomotion

**Realm:** server · **Source:** `lua/nextsoldier/locomotion/`

Path cost strategies: how much each step of a path costs a particular kind of walker, and
which steps it cannot take. A strategy is a module with `StepCost (step, limits, bot)`,
which answers a cost or impassable, and `WalkerModel (limits, bot)`, the same cost as
plain parameters that the binary module can price with, link by link, without calling Lua.

In `StepCost`, `step` describes the move into an area
(`{ hasFrom, traversable, ladderLength, length, centerDistance, heightChange, fromCostSoFar, areaId }`),
`limits` the walker's body (`stepHeight`, `jumpHeight`, `deathDropHeight`, whether it
crouches and climbs ladders) and `bot` is `{ entIndex, now }`.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextsoldier.locomotion.path_walker

A strategy's walker model as a pricer of NextBot2's paths. On a server with the binary
module the walker is held natively; this file is its Lua twin, used where there is no
binary and by the debug layer's recorded costs.

<!-- reference: module nextsoldier.locomotion.path_walker lua/nextsoldier/locomotion/path_walker.lua -->

| Name | What |
|---|---|
| `IMPASSABLE` | The cost of a step the walker cannot take |
| `LimitsModel (limits, fields)` | Makes a walker model: the limits, with a strategy's fields over them |
| `Price (model, step)` | The total cost of a step on a model, or `IMPASSABLE` |
| `New (model)` | Returns `handle, twin`: a path spec's `pricer` and `pricerTwin`. The handle is `nil` where there is no binary. A model missing a number it needs is refused, naming the field |
| `NewPricer (model)` | The walker as a pricer for foundation's mesh search: the native handle, or a function pricing by the twin |

## nextsoldier.locomotion.path_ground

A plain walker's cost.

<!-- reference: module nextsoldier.locomotion.path_ground lua/nextsoldier/locomotion/path_ground.lua -->

| Name | What |
|---|---|
| `JUMP_PENALTY` | What a jump adds to a step's cost (read from its name and `WalkerModel`'s comment) |
| `WeightedCost (step, limits, preference)` | The cost with the distance weighed by a preference |
| `StepCost (step, limits, bot)` | The cost of a step, or impassable; uses no preference |
| `WalkerModel (limits, bot)` | The same cost as a walker's parameters |

## nextsoldier.locomotion.path_scatter

A cost that spreads bots over different routes: each bot favours different areas, and keeps
its choice for ten seconds so that repaths follow the same route.

<!-- reference: module nextsoldier.locomotion.path_scatter lua/nextsoldier/locomotion/path_scatter.lua -->

| Name | What |
|---|---|
| `AreaPreference (entIndex, areaId, now)` | A bot's preference for an area at a time |
| `StepCost (step, limits, bot)` | The cost of a step, weighed by the bot's preference for the area |
| `WalkerModel (limits, bot)` | The same cost as a walker's parameters |

## nextsoldier.locomotion.path_tfbot

The path cost of TF2's bots, with its spawn-room rule. Besides a step's usual fields it
reads `step.spawnRoomTeam`, and `bot` is
`{ entIndex, now, team, route, miniBoss, roundWon, winningTeam }`. A safest or retreat
route costs as a fastest one here.

<!-- reference: module nextsoldier.locomotion.path_tfbot lua/nextsoldier/locomotion/path_tfbot.lua -->

| Name | What |
|---|---|
| `DEFAULT_ROUTE` | A route type |
| `FASTEST_ROUTE` | A route type |
| `SAFEST_ROUTE` | A route type |
| `RETREAT_ROUTE` | A route type |
| `StepCost (step, limits, bot)` | The cost of a step, or impassable |
| `WalkerModel (limits, bot)` | The same cost as a walker's parameters |

## nextsoldier.locomotion.path_hl2

The cost of an HL2 engine NPC's body on a nav mesh generated for players: TF2's bot cost,
minus every move such a body cannot make (it does not crouch or jump). Also the limits of a
soldier on `base_nextsoldier`, which does both. It reads `step.attributes`, the area's
`NAV_MESH_*` flags.

<!-- reference: module nextsoldier.locomotion.path_hl2 lua/nextsoldier/locomotion/path_hl2.lua -->

| Name | What |
|---|---|
| `NAV_MESH_CROUCH` | The nav attribute of a crouch-only area |
| `NAV_MESH_JUMP` | The nav attribute of a jump-only area |
| `LIMITS` | An engine NPC's limits: it steps up 18 units and no further down, and neither crouches nor jumps |
| `SOLDIER_DROP_HEIGHT` | How deep a drop a soldier goes down, rappelling one that would kill a player |
| `SOLDIER_JUMP_HEIGHT` | How high a ledge a soldier jumps |
| `SOLDIER_LIMITS` | A soldier's limits: it crouches, jumps and climbs nav ladders |
| `MustCrouch (attributes)` | Whether a walker in an area of these attributes must crouch there |
| `StepCost (step, limits, bot)` | The cost of a step, or impassable |
| `WalkerModel (limits, bot)` | The same cost as a walker's parameters |
