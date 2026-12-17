# npc_pathfollower

**Realm:** shared entity; almost all of its methods are server only · **Source:** `lua/entities/npc_pathfollower/`

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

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
