# nextbot_walker

**Realm:** server · **Source:** `lua/nextbots/nextbot_walker/init.lua`

A ready-made bot player class, deriving from
[`base_nextbot_player`](base-nextbot-player.md): a bot player that walks where it is sent. Any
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
([how](locomotion.md#walking-a-bot-player-with-the-engines-follower)). It searches and dispatches
through its base's `BOT:ComputePath` and `BOT:DispatchVInputs`, which give the engine its body's measures.
A search refused by the tick's shared budget leaves the goal pending: it is asked for again each
tick, and `WalkStatus` answers `MOVING` meanwhile. Like every bot player, it needs the binary
module.

Its constants are read from the class: `nextbot2.player.Get ("nextbot_walker").UNREACHABLE`. Its
console commands, `nb2_walker_add` and `nb2_walker_goto`, are for superadmins and the server's
console, and are listed with the others on [Console](console.md).

The contract of each method and field (its description, parameters and returns) is written in the
source beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the
page shows only the overview and the example.

<!-- reference: methods BOT lua/nextbots/nextbot_walker -->

## Walking

### `BOT:WalkTo (me, goal)`

<!-- reference: entry BOT.WalkTo -->

### `BOT:WalkStatus (me)`

<!-- reference: entry BOT.WalkStatus -->

### `BOT:GetPaths (me)`

<!-- reference: entry BOT.GetPaths -->

### `BOT:FollowTo (me, goal)`

<!-- reference: entry BOT.FollowTo -->

### `BOT:FollowStatus (me)`

<!-- reference: entry BOT.FollowStatus -->

### `BOT:StopFollowing (me)`

<!-- reference: entry BOT.StopFollowing -->

## Its life and its command

### `BOT:StartCommand (me, cmd)`

<!-- reference: entry BOT.StartCommand -->

### `BOT:OnDeath (me, dmg)`

<!-- reference: entry BOT.OnDeath -->

### `BOT:OnSpawn (me)`

<!-- reference: entry BOT.OnSpawn -->

## Its class

### `BOT.InstallCommands (add, allowed, tell)`

<!-- reference: entry BOT.InstallCommands -->

### Its fields

<!-- reference: rest BOT -->
