# nextbot2.player.vinputcmd and commands

Two small server modules a bot player's class uses: `vinputcmd`, a player's keys for one tick
as a value, and `commands`, which splits a line of console commands.

## nextbot2.player.vinputcmd

**Realm:** server · **Source:** `lua/nextbot2/player/vinputcmd.lua`

A **VInputCmd** is a bot player's user command: what a client sends the server each tick,
which buttons are down, how it moves, where its eyes point and how far its mouse moved. The
binary's VInputs make the same shape each tick they are dispatched
([`nextbot2.engine.VInputCmd`](engine.md#nextbot2enginevinputcmd-ply)). This module makes one as an immutable table, and writes
it onto the engine's `CUserCmd`. [`base_nextbot_player`](base-nextbot-player.md#the-user-command)
builds one for its bot player every tick; you make them to give a bot player exact keys
(`BOT:SetVInputCmd`) or to change its command (`BOT:OnVInputCmd`).

### The fields

| Field | Type | Default | |
|---|---|---|---|
| `buttons` | number, or a list of names | `0` | Source's `IN_` bits as a mask, or a list of button names from `BUTTONS` |
| `forward` | number | `0` | Forward move, units a second |
| `side` | number | `0` | Side move, units a second; positive is to the right |
| `up` | number | `0` | Upward move, units a second |
| `pitch` | number | none | Eye pitch, degrees; positive looks down |
| `yaw` | number | none | Eye yaw, degrees; 0 is along +x |
| `roll` | number | none | Eye roll, degrees |
| `mousedx` | number | `0` | Mouse counts across this tick, a whole number in a `short`; positive turns right. Moves no eyes |
| `mousedy` | number | `0` | Mouse counts up and down, the same; positive looks down |
| `impulse` | number | `0` | A whole number from 0 to 255 |
| `weapon` | string | none | The weapon class to switch to |

`pitch` and `yaw` are given together or not at all. A command without them leaves the
player's eyes as they are.

A user command is a value: assigning to one of its fields raises an error. Make another
with `With` or `New`.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: module nextbot2.player.vinputcmd lua/nextbot2/player/vinputcmd.lua -->

### `nextbot2.player.vinputcmd.New (fields)`

<!-- reference: entry nextbot2.player.vinputcmd.New -->

```lua
local VInputCmd = nextbot2.player.vinputcmd

local command = VInputCmd.New (
	{
		buttons = { "attack", "duck" },
		forward = 200,
		pitch = 0,
		yaw = 90
	}
)
print (command.buttons) --> 5
```

### `nextbot2.player.vinputcmd.With (cmd, mask, impulse)`

<!-- reference: entry nextbot2.player.vinputcmd.With -->

```lua
local running = VInputCmd.With (command, VInputCmd.BUTTONS.speed)
```

### `nextbot2.player.vinputcmd.Apply (cmd, target, angle)`

<!-- reference: entry nextbot2.player.vinputcmd.Apply -->

```lua
hook.Add ("StartCommand", "example", function (ply, cmd)
	if not ply.ExampleCommand then return end
	VInputCmd.Apply (ply.ExampleCommand, cmd, Angle)
end)
```

### `nextbot2.player.vinputcmd.BUTTONS`

<!-- reference: entry nextbot2.player.vinputcmd.BUTTONS -->

| Button | Bit | Button | Bit | Button | Bit |
|---|---|---|---|---|---|
| attack | 1 | moveleft | 512 | walk | 262144 |
| jump | 2 | moveright | 1024 | zoom | 524288 |
| duck | 4 | attack2 | 2048 | weapon1 | 1048576 |
| forward | 8 | run | 4096 | weapon2 | 2097152 |
| back | 16 | reload | 8192 | bullrush | 4194304 |
| use | 32 | alt1 | 16384 | grenade1 | 8388608 |
| cancel | 64 | alt2 | 32768 | grenade2 | 16777216 |
| left | 128 | score | 65536 | | |
| right | 256 | speed | 131072 | | |

A mask is made of names by `Buttons`, and read and changed a button at a time by `Has`, `Press`
and `Release`:

```lua
local mask = VInputCmd.Buttons ({ "attack", "jump" }) --> 3
mask = VInputCmd.Release (mask, "jump")
print (VInputCmd.Has (mask, "jump")) --> false
```

### `nextbot2.player.vinputcmd.AnglesTo (eye, at)`

<!-- reference: entry nextbot2.player.vinputcmd.AnglesTo -->

With `Steer`, it walks a bot player toward a goal while it looks at an enemy:

```lua
local pitch, yaw = VInputCmd.AnglesTo (me:EyePos (), enemy:WorldSpaceCenter ())
local _, moveYaw = VInputCmd.AnglesTo (me:GetPos (), goal)
local forward, side = VInputCmd.Steer (yaw, moveYaw, 200)

controller:SetVInputCmd (me, { pitch = pitch, yaw = yaw, forward = forward, side = side })
```

<!-- reference: rest nextbot2.player.vinputcmd -->

## nextbot2.player.commands

**Realm:** server · **Source:** `lua/nextbot2/player/commands.lua`

Splits console text the way the engine does, for the commands a bot player runs
([`BOT:RunCommand`](base-nextbot-player.md#console-commands)).

<!-- reference: module nextbot2.player.commands lua/nextbot2/player/commands.lua -->

```lua
local Commands = nextbot2.player.commands

local commands = Commands.Parse ('say "hello; there"; +duck')
print (#commands, commands [1].name, commands [2].name) --> 2 say +duck
print (Commands.Hold (0, "+jump"))                      --> 2
```

<!-- reference: rest nextbot2.player.commands -->
