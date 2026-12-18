# npc_pathfollower

**Realm:** shared entity; almost all of its methods are server only · **Source:** `lua/entities/npc_pathfollower/`

A pathing bench on `base_nextbot2` that fights no one. The `ns_pathfollower` tool spawns
followers that stand idle or travel to where it is clicked; the console command
`ns_pathfollower_send fromX fromY fromZ toX toY toZ [seconds]` sends one from a point to
another and reports its route. It is a tool for testing paths, and a small example of an
entity with networked fields and three actions (`PathIdle`, `PathTravel`, `PathTask`).

A follower serves one of three masters, and its first action follows from which: a tool's
follower waits for the tool's clicks and answers queries as the tool's checkboxes say, a
console's runs the task it is given and reports how it went, and `nb2_probe`'s walks the points
it is given and reports what it found. A console's follower and a probe's are removed once they
have reported; a tool's is not.

```lua
-- send a follower from one point to another, as ns_pathfollower_send does
local follower = ents.Create ("npc_pathfollower")
follower:SetPos (Vector (0, 0, 0))
follower:Spawn ()
follower:GiveTask (Vector (512, 0, 0), 30)

hook.Add ("NSPathFollowerDone", "watch", function (ent, report) PrintTable (report) end)
```

The contract of each method (its description, parameters and returns) is written in the source
beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the page
shows only the overview and the example.

<!-- reference: methods ENT lua/entities/npc_pathfollower -->

## Class fields

### `ENT.Type`

<!-- reference: entry ENT.Type -->

### `ENT.Base`

<!-- reference: entry ENT.Base -->

### `ENT.PrintName`

<!-- reference: entry ENT.PrintName -->

### `ENT.Category`

<!-- reference: entry ENT.Category -->

### `ENT.Spawnable`

<!-- reference: entry ENT.Spawnable -->

### `ENT.NextBotDefaults`

<!-- reference: entry ENT.NextBotDefaults -->

### `ENT.BodyDefaults`

<!-- reference: entry ENT.BodyDefaults -->

### `ENT.Queries`

<!-- reference: entry ENT.Queries -->

### `ENT.PathMessage`

<!-- reference: entry ENT.PathMessage -->

### `ENT.MaxPathPoints`

<!-- reference: entry ENT.MaxPathPoints -->

## Setup and hooks

What every follower answers, whichever its master.

### `ENT:OnProfile ()`

<!-- reference: entry ENT.OnProfile -->

### `ENT:Initialize ()`

<!-- reference: entry ENT.Initialize -->

### `ENT:GetInitialAction ()`

<!-- reference: entry ENT.GetInitialAction -->

### `ENT:NetworkedFields ()`

<!-- reference: entry ENT.NetworkedFields -->

### `ENT:MayAct ()`

<!-- reference: entry ENT.MayAct -->

### `ENT:GetDesiredSpeed ()`

<!-- reference: entry ENT.GetDesiredSpeed -->

### `ENT:GetAnimation ()`

<!-- reference: entry ENT.GetAnimation -->

## A tool's follower

It waits for the tool's clicks, answers queries as the tool's checkboxes say, and shows its clients
the path it follows.

### `ENT:WantedBehavior ()`

<!-- reference: entry ENT.WantedBehavior -->

### `ENT:Respond (name, yes)`

<!-- reference: entry ENT.Respond -->

### `ENT:SetGoal (goal)`

<!-- reference: entry ENT.SetGoal -->

### `ENT:Stop ()`

<!-- reference: entry ENT.Stop -->

### `ENT:SendPath (path)`

<!-- reference: entry ENT.SendPath -->

### `ENT:ShowPath (now)`

<!-- reference: entry ENT.ShowPath -->

### `ENT:UpdateToolBehavior ()`

<!-- reference: entry ENT.UpdateToolBehavior -->

### `ENT:DrawOverlay ()`

<!-- reference: entry ENT.DrawOverlay -->

## A console's follower

### `ENT:GiveTask (goal, seconds)`

<!-- reference: entry ENT.GiveTask -->

A console's follower is given its task once it has spawned. Its report is printed, saved and
handed to the hook `NSPathFollowerDone (follower, report)`.

### `ENT:UpdateTask ()`

<!-- reference: entry ENT.UpdateTask -->

### `ENT:FinishTask (status)`

<!-- reference: entry ENT.FinishTask -->

## A probe's follower

### `ENT:GiveProbe (points)`

<!-- reference: entry ENT.GiveProbe -->

A probe's follower has `ProbeManaged` set before it spawns. Its report is handed to the hook
`NSPathFollowerProbed (follower, report)`.

### `ENT:UpdateProbe ()`

<!-- reference: entry ENT.UpdateProbe -->

### `ENT:FinishProbe ()`

<!-- reference: entry ENT.FinishProbe -->

<!-- reference: rest ENT -->
