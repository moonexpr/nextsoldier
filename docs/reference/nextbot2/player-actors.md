# nextbot2.player.actors

**Realm:** server · **Source:** `lua/nextbot2/player/actors.lua`

A bot player's locomotion, body and vision components are the engine's plain ones, which
answer nothing of their own. An **actor** is a Lua table that answers for one of them: when
the engine asks the component something (a path follower's `Approach`, an action's
`AimHeadTowards`), the actor turns it into what the bot means to do, kept on its input
controller's `state`, from which its user command is made each tick.

An actor's method is called `(actor, ply, ...)` with what the engine passed. Answering
`nil` leaves the call to the component itself. Each bot's actor has an `inputController`
field, the bot's input controller.

A class with actors of its own returns them from
[`BOT:Actor (me, kind)`](base-nextbot-player.md#components), extending these:

```lua
local Actors = nextbot2.player.actors

local Body = setmetatable ({}, { __index = Actors.Body })

function BOT:Actor (me, kind)
	if kind == "body" then return Body end
	return Actors.DEFAULTS [kind]
end
```

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

<!-- reference: module nextbot2.player.actors lua/nextbot2/player/actors.lua -->

| Name | What |
|---|---|
| `Locomotion` | The default locomotion actor (the engine's `ILocomotion`): `Approach`, `DriveTo`, `FaceTowards`, `Jump`, `Run`, `Walk`, `Stop` record what the bot means to do on `state.loco` and `state.body`; `IsRunning`, `GetDesiredSpeed`, `GetRunSpeed`, `GetWalkSpeed`, `GetStepHeight`, `GetMaxJumpHeight` and the like answer from the player and its profile |
| `Body` | The default body actor (`IBody`): its head, posture and hull |
| `Vision` | The default vision actor (`IVision`): what it sees |
| `DEFAULTS` | The default actor of each kind, by the engine's name for it: `locomotion`, `body`, `vision` |

The individual methods of each actor are not listed here yet.
