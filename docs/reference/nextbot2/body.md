# nextbot2.body

**Realm:** server, except `gaze` and `noise`, which are shared ·
**Source:** `lua/nextbot2/body/`

What a bot's body does apart from walking: where its head looks and what holds its
attention, the noises it makes and who hears them, a bot player's aim, spoken sentences,
and the timing of a melee swing. Each module is a set of pure rules; `base_nextbot2` and
the bot player classes call them with the game's values.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextbot2.body.attention

What a head attends to. Callers ask for a point to be looked at with a priority and a
lifetime, keyed by what it is; the head keeps its focus for that focus's lifetime, and only
a higher priority takes it sooner, so the head does not flicker between equals.

On a server with the binary module this global is the native implementation, which keeps
the same interface; the Lua file is then not loaded.

<!-- reference: module nextbot2.body.attention lua/nextbot2/body/attention.lua -->

| Name | What |
|---|---|
| `New ()` | Makes an attention |
| `SIGNIFICANCE` | How much a thing draws the head, as Valve's `IAttention` numbers it: `BORING` (0), `INTERESTING` (1), `COMPELLING` (2), `IRRESISTIBLE` (3). A `core.enum` |

`Track`, `Forget` and `Focus` are the primitives. Valve's `IAttention` verbs stand on them:
`AttendTo` is a request with no lifetime, as pressing as its significance, and `Disregard`
lets it go. Both kinds of request are one awareness, ranked together.

| Method of an attention | What |
|---|---|
| `attention:Track (now, key, x, y, z, priority, seconds)` | Asks for a point to be looked at. `key` is a whole number from 0 (an entity's index), `priority` a whole number, `seconds` more than 0. Asking a key again updates its point, priority and lifetime, and drops its reason. A key whose lifetime was over starts anew |
| `attention:Forget (key)` | Drops a request at once, tracked or attended to |
| `attention:Focus (now)` | Returns `key, x, y, z` of what the head looks at now, or nothing |
| `attention:AttendTo (now, key, x, y, z, significance, reason)` | Makes the head aware of a thing until it is disregarded. `significance` is one of `SIGNIFICANCE`; `reason` is an optional string. Attending to a key again moves its point and keeps how long the head has been aware of it |
| `attention:Disregard (key)` | Lets go of a thing the head attended to, at once |
| `attention:IsAwareOf (now, key)` | Whether the head is aware of a thing: attended to and not disregarded, or tracked with its lifetime not over |
| `attention:AwareFor (now, key)` | Seconds since the thing was first attended to or tracked, with no lapse since, or `nil` when the head is unaware of it |
| `attention:LookRequest (now)` | Returns `x, y, z, priority, reason` of the focus as the head's arbiter takes it, or nothing. `priority` is one of look's own names: `BORING`, `INTERESTING`, `IMPORTANT` or `CRITICAL`. `reason` is `nil` for a tracked request |

Attention ranks and turns nothing. The head has one arbiter, the binary's `nb_body::look`;
`LookRequest` is what attention hands it. A tracked priority outside `SIGNIFICANCE`'s range
is handed on as the nearest end of it, and look's `MANDATORY` is never asked.

```lua
local Attention = nextbot2.body.attention
local attention = Attention.New ()
attention:AttendTo (CurTime (), enemy:EntIndex (), 0, 0, 64, Attention.SIGNIFICANCE.COMPELLING, "heard")
local x, y, z, priority, reason = attention:LookRequest (CurTime ())
attention:Disregard (enemy:EntIndex ())
```

## nextbot2.body.gaze

**Realm:** shared. Where a head looks, apart from where the body aims: the angles for a
player model's `head_yaw` and `head_pitch`. Clients turn the head. Positions are
`{ x, y, z }`; angles are degrees, yaw to the left positive, pitch below the eye positive.

<!-- reference: module nextbot2.body.gaze lua/nextbot2/body/gaze.lua -->

| Name | What |
|---|---|
| `YAW_LIMIT` | `75`: how far a head turns to either side, in degrees |
| `PITCH_LIMIT` | `45`: how far it looks up or down |
| `LOOK_RANGE` | People within this range are looked at as they pass |
| `HINT_SECONDS` | How long a hint holds the head |
| `TURN_RATE` | How fast the head turns, degrees a second |
| `Toward (eye, facing, target)` | The yaw of `target` from the way the body faces (`facing`, a yaw) and its pitch, held to `PITCH_LIMIT`; `nil` when the yaw is past `YAW_LIMIT` |
| `Goal (view)` | The `yaw, pitch` the head turns to. `view` is `{ fighting, enemy, eye, facing, hint, people }`: in a fight, the enemy; else the hint; else the nearest of `people` in range; else ahead |
| `Step (seconds, urgent)` | How far the head turns in `seconds`: `TURN_RATE`'s worth, or as far as it must when `urgent` |
| `Approach (current, goal, step)` | `current` turned toward `goal` by at most `step` |
| `Turn (current, goal, step, bodyTurned)` | The head's new yaw: `Approach`, less what the body turned since, held to `YAW_LIMIT` |

## nextbot2.body.noise

**Realm:** shared. The noises a walking body makes, by Source's player rules: footsteps by
speed, a landing's volume by how fast it fell, and how far a noise carries to a listener.

<!-- reference: module nextbot2.body.noise lua/nextbot2/body/noise.lua -->

| Name | What |
|---|---|
| `WALK_SPEED` | A step slower than this is silent |
| `RUN_SPEED` | From this speed on, a step is a run |
| `CROUCH_WALK_SPEED` | `WALK_SPEED` for a crouched walker |
| `CROUCH_RUN_SPEED` | `RUN_SPEED` for a crouched walker |
| `Played (volume)` | The volume a step is played at: `volume` doubled, held to 1 |
| `Step (speed, crouched)` | The next step of a walker on the ground: `{ interval, volume, running }`, or `nil` while it is too slow to make one |
| `MIN_BOUNCE_SPEED` | HL2's `PLAYER_MIN_BOUNCE_SPEED`, units a second |
| `MAX_SAFE_FALL_SPEED` | HL2's `PLAYER_MAX_SAFE_FALL_SPEED` |
| `FATAL_FALL_SPEED` | HL2's `PLAYER_FATAL_FALL_SPEED` |
| `HARD_LANDING_SPEED` | HL2's `PLAYER_FALL_PUNCH_THRESHOLD` |
| `JUMP_LANDING_VOLUME` | The volume of landing a jump onto a ledge |
| `RAPPEL_SOUNDS` | A rappel's sound files (HL2's Combine zipline): the clip catching, the rope running, boots landing |
| `RAPPEL_RUN_EVERY` | `1.3`: seconds between the rope-running sounds |
| `Landing (fallSpeed)` | The volume of the step a landing at `fallSpeed` makes; 0 for none |
| `HardLanding (fallSpeed)` | Whether a landing at `fallSpeed` staggers the walker |
| `HIDDEN_HEARING` | `0.5`: the share of a sound's range at which a listener that cannot see its origin hears it |
| `HearingRange (soundLevel, volume)` | How far a sound carries: `(soundLevel / 2) ^ 2 * volume` |
| `Hears (soundLevel, volume, distance, seen, coefficient)` | Whether a listener `distance` away hears the sound, seeing its origin or not, with its hearing coefficient (0 is deaf) |

## nextbot2.body.player_body

A bot in a player's body, driven as TF2's bots drive theirs: each tick, where it is sent,
where it looks and what it shoots become a player's keys. Its aim pans onto a moving enemy
as a hand does, a spring and damper tuned by the host's
[`Marksmanship ()`](host.md#nextbot2hostnextbot).

<!-- reference: module nextbot2.body.player_body lua/nextbot2/body/player_body.lua -->

| Name | What |
|---|---|
| `TURN_RATE` | How fast it turns its eyes, degrees a second |
| `ARRIVE` | How near its target it stops |
| `STUCK_SPEED` | Trying to move but slower than this for `STUCK_TIME` seconds on the ground, it is stuck and jumps |
| `STUCK_TIME` | See `STUCK_SPEED` |
| `CROUCH_JUMP_TIME` | How long it ducks in the air when it jumps because it is stuck |
| `BACKOFF_TIME` | How long it backs away when wedged in the air with no ground to jump from |
| `FIRE_CONE` | A gun fires once its aim is within the enemy's width at its distance, or this many degrees of its centre, whichever is wider |
| `MELEE_CONE` | A melee weapon strikes within this many degrees |
| `USE_INTERVAL` | A door still in the way is used again only after this many seconds |
| `New ()` | Makes a body. Its methods are not listed here yet |
| `Hand ()` | A hand at rest: the state `Pan` keeps between ticks |
| `AngularRate (eyePos, at, velocity)` | How fast the eye angles toward `at` sweep as it moves at `velocity`: `pitchRate, yawRate`, degrees a second |
| `Pan (hand, pitch, yaw, toPitch, toYaw, pitchRate, yawRate, dt, pan)` | One tick's pan of the eye toward a target that sweeps at the given rates. `pan` is `{ frequency, damping, pursuit }`. Returns the eye's new `pitch, yaw` |
| `Aimed (eyePos, at, radius, pitch, yaw)` | Whether a gun at these eye angles is on an enemy at `at`, `radius` wide |

## nextbot2.body.sentences

The game's sentence groups (`scripts/sentences.txt`): a sentence's group is its name
without the trailing number (`COMBINE_PAIN0` and `COMBINE_PAIN1` are `COMBINE_PAIN`).

<!-- reference: module nextbot2.body.sentences lua/nextbot2/body/sentences.lua -->

| Name | What |
|---|---|
| `UNKNOWN_GROUP` | `"UnknownSentenceGroup"`: the refusal `Draw` raises for a group that does not exist |
| `Parse (text)` | Reads the file's text into groups: group name → its sentences' names, in file order |
| `Draw (groups, name, random)` | Picks one sentence of the group `name` (any case). `random` has `math.random`'s shape |

## nextbot2.body.melee_interval

A melee swing's timing and whether its blow lands, as TF2's Horseless Headless Horsemann
swings: a swing starts, its blow comes at the end of its windup, and the next may start once
its interval has passed.

<!-- reference: module nextbot2.body.melee_interval lua/nextbot2/body/melee_interval.lua -->

| Name | What |
|---|---|
| `INVALID` | `"InvalidMeleeInterval"`: the refusal `New` raises, naming the bad field |
| `MAX_HIT_ANGLE` | `0.27`: the least facing (a dot product) a blow at the edge of reach needs |
| `CLOSE_SHARE` | Within this share of its range, anything in front is hit |
| `New (spec)` | Makes a swing's interval from `{ range, windup, interval }` (seconds; `windup` no longer than `interval`) |

| Method of an interval | What |
|---|---|
| `interval:Ready (now)` | Whether a swing may start |
| `interval:Start (now)` | Starts one |
| `interval:Impact (now)` | `true` once, as its windup ends |
| `interval:InReach (range)` | Whether `range` is nearer than its own |
| `interval:HitAngle (range)` | The least facing a blow at `range` needs |
| `interval:Lands (range, facing, clear)` | Whether a blow lands |

`base_nextbot2` measures the three inputs:
[`ENT:CanMeleeLand`](base-nextbot2.md#melee).

## nextbot2.body.watching

A bot's attention requests as coroutines. Each is a *run*, kept by a key, that asks the
vision to look somewhere and yields how many seconds until it wants to again.

<!-- reference: module nextbot2.body.watching lua/nextbot2/body/watching.lua -->

| Name | What |
|---|---|
| `New ()` | Makes a set of runs |

| Method of the runs | What |
|---|---|
| `runs:Start (key, fn, now)` | Runs `fn (now)` at once, in place of any run the key had. Inside it, `coroutine.yield (seconds)` waits |
| `runs:Resume (now)` | Resumes every run whose wait is up |
| `runs:Wake ()` | Makes every run due at the next `Resume` |
| `runs:Stop (key)` | Ends a key's run |
| `runs:Running (key)` | Whether the key has a run |

## nextbot2.body.area_exposure

The nav areas a bot is exposed to and has not looked at yet, as Left 4 Dead 2's survivors
keep them. Entering an area adds what is visible from it; looking clears an area once it is
near, or in view with the head steady long enough. An area is `{ id, center, size }`.

<!-- reference: module nextbot2.body.area_exposure lua/nextbot2/body/area_exposure.lua -->

| Name | What |
|---|---|
| `NEAR_RANGE` | `100`: an area within this range of the eyes is cleared |
| `VIEW_CONE` | `0.8`: the dot product from the view direction above which an area is in view |
| `PRUNE_INTERVAL` | `1`: seconds between dropping the areas no longer visible |
| `CLEAR_RATE` | `0.005`: seconds of steady looking per unit of an area's side to clear it |
| `CLEAR_MAX` | `1`: the most seconds clearing an area takes |
| `New (eyeHeight)` | Makes an exposure. `eyeHeight` is how far over an area's centre it looks |
| `ClearTime (size)` | The seconds the head holds steady on an area of `size` to clear it |

| Method of an exposure | What |
|---|---|
| `exposure:EnterArea (areas)` | Adds each area not held, newest last |
| `exposure:PruneHidden (now, visible)` | Drops the areas `visible (id)` refuses |
| `exposure:LookAround (now, eye, view, steady)` | Returns the spot to look at (the newest area's), or `nil`; clears what is near or looked at long enough |
| `exposure:NewestArea ()` | The area added last |
| `exposure:ExposedArea ()` | The sizes of the areas held, summed |
| `exposure:ClearAll ()` | Forgets every area |
