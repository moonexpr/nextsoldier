# nextbot_walker

**Realm:** server · **Source:** `lua/nextbots/nextbot_walker/init.lua`

A ready-made bot player class, deriving from
[`base_nextbot_player`](base-nextbot-player.md): a bot that walks where it is sent. Any
gamemode can put one in the game, from the console or from Lua.

```lua
local bot = nextbot2.player.Create ("nextbot_walker", "Alice")
local controller = nextbot2.player.InputController (bot)

controller:WalkTo (bot, Vector (512, 0, 0))

timer.Create ("walker_status", 1, 0, function ()
	if IsValid (bot) then print (controller:WalkStatus (bot)) end
end)
```

Where the binary module drives bot players, its walks are the engine's: the path is
searched for and followed by the engine, and nothing of the walk runs in Lua
([how](locomotion.md#walking-a-bot-player-with-the-engines-follower)).

!!! danger "The Lua walk is being removed"
    The class can also walk by a route planned and followed in Lua, chosen by the convar
    `nb2_walker_follow_engine`. That path, the convar, and the methods marked
    "being removed" below are being retired. Rely on `WalkTo` and `WalkStatus` only.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

<!-- reference: methods BOT lua/nextbots/nextbot_walker -->

## Walking

| Name | What |
|---|---|
| `BOT:WalkTo (me, goal)` | Sends the bot to `goal` (a Vector or `{ x, y, z }`). Returns its route's points, or `nil` when there is no route (`WalkStatus` is then `UNREACHABLE`) |
| `BOT:WalkStatus (me)` | How its walk stands: moving, reached, stuck (the three status values of `nextbot2.locomotion.path_delegate`), `UNREACHABLE`, or `nil` when it was sent nowhere or its walk was ended by a death or a new life |
| `BOT:FollowsEngine (me)` | Whether its walks are the engine's: the convar on, and the binary driving it |
| `BOT:FollowTo (me, goal)` | Sends it to `goal` by the engine's follower. Returns its path's points, or `nil` where the search found no way |
| `BOT:FollowStatus (me)` | How a walk by the engine's follower stands: moving while its path holds; once let go, reached where it stands at its goal, else stuck |
| `BOT:StopFollowing (me)` | Lets go of its drive and the path it followed: its keys are its class's again |
| `BOT:NewPath (me)` | A path follower for its walks: `Path ("follow")` |
| `BOT:PathClearance (me)` | Whether its hull fits the mesh's areas and openings: the host's `PathClearance` |
| `BOT:StartCommand (me, cmd)` | While the engine's follower walks it, composes no command; otherwise the base's |
| `BOT:OnDeath (me, dmg)` | Ends its walk |
| `BOT:OnSpawn (me)` | The base's, then ends its walk |

## Class fields

| Name | What |
|---|---|
| `BOT.NAME` | `"nextbot_walker"`: the class's name |
| `BOT.ROOT_NAME` | `"NextBotWalker"`: its root action's name |
| `BOT.Base` | `"base_nextbot_player"` |
| `BOT.Behavior` | `"NextBotWalker"` |
| `BOT.ROOT` | Its root action class: the base's update, then a tick of its walk |
| `BOT.UNREACHABLE` | `"unreachable"`: the status of a walk with no route |
| `BOT.FOLLOW_ARRIVE_RANGE` | `64`: how near its goal, across the ground, a path let go counts as reached |
| `BOT.FOLLOW_ARRIVE_HEIGHT` | `80`: the same, in height |
| `BOT.COMMANDS` | Its console commands by name: `nb2_walker_add`, `nb2_walker_goto` |
| `BOT.InstallCommands (add, allowed, tell)` | Adds each command with `add` (`concommand.Add`), run only for a caller `allowed (ply)`, answering through `tell (ply, text)`. NextBot2 calls it once the classes are loaded. Called with a dot |

## Console commands

Its constants are read from the class: `nextbot2.player.Get ("nextbot_walker").UNREACHABLE`.
The commands are for superadmins and the server console:

| Command | What |
|---|---|
| nb2_walker_add [name] | Puts a walker in the game |
| nb2_walker_goto [x y z] | Sends every walker to the point, or with no arguments to where the caller looks |

## Being removed

| Name | What |
|---|---|
| `BOT.FOLLOW_ENGINE_CONVAR` | `"nb2_walker_follow_engine"`. Being removed |
| `BOT.FOLLOW_ENGINE_DEFAULT` | `"1"`. Being removed |
| `BOT.FOOTING_DROP` | How far below a straight walk's line the floor is looked for. Being removed |
| `BOT.AREA_REACH` | How far from a point the mesh's area under it is looked for. Being removed |
| `BOT:NavMesh (me)` | The nav mesh as the Lua planner's port. Being removed |
| `BOT:WalkClear (me, from, to)` | Whether a straight walk is clear for its hull, with a floor all along it. Being removed |
| `BOT:WalkSteer (me, pos, point)` | The point it makes for on its way to `point`. Being removed |
| `BOT:PathWalker (me)` | What the Lua path delegate asks of it. Being removed |
| `BOT:UpdateWalk (me, now)` | A tick of its Lua walk. Being removed |
