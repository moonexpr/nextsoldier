# nextbot2.player.usercmd and commands

Two small server modules a bot player's class uses: `usercmd`, a player's keys for one tick
as a value, and `commands`, which splits a line of console commands.

## nextbot2.player.usercmd

**Realm:** server · **Source:** `lua/nextbot2/player/usercmd.lua`

A **user command** is what a client sends the server each tick: which buttons are down,
how it moves, where its eyes point. This module makes one as an immutable table, and writes
it onto the engine's `CUserCmd`. [`base_nextbot_player`](base-nextbot-player.md#the-user-command)
builds one for its bot every tick; you make them to give a bot exact keys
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

<!-- reference: module nextbot2.player.usercmd lua/nextbot2/player/usercmd.lua -->

### `nextbot2.player.usercmd.New (fields)`

Makes a user command from a table of the fields above.

| Parameter | Type | |
|---|---|---|
| `fields` | table | Any of the fields; the rest take their defaults |

**Returns** the user command.

**Errors** on an unknown field, a field of the wrong type (a mask that is negative or not
whole, an impulse outside 0 to 255, a button name that does not exist, a weapon that is not
a string, a number that is NaN), or a `pitch` without a `yaw`.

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

Makes a copy of `cmd` with more buttons pressed.

| Parameter | Type | |
|---|---|---|
| `cmd` | user command | |
| `mask` | number | Buttons to press as well as its own |
| `impulse` | number or `nil` | Its impulse, or `nil` to keep the command's own |

**Returns** the new user command.

```lua
local running = Usercmd.With (command, Usercmd.BUTTONS.speed)
```

### `nextbot2.player.usercmd.Apply (cmd, target, angle)`

Writes a user command onto the engine's `CUserCmd`, replacing what it held: its buttons,
moves and impulse, and its eyes when the command has them.

| Parameter | Type | |
|---|---|---|
| `cmd` | user command | |
| `target` | CUserCmd | As GMod's `StartCommand` hook hands it |
| `angle` | function | `angle (pitch, yaw, roll)` → an Angle. Pass GMod's `Angle` |

The command's `weapon` is not applied here: selecting it is the player's
(`ply:SelectWeapon`), which `BOT:StartCommand` does.

```lua
hook.Add ("StartCommand", "example", function (ply, cmd)
	if not ply.ExampleCommand then return end
	Usercmd.Apply (ply.ExampleCommand, cmd, Angle)
end)
```

### `nextbot2.player.usercmd.BUTTONS`

Source's button bits (`in_buttons.h`), by the name of their `+` console command:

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

### `nextbot2.player.usercmd.Buttons (names)`

**Returns** a mask of the buttons in the list `names`.

**Errors** on a name that is not a button.

```lua
local mask = Usercmd.Buttons ({ "attack", "jump" }) --> 3
```

### `nextbot2.player.usercmd.Has (mask, name)`

**Returns** whether `mask` has the button `name` pressed.

### `nextbot2.player.usercmd.Press (mask, name)`

**Returns** `mask` with the button `name` pressed.

### `nextbot2.player.usercmd.Release (mask, name)`

**Returns** `mask` with the button `name` let go.

```lua
local mask = Usercmd.Press (0, "jump")
print (Usercmd.Has (mask, "jump"))                         --> true
print (Usercmd.Has (Usercmd.Release (mask, "jump"), "jump")) --> false
```

`Has`, `Press` and `Release` do not check the name: an unknown one is a Lua error from the
bit operation.

### `nextbot2.player.usercmd.Steer (eyeYaw, moveYaw, speed)`

Works out the forward and side moves that carry a player along `moveYaw` at `speed` while
its eyes look along `eyeYaw`. A player's moves are relative to where it looks, so walking
one way while looking another needs both.

| Parameter | Type | |
|---|---|---|
| `eyeYaw` | number | Degrees |
| `moveYaw` | number | Degrees |
| `speed` | number | Units a second |

**Returns** `forward`, `side`.

### `nextbot2.player.usercmd.AnglesTo (eye, at)`

**Returns** `pitch`, `yaw`, in degrees, from the point `eye` to the point `at`. Both are
anything with `x`, `y` and `z` (a Vector, or a plain table).

```lua
-- walk toward a goal while looking at an enemy
local pitch, yaw = Usercmd.AnglesTo (me:EyePos (), enemy:WorldSpaceCenter ())
local _, moveYaw = Usercmd.AnglesTo (me:GetPos (), goal)
local forward, side = Usercmd.Steer (yaw, moveYaw, 200)

controller:SetUserCmd (me, { pitch = pitch, yaw = yaw, forward = forward, side = side })
```

## nextbot2.player.commands

**Realm:** server · **Source:** `lua/nextbot2/player/commands.lua`

Splits console text the way the engine does, for the commands a bot runs
([`BOT:RunCommand`](base-nextbot-player.md#console-commands)).

<!-- reference: module nextbot2.player.commands lua/nextbot2/player/commands.lua -->

### `nextbot2.player.commands.Parse (text)`

Splits a line into its commands: at semicolons and line ends that are outside double
quotes, leaving out blank ones.

**Returns** a list of `{ name, args, argStr }`: the command's name, the words after it, and
the text after it as given.

```lua
local commands = nextbot2.player.commands.Parse ('say "hello; there"; +duck')
print (#commands)            --> 2
print (commands [1].name)    --> say
print (commands [2].name)    --> +duck
```

### `nextbot2.player.commands.Hold (held, name)`

Applies a `+` or `-` key command to a mask of held keys.

| Parameter | Type | |
|---|---|---|
| `held` | number | The mask of keys held now |
| `name` | string | A command name, such as `"+attack"` or `"-attack"`; case does not matter |

**Returns** the new mask, or `nil` when `name` is not a `+`/`-` command of a button in
`usercmd.BUTTONS`.

```lua
local held = nextbot2.player.commands.Hold (0, "+jump") --> 2
```
