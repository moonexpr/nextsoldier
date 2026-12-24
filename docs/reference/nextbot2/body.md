# nextbot2.body

**Realm:** server, except `gaze` and `noise`, which are shared ·
**Source:** `lua/nextbot2/body/`

What an actor's body does apart from walking: where its head looks and what holds its
attention, the noises it makes and who hears them, a bot player's aim, spoken sentences,
and the timing of a melee swing. Each module is a set of pure rules; `base_nextbot2` and
the bot player classes call them with the game's values.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextbot2.body.attention

What a head attends to. Callers ask for a point to be looked at with a priority and a
lifetime, keyed by what it is; the head keeps its focus for that focus's lifetime, and only
a higher priority takes it sooner, so the head does not flicker between equals.

On a server with the binary module this global is the native implementation, which keeps
the same interface; the Lua file is then not loaded.

<!-- reference: module nextbot2.body.attention lua/nextbot2/body/attention.lua -->

`Track`, `Forget` and `Focus` are the primitives. Valve's `IAttention` verbs stand on them:
`AttendTo` is a request with no lifetime, as pressing as its significance, and `Disregard`
lets it go. Both kinds of request are one awareness, ranked together.

```lua
local Attention = nextbot2.body.attention
local attention = Attention.New ()
attention:AttendTo (CurTime (), enemy:EntIndex (), 0, 0, 64, Attention.SIGNIFICANCE.COMPELLING, "heard")
local x, y, z, priority, reason = attention:LookRequest (CurTime ())
attention:Disregard (enemy:EntIndex ())
```

Attention ranks and turns nothing. The head has one arbiter, the binary's `nb_body::look`;
`LookRequest` is what attention hands it. A tracked priority outside `SIGNIFICANCE`'s range
is handed on as the nearest end of it, and look's `MANDATORY` is never asked.

<!-- reference: rest nextbot2.body.attention -->

### The attention

<!-- reference: class nextbot2.body.attention.Attention lua/nextbot2/body/attention.lua -->

A key is a whole number from 0, an entity's index where the request is about an entity. Every
method refuses an argument of the wrong kind, blamed on its caller.

<!-- reference: rest nextbot2.body.attention.Attention -->

## nextbot2.body.gaze

**Realm:** shared. Where a head looks, apart from where the body aims: the angles for a
player model's `head_yaw` and `head_pitch`. Clients turn the head. Positions are
`{ x, y, z }`; angles are degrees, yaw to the left positive, pitch below the eye positive.

<!-- reference: module nextbot2.body.gaze lua/nextbot2/body/gaze.lua -->

NextSoldier's host turns a soldier's head this way each think, its view gathered from the game:

```lua
local Gaze = nextbot2.body.gaze

local step = Gaze.Step (now - lastAt, urgent)
local yaw, pitch = Gaze.Goal (
	{
		fighting = false,
		eye = { x = 0, y = 0, z = 64 },
		facing = 0,
		hint = { x = 200, y = 100, z = 64 },
		people = {}
	}
)
headYaw = Gaze.Turn (headYaw, yaw, step, bodyTurned)
```

<!-- reference: rest nextbot2.body.gaze -->

## nextbot2.body.noise

**Realm:** shared. The noises a walking body makes, by Source's player rules: footsteps by
speed, a landing's volume by how fast it fell, and how far a noise carries to a listener.

<!-- reference: module nextbot2.body.noise lua/nextbot2/body/noise.lua -->

A walker asks for its next step as it moves, and a listener whether it hears it:

```lua
local Noise = nextbot2.body.noise

local step = Noise.Step (180, false)
if step then
	print (step.interval, Noise.Played (step.volume), step.running) -- 0.4 0.4 false
end
print (Noise.Hears (75, 1, 600, false, 1)) -- true: it carries 1406 units, and 703 unseen
```

<!-- reference: rest nextbot2.body.noise -->

## nextbot2.body.player_body

A bot player, in a player's body, driven the way TF2 drives its own: each tick, where it is sent,
where it looks and what it shoots become a player's keys. Its aim pans onto a moving enemy
as a hand does, a spring and damper tuned by the host's
[`Marksmanship ()`](host.md#nextbot2hostnextbot).

<!-- reference: module nextbot2.body.player_body lua/nextbot2/body/player_body.lua -->

A bot player keeps one body and asks it for each tick's command:

```lua
local PlayerBody = nextbot2.body.player_body

local body = PlayerBody.New ()
local command = body:Command (CurTime (), FrameTime (),
	{
		pos = { x = 0, y = 0, z = 0 },
		eyePos = { x = 0, y = 0, z = 64 },
		eye = { pitch = 0, yaw = 0 },
		speed = 0,
		climb = 0,
		onGround = true,
		target = { x = 512, y = 0, z = 0 }
	}
)
print (command.moveYaw, command.jump) -- 0 false
```

<!-- reference: rest nextbot2.body.player_body -->

### The body

<!-- reference: class nextbot2.body.player_body.Body lua/nextbot2/body/player_body.lua -->

Its aim at an enemy pans by `Pan`, toward where its vision believes the enemy is. A quick hand
overshoots and settles, a hand whose pursuit is under 1 trails a crossing enemy, and a slow one is
late onto it. Its gun fires where it points, so every miss is its aim's.

<!-- reference: rest nextbot2.body.player_body.Body -->

## nextbot2.body.sentences

The game's sentence groups (`scripts/sentences.txt`): a sentence's group is its name
without the trailing number (`COMBINE_PAIN0` and `COMBINE_PAIN1` are `COMBINE_PAIN`).

<!-- reference: module nextbot2.body.sentences lua/nextbot2/body/sentences.lua -->

`base_nextbot2` reads the file and draws a sentence of a group each time it speaks:

```lua
local Sentences = nextbot2.body.sentences

local groups = Sentences.Parse ("COMBINE_PAIN0 pain one\nCOMBINE_PAIN1 pain two\n")
print (Sentences.Draw (groups, "combine_pain", math.random)) -- COMBINE_PAIN0 or COMBINE_PAIN1
```

<!-- reference: rest nextbot2.body.sentences -->

## nextbot2.body.melee_interval

A melee swing's timing and whether its blow lands, as TF2's Horseless Headless Horsemann
swings: a swing starts, its blow comes at the end of its windup, and the next may start once
its interval has passed.

<!-- reference: module nextbot2.body.melee_interval lua/nextbot2/body/melee_interval.lua -->

An actor swings when its interval is ready and lands the blow as the windup ends:

```lua
local MeleeInterval = nextbot2.body.melee_interval

local interval = MeleeInterval.New ({ range = 100, windup = 0.4, interval = 1.5 })
if interval:Ready (CurTime ()) then interval:Start (CurTime ()) end
-- later, each think
if interval:Impact (CurTime ()) and interval:Lands (60, 0.5, true) then print ("hit") end
```

<!-- reference: rest nextbot2.body.melee_interval -->

### The interval

<!-- reference: class nextbot2.body.melee_interval.Interval lua/nextbot2/body/melee_interval.lua -->

<!-- reference: rest nextbot2.body.melee_interval.Interval -->

`base_nextbot2` measures the three inputs:
[`ENT:CanMeleeLand`](base-nextbot2.md#melee).

## nextbot2.body.watching

An actor's attention requests as coroutines. Each is a *run*, kept by a key, that asks the
vision to look somewhere and yields how many seconds until it wants to again.

<!-- reference: module nextbot2.body.watching lua/nextbot2/body/watching.lua -->

A run that follows someone for three seconds costs one resume a look round, and its class asks
nothing again. A run's error is ours, so it comes out of `Start` or `Resume` rather than leaving
a head that never looks again.

```lua
local Watching = nextbot2.body.watching

local runs = Watching.New ()
runs:Start ("follow", function (now)
	local untilAt = now + 3
	while now < untilAt do
		print ("look at the leader", now)
		now = coroutine.yield (0.5)
	end
end, CurTime ())
-- each think
runs:Resume (CurTime ())
```

<!-- reference: rest nextbot2.body.watching -->

### The runs

<!-- reference: class nextbot2.body.watching.Runs lua/nextbot2/body/watching.lua -->

<!-- reference: rest nextbot2.body.watching.Runs -->

## nextbot2.body.area_exposure

The nav areas an actor is exposed to and has not looked at yet, as Left 4 Dead 2's survivors
keep them. Entering an area adds what is visible from it; looking clears an area once it is
near, or in view with the head steady long enough. An area is `{ id, center, size }`.

<!-- reference: module nextbot2.body.area_exposure lua/nextbot2/body/area_exposure.lua -->

What the exposure leaves (`ExposedArea`) is the quantity NextSoldier's pace takes as its
`exposedArea`, where a leader exposed to much walks. A bot player passes it 0 for now.

```lua
local AreaExposure = nextbot2.body.area_exposure

local exposure = AreaExposure.New (64)
exposure:EnterArea ({ { id = 12, center = { x = 300, y = 0, z = 0 }, size = 4096 } })
local spot = exposure:LookAround (CurTime (), { x = 0, y = 0, z = 64 }, { x = 1, y = 0, z = 0 }, 0)
print (spot.x, spot.z, exposure:ExposedArea ()) -- 300 64 4096
```

<!-- reference: rest nextbot2.body.area_exposure -->

### The exposure

<!-- reference: class nextbot2.body.area_exposure.AreaExposure lua/nextbot2/body/area_exposure.lua -->

<!-- reference: rest nextbot2.body.area_exposure.AreaExposure -->

## nextbot2.body.acts

The names of the activities a body plays, by the scheme its model is animated in. A GMod
player model, on ValveBiped, plays HL2MP's, `ACT_HL2MP_<MOVE>_<HOLD>` by the weapon's hold type;
a TF2 model, on TF2's skeleton, plays TF2's, `ACT_MP_<MOVE>_<SLOT>` by the weapon's slot. It
holds names only, never an activity, so what asks looks a name up where it has the activities.

A scheme, a move and a slot are closed vocabularies, and one not among them is refused with
`UNKNOWN`, naming it. An HL2MP hold type is not: a weapon may name its own, so one no model has
an activity for is named as the rest are.

<!-- reference: module nextbot2.body.acts lua/nextbot2/body/acts.lua -->

`base_nextbot2` plays the first of a move's names it finds an activity for:

```lua
local Acts = nextbot2.body.acts

print (Acts.Name (Acts.HL2MP, "RUN", "smg")) -- ACT_HL2MP_RUN_SMG1
print (Acts.Name (Acts.TF2, "RUN", Acts.SlotOf ("pistol"))) -- ACT_MP_RUN_SECONDARY
for _, name in ipairs (Acts.Names (Acts.HL2MP, "IDLE_CROUCH", "ar2")) do
	print (name) -- ACT_HL2MP_IDLE_CROUCH_AR2, then ACT_HL2MP_IDLE_CROUCH
end
```

HL2MP's moves are `IDLE`, `WALK`, `RUN`, `IDLE_CROUCH`, `WALK_CROUCH`, `JUMP`,
`GESTURE_RANGE_ATTACK` and `GESTURE_RELOAD`; TF2's are `STAND`, `RUN`, `JUMP_START`,
`JUMP_FLOAT` and `JUMP_LAND`, in the slots `PRIMARY`, `SECONDARY` and `MELEE`. TF2's other
slots and moves (an item's, a crouch, a swim, its attack and reload gestures, the loser's) are
not named yet.

<!-- reference: rest nextbot2.body.acts -->
