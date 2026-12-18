# nextbot_walker

**Realm:** server · **Source:** `lua/nextbots/nextbot_walker/init.lua`

A ready-made bot player class, deriving from
[`base_nextbot_player`](base-nextbot-player.md): a bot that walks where it is sent. Any
gamemode can put one in the game, from the console or from Lua.

```lua
local bot = assert (player.CreateNextBot2 ("Alice"))
local controller = nextbot2.player.InputController (bot)

controller:WalkTo (bot, Vector (512, 0, 0))

timer.Create ("walker_status", 1, 0, function ()
	if IsValid (bot) then print (controller:WalkStatus (bot)) end
end)
```

Its walks are the engine's: the path is searched for and followed by the engine, and nothing
of the walk runs in Lua
([how](locomotion.md#walking-a-bot-player-with-the-engines-follower)). Like every bot
player, it needs the binary module.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

<!-- reference: methods BOT lua/nextbots/nextbot_walker -->

## Walking

| Name | What |
|---|---|
| `BOT:WalkTo (me, goal)` | Sends the bot to `goal` (a Vector or `{ x, y, z }`). Returns its route's points, or `nil` when there is no route (`WalkStatus` is then `UNREACHABLE`) |
| `BOT:WalkStatus (me)` | How its walk stands: `MOVING`, `REACHED`, `STUCK`, `UNREACHABLE`, or `nil` when it was sent nowhere or its walk was ended by a death or a new life. A followed walk's status is the engine's word on its path, wherever the bot stands |
| `BOT:FollowTo (me, goal)` | What `WalkTo` calls: computes the path and has the engine drive the bot along it. Returns its path's points, or `nil` where the search found no way |
| `BOT:FollowStatus (me)` | What `WalkStatus` calls while the bot has a path, from [`engine.PathOutcome`](engine.md#bot-players): `REACHED` where the engine's follower arrived at the path's end, `STUCK` where it let the path go short of it (`"failed"`) or gave it up stuck (`"stuck"`), and `MOVING` until then. A path that is no longer valid and that the engine has no word on was let go of by something else, such as Lua or the mesh changing under it: that walk is `STUCK` too. Where the bot stands is not asked: at a ladder's foot it can be within a step of a goal above it |
| `BOT:GetPaths (me)` | **Returns** every path it follows, `{ path, owner }`s: the path the engine's follower walks it along, as its locomotion's (`"locomotion"`), then each action's. With no followed path, the base's |
| `BOT:StopFollowing (me)` | Lets go of its drive and the path it followed: its keys are its class's again |
| `BOT:StartCommand (me, cmd)` | While the engine's follower walks it, composes no command; otherwise the base's |
| `BOT:OnDeath (me, dmg)` | Ends its walk |
| `BOT:OnSpawn (me)` | The base's, then ends its walk |

## Class fields

| Name | What |
|---|---|
| `BOT.NAME` | `"nextbot_walker"`: the class's name |
| `BOT.Base` | `"base_nextbot_player"` |
| `BOT.MOVING` | `"moving"`: the status of a walk under way |
| `BOT.REACHED` | `"reached"`: the status of a walk that ended at its goal |
| `BOT.STUCK` | `"stuck"`: the status of a walk let go of short of its goal, given up stuck, or whose path something else let go of |
| `BOT.UNREACHABLE` | `"unreachable"`: the status of a walk with no path to its goal |
| `BOT.COMMANDS` | Its console commands by name: `nb2_walker_add`, `nb2_walker_goto` |
| `BOT.InstallCommands (add, allowed, tell)` | Adds each command with `add` (`concommand.Add`), run only for a caller `allowed (ply)`, answering through `tell (ply, text)`. NextBot2 calls it once the classes are loaded. Called with a dot |

## Console commands

Its constants are read from the class: `nextbot2.player.Get ("nextbot_walker").UNREACHABLE`.
The commands are for superadmins and the server console:

| Command | What |
|---|---|
| nb2_walker_add [name] | Puts a walker in the game, or says why none was made |
| nb2_walker_goto [x y z] | Sends every walker to the point, or with no arguments to where the caller looks |
