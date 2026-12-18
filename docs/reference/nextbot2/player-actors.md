# nextbot2.player.actors

**Realm:** server · **Source:** `lua/nextbot2/player/actors.lua`

A bot player's locomotion, body and vision components are the engine's plain ones, which
answer nothing of their own. An **actor** is a Lua table that answers for one of them: when
the engine asks the component something (a path follower's `Approach`, an action's
`AimHeadTowards`), the actor turns it into what the bot means to do, kept on its input
controller's `state`, from which its user command is made each tick.

An actor's method is called `(actor, ply, ...)` with what the engine passed. Answering
`nil` leaves the call to the component itself. Each bot's actor has an `inputController`
field, the bot's input controller, and reads through to its class's actor, so what it keeps is
the input controller's and what it answers from is the input controller's profile
(`LocomotionDefaults`, `BodyDefaults`, `VisionDefaults`).

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: module nextbot2.player.actors lua/nextbot2/player/actors.lua -->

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

<!-- reference: rest nextbot2.player.actors -->

## The locomotion actor

<!-- reference: class nextbot2.player.actors.Locomotion lua/nextbot2/player/actors.lua -->

What it is told to do waits on `state.loco` and `state.body` until the bot's next command is
made. What a path is planned by (its speeds, its step, its jump and its drop) is the profile's.

<!-- reference: rest nextbot2.player.actors.Locomotion -->

## The body actor

<!-- reference: class nextbot2.player.actors.Body lua/nextbot2/player/actors.lua -->

An aim the body is asked for is kept on `state.body.aim` and set as the bot's eyes at its next
command. A body asked to aim twice keeps the higher priority while that one lasts.

<!-- reference: rest nextbot2.player.actors.Body -->

## The vision actor

<!-- reference: class nextbot2.player.actors.Vision lua/nextbot2/player/actors.lua -->

It answers only the vision's measures and whom it ignores. What a bot player sees is its
vision's, where its class has one ([`nextbot2.vision`](vision.md)).

<!-- reference: rest nextbot2.player.actors.Vision -->
