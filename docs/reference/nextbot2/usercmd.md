# nextbot2.player.usercmd and commands

Two small server modules a bot player's class uses: `usercmd`, a player's keys for one tick
as a value, and `commands`, which splits a line of console commands.

## nextbot2.player.usercmd

**Realm:** server · **Source:** `lua/nextbot2/player/usercmd.lua`

A **user command** is what a client sends the server each tick: which buttons are down,
how it moves, where its eyes point. This module makes one as an immutable table, and writes
it onto the engine's `CUserCmd`. [`base_nextbot_player`](base-nextbot-player.md#the-user-command)
builds one for its bot player every tick; you make them to give a bot player exact keys
(`BOT:SetUserCmd`) or to change its command (`BOT:OnUserCmd`).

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
| `impulse` | number | `0` | A whole number from 0 to 255 |
| `weapon` | string | none | The weapon class to switch to |

`pitch` and `yaw` are given together or not at all. A command without them leaves the
player's eyes as they are.

A user command is a value: assigning to one of its fields raises an error. Make another
with `With` or `New`.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: module nextbot2.player.usercmd lua/nextbot2/player/usercmd.lua -->

### `nextbot2.player.usercmd.New (fields)`

<!-- reference: entry nextbot2.player.usercmd.New -->

```lua
local Usercmd = nextbot2.player.usercmd

local command = Usercmd.New (
	{
		buttons = { "attack", "duck" },
		forward = 200,
		pitch = 0,
		yaw = 90
	}
)
print (command.buttons) --> 5
```

### `nextbot2.player.usercmd.With (cmd, mask, impulse)`

<!-- reference: entry nextbot2.player.usercmd.With -->

```lua
local running = Usercmd.With (command, Usercmd.BUTTONS.speed)
```

### `nextbot2.player.usercmd.Apply (cmd, target, angle)`

<!-- reference: entry nextbot2.player.usercmd.Apply -->

```lua
hook.Add ("StartCommand", "example", function (ply, cmd)
	if not ply.ExampleCommand then return end
	Usercmd.Apply (ply.ExampleCommand, cmd, Angle)
end)
```

### `nextbot2.player.usercmd.BUTTONS`

<!-- reference: entry nextbot2.player.usercmd.BUTTONS -->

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
local mask = Usercmd.Buttons ({ "attack", "jump" }) --> 3
mask = Usercmd.Release (mask, "jump")
print (Usercmd.Has (mask, "jump")) --> false
```

### `nextbot2.player.usercmd.AnglesTo (eye, at)`

<!-- reference: entry nextbot2.player.usercmd.AnglesTo -->

With `Steer`, it walks a bot player toward a goal while it looks at an enemy:

```lua
local pitch, yaw = Usercmd.AnglesTo (me:EyePos (), enemy:WorldSpaceCenter ())
local _, moveYaw = Usercmd.AnglesTo (me:GetPos (), goal)
local forward, side = Usercmd.Steer (yaw, moveYaw, 200)

controller:SetUserCmd (me, { pitch = pitch, yaw = yaw, forward = forward, side = side })
```

<!-- reference: rest nextbot2.player.usercmd -->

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
