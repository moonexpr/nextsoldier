# Other entities

**Realm:** server, except where noted · **Source:** `lua/entities/`

Three more entities ship with NextBot2: the map's annotation controller, a brush entity
from TF2 that GMod lacks, and a path-testing bench.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## info_annotator

The controller of the map's [nav annotations](world.md#nextbot2worldannotations). A map has
one: its own where a mapper placed it, else one NextBot2 makes as the map loads and again
after a cleanup. Reach it with `nextbot2.world.Annotator ()`.

```lua
-- close the nav areas within 128 units of a point for 30 seconds
nextbot2.world.Annotator ():Drop ({ kind = "no_pass", pos = Vector (0, 0, 0), radius = 128, life = 30 })
```

`Drop` takes `{ kind, pos, radius }` and, optionally, `life` (seconds), `factor`, `filter`
(a table with any of `classes`, `entities`, `players`, `teams`), `name`, `reason` and
`areas` (area ids given outright, instead of found by radius). It returns the annotation,
which has `Remove ()`.

For mappers: keyvalues `avoidfactor`, `preferfactor`, `startdisabled`; inputs `Enable`,
`Disable`, `Drop` (`"kind target radius [life]"`), `Remove` (a name), `RemoveAll`; outputs
`OnDropped`, `OnExpired`.

<!-- reference: methods ENT lua/entities/info_annotator.lua -->

| Name | What |
|---|---|
| `ENT.Type` | `"point"` |
| `ENT.Base` | `"base_point"` |
| `ENT:KeyValue (key, value)` | Reads its keyvalues |
| `ENT:Initialize ()` | Makes its annotation set |
| `ENT:Drop (spec)` | Drops an annotation now. Returns the annotation |
| `ENT:BriefBot (bot)` | What binds `bot`: `{ version, closed, factors, must }` |
| `ENT:BriefPathCost (bot)` | What the annotations binding `bot` price its path by (closed areas and factors), or `nil` where none does |
| `ENT:Think ()` | Expires annotations whose life is over |
| `ENT:InputEnable ()` | The `Enable` input |
| `ENT:InputDisable ()` | The `Disable` input |
| `ENT:InputRemove (value)` | The `Remove` input: removes the annotation named |
| `ENT:InputRemoveAll ()` | The `RemoveAll` input |
| `ENT:InputDrop (value)` | The `Drop` input: `"kind target radius [life]"`, at the named entity. A bad one drops nothing and says why |
| `ENT:AcceptInput (name, activator, caller, value)` | Routes an input to its `Input...` method |

## func_nav_prerequisite

TF2's brush entity: one `must_pass` annotation over the nav areas in its volume, so a bot's
route goes through it first. `TeamNum` (2 or 3) binds that team's bots alone; otherwise
every team's. `StartDisabled`, `Enable` and `Disable` work as TF2's. TF2's `Task`, `Entity`
and `Value` keys are not kept.

<!-- reference: methods ENT lua/entities/func_nav_prerequisite.lua -->

| Name | What |
|---|---|
| `ENT.Type` | `"brush"` |
| `ENT.Base` | `"base_brush"` |
| `ENT:KeyValue (key, value)` | Reads its keyvalues |
| `ENT:Initialize ()` | Sets it up, enabled unless it starts disabled |
| `ENT:InputEnable ()` | Drops its `must_pass` annotation, once |
| `ENT:InputDisable ()` | Removes its annotation |
| `ENT:AcceptInput (name, activator, caller, value)` | Routes an input to its `Input...` method |
| `ENT:OnRemove ()` | Removes its annotation |

## npc_pathfollower

A pathing bench on `base_nextbot2` that fights no one. The `ns_pathfollower` tool spawns
followers that stand idle or travel to where it is clicked; the console command
`ns_pathfollower_send fromX fromY fromZ toX toY toZ [seconds]` sends one from a point to
another and reports its route. It is a tool for testing paths, and a small example of an
entity with networked fields and three actions (`PathIdle`, `PathTravel`, `PathTask`).

<!-- reference: methods ENT lua/entities/npc_pathfollower -->

| Name | What |
|---|---|
| `ENT.Base` | `"base_nextbot2"` |
| `ENT.Type` | `"nextbot"` |
| `ENT.PrintName` | `"Path Follower"` |
| `ENT.Category` | `"NextSoldier"` |
| `ENT.Spawnable` | `false` |
| `ENT.NextBotDefaults` | `RagdollOnDeath = false` |
| `ENT.BodyDefaults` | Its model, a Combine soldier's |
| `ENT.Queries` | The yes-or-no queries the tool's checkboxes answer for it |
| `ENT.PathMessage` | The net message the server sends its path's points in, for its overlay |
| `ENT.MaxPathPoints` | `2047`: the most points sent |
| `ENT:NetworkedFields ()` | The base's fields and its own: overlay, behaviour, goal, heading, and each query's answer |
| `ENT:OnProfile ()` | A tool's follower takes the tool's model and hull |
| `ENT:Initialize ()` | The base's, then its own state |
| `ENT:InitialAction ()` | Its first action: a tool's waits idle, a probe's walks its points, a console's runs its task |
| `ENT:MayAct ()` | Whether its actions may steer it: alive, and no climb under way |
| `ENT:WantedBehavior ()` | `"Idle"` or `"Travel"`: what a tool's follower should be doing |
| `ENT:CalcDesiredSpeed ()` | It runs; a tool's only while it answers `ShouldHurry` yes |
| `ENT:OnUpdateAnimation ()` | Its animation |
| `ENT:Respond (name, yes)` | Sets what it answers a query, and shows it |
| `ENT:SetGoal (goal)` | Sends it to `goal` |
| `ENT:Stop ()` | Stops it where it is |
| `ENT:SendPath (path)` | Tells clients its path's points |
| `ENT:ShowPath (now)` | Keeps its overlay up to date |
| `ENT:UpdateToolBehavior ()` | Each update of a tool's follower |
| `ENT:GiveTask (goal, seconds)` | Gives a console's follower its task: reach `goal` within `seconds` |
| `ENT:UpdateTask ()` | Each update of its task |
| `ENT:FinishTask (status)` | Arrived or out of time: reports, then removes itself |
| `ENT:GiveProbe (points)` | Gives a probe's follower the points to walk |
| `ENT:UpdateProbe ()` | Each update of its probe |
| `ENT:FinishProbe ()` | Reports its probe, then removes itself |
| `ENT:DrawOverlay ()` | *Client.* Draws its path and heading |
