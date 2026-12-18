# nextsoldier.locomotion

**Realm:** server · **Source:** `lua/nextsoldier/locomotion/`

Path cost strategies: how much each step of a path costs a particular kind of walker, and
which steps it cannot take. A strategy is a module with `StepCost (step, limits, bot)`,
which answers a cost or impassable, and `WalkerModel (limits, bot)`, the same cost as
plain parameters that the binary module can price with, link by link, without calling Lua.
`StepCost` is the oracle the walker is tested against, and `WalkerModel` is what a path is priced
by on a server.

In `StepCost`, `step` describes the move into an area
(`{ hasFrom, traversable, ladderLength, length, centerDistance, heightChange, fromCostSoFar, areaId }`),
`limits` the walker's body (`stepHeight`, `jumpHeight`, `deathDropHeight`, whether it
crouches and climbs ladders) and `bot` is `{ entIndex, now }`. A strategy that reads more says so.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is filled
in, the page shows only the overview and the examples.

## nextsoldier.locomotion.path_walker

A strategy's walker model as a pricer of NextBot2's paths. On a server with the binary
module the walker is held natively; this file is its Lua twin, used where there is no
binary and by the debug layer's recorded costs.

<!-- reference: module nextsoldier.locomotion.path_walker lua/nextsoldier/locomotion/path_walker.lua -->

A strategy's model becomes the pricer and its twin a path spec carries:

```lua
local PathWalker = nextsoldier.locomotion.path_walker
local HL2 = nextsoldier.locomotion.path_hl2

local model = HL2.WalkerModel (HL2.SOLDIER_LIMITS, { entIndex = bot:EntIndex (), now = CurTime (), team = bot:Team () })
local pricer, twin = PathWalker.New (model)
local spec = { pricer = pricer, pricerTwin = twin }
```

<!-- reference: rest nextsoldier.locomotion.path_walker -->

## nextsoldier.locomotion.path_ground

A plain walker's cost, the one Left 4 Dead's zombies and TF2's Horseless Headless Horsemann
share.

<!-- reference: module nextsoldier.locomotion.path_ground lua/nextsoldier/locomotion/path_ground.lua -->

The first area of a search costs nothing, and a step up beyond the walker's jump is impassable:

```lua
local Ground = nextsoldier.locomotion.path_ground

local limits = { stepHeight = 18, jumpHeight = 64, deathDropHeight = 200 }
local step = { hasFrom = true, traversable = true, length = 100, heightChange = 32, fromCostSoFar = 0 }
print (Ground.StepCost (step, limits, {})) -- 600: a jump, its distance raised by five times itself
```

<!-- reference: rest nextsoldier.locomotion.path_ground -->

## nextsoldier.locomotion.path_scatter

A cost that spreads actors over different routes: each actor favours different areas, and keeps
its choice for ten seconds so that repaths follow the same route.

<!-- reference: module nextsoldier.locomotion.path_scatter lua/nextsoldier/locomotion/path_scatter.lua -->

Two actors weigh the same area differently:

```lua
local Scatter = nextsoldier.locomotion.path_scatter

print (Scatter.AreaPreference (1, 40, 0) ~= Scatter.AreaPreference (2, 40, 0)) -- true
```

<!-- reference: rest nextsoldier.locomotion.path_scatter -->

## nextsoldier.locomotion.path_tfbot

The path cost of `CTFBot`, with its spawn-room rule. Besides a step's usual fields it
reads `step.spawnRoomTeam`, and `bot` is
`{ entIndex, now, team, route, miniBoss, roundWon, winningTeam }`. A safest or retreat
route costs as a fastest one here.

<!-- reference: module nextsoldier.locomotion.path_tfbot lua/nextsoldier/locomotion/path_tfbot.lua -->

An actor is kept out of the enemy's spawn room until its team has won the round:

```lua
local TFBot = nextsoldier.locomotion.path_tfbot

local limits = { stepHeight = 18, jumpHeight = 72, deathDropHeight = 1000 }
local bot = { entIndex = 1, now = 0, team = TEAM_RED, route = TFBot.FASTEST_ROUTE }
local step = { hasFrom = true, traversable = true, length = 100, heightChange = 0, fromCostSoFar = 0,
	spawnRoomTeam = TEAM_BLUE }
print (TFBot.StepCost (step, limits, bot) == nextsoldier.locomotion.path_walker.IMPASSABLE) -- true
```

<!-- reference: rest nextsoldier.locomotion.path_tfbot -->

## nextsoldier.locomotion.path_hl2

The cost of an HL2 engine NPC's body on a nav mesh generated for players: the `CTFBot` cost,
minus every move such a body cannot make, since it neither crouches nor jumps. Also the limits
of a soldier on `base_nextsoldier`, which does both. It reads `step.attributes`, the area's
`NAV_MESH_*` flags.

<!-- reference: module nextsoldier.locomotion.path_hl2 lua/nextsoldier/locomotion/path_hl2.lua -->

An engine NPC cannot cross a crouch-only area, and a soldier can:

```lua
local HL2 = nextsoldier.locomotion.path_hl2

local bot = { entIndex = 1, now = 0, team = TEAM_RED, route = nextsoldier.locomotion.path_tfbot.FASTEST_ROUTE }
local step = { hasFrom = true, traversable = true, length = 100, heightChange = 0, fromCostSoFar = 0,
	spawnRoomTeam = 0, attributes = HL2.NAV_MESH_CROUCH }
print (HL2.StepCost (step, HL2.LIMITS, bot), HL2.StepCost (step, HL2.SOLDIER_LIMITS, bot)) -- -1 100
```

<!-- reference: rest nextsoldier.locomotion.path_hl2 -->
