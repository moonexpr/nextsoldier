# nextbot2.contract

**Realm:** server · **Source:** `lua/nextbot2/contract.lua`

The core contract both bodies answer: a [`base_nextbot2`](base-nextbot2.md) entity, and a
[bot player](base-nextbot-player.md)'s input controller, whose every method takes the player
first (`me`). A behaviour written against these names runs on either body. An entity's other
methods are an NPC's alone ([What a bot player answers too](base-nextbot2.md#what-a-bot-player-answers-too)).

| On an entity | On a bot player |
|---|---|
| `me:FollowPath (goal)` | `nextbot2.player.InputController (me):FollowPath (me, goal)` |

A test in jaycemod (`tests/nextbot2_body_contract_test.lua`) holds both bodies to it: each defines
every name, a bot player's method takes the entity's parameters with `me` first, and both answer
alike in the cases it sets up.

<!-- reference: module nextbot2.contract lua/nextbot2/contract.lua -->

## `nextbot2.contract.CORE`

The methods both bodies answer, as a `core.port` (foundation's interface type) named
`"NextBot2 body"`. `CORE:Check (value)` refuses a value lacking one, naming each it lacks.

| Group | Methods |
|---|---|
| The move intents | `FollowPath (goal[, how])`, `ChasePath (target[, how])` and `PrecisePath (goal[, how])` keep one move ([nextbot2.locomotion.move](locomotion.md#nextbot2locomotionmove)); `GetMove ()`, `StopMoving ()`, `IsMoving ()`, `HasArrivedAt (goal, within)`, `DistanceTo (target)`, `FaceTowards (target)` |
| Enemies and sight | `GetEnemy ()`, `HasEnemy ()`, `CanSeeEntity (ent)` |
| Relations | `JoinFaction (faction)`, `LeaveFaction (faction)`, `GetFactions ()`, `GetDisposition (other)` |
| The spatial queries | `CanReach (goal[, route])`, `GetTravelDistance (goal[, route])`, `GetReachableAreas (range[, route])`, `GetNearestReachableArea (goal[, range[, route]])`, `GetTravelSpec ([route])`, `GetPaths ()` |

```lua
-- every name a behaviour for both bodies may call
for _, name in ipairs (nextbot2.contract.CORE:Methods ()) do print (name) end
```

## `nextbot2.contract.FIELDS`

The class fields both bodies read, each `nil` until a class sets it: `{ "Vision" }`, the class's
own vision, the keys its vision is made with (`ENT.Vision`, `BOT.Vision`).
