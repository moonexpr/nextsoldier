# nextsoldier.behavior

**Realm:** server · **Source:** `lua/nextsoldier/behavior.lua`, `lua/nextsoldier/behavior/`

A soldier's behaviours. The names of the events and queries they hear are NextBot2's
([nextbot2.behavior](../nextbot2/behavior.md)); what NextSoldier adds is the **soldier
port** (the questions and orders a behaviour may put to the soldier it drives), the
**legs** (a second tree of actions that puts a squad member's feet where its squad needs
them), and helpers for judging danger and pace.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextsoldier.behavior: the soldier port

A behaviour written against the soldier port does not care whether its soldier is an NPC or
a bot player: the gamemode implements the port over each. `me` in such a behaviour's hooks
is an object answering these methods.

<!-- reference: module nextsoldier.behavior lua/nextsoldier/behavior.lua -->

| Name | What |
|---|---|
| `METHODS` | The names of the soldier port's methods, a list |
| `PORT` | The same as a `core.port`: `PORT:Check (soldier)` raises an error naming every method a soldier lacks |

The port's methods. Positions are plain `{ x, y, z }` tables. Several are the hosting
gamemode's concerns more than the soldier's (the cart, medics, gadgets), and the source
says they are due to move out of the port.

| Method | What |
|---|---|
| `Now ()` | The time |
| `IsAlive ()` | Whether I am alive |
| `IsDisarmed ()` | Whether my side lost the round and I may not attack |
| `Health ()`, `MaxHealth ()` | My health and its most |
| `Position ()` | My origin |
| `RangeTo (p)` | The distance from my origin to `p` |
| `HasEnemy ()` | Whether I have an enemy in sight |
| `Enemy ()`, `EnemyPosition ()`, `EnemyHealth ()` | The enemy I have (an opaque handle), where it is, and its health as a share of its most; `nil` for none |
| `HurtSince (t)` | Whether I was hurt after time `t` |
| `IsBurning ()` | Whether I am on fire |
| `CanWalkTo (p)` | Whether nothing solid lies between me and `p` at walking height |
| `MoveTo (p, gait)` | Go to `p` at a gait; a new `p` retargets the move |
| `Release ()` | End any move |
| `Hold ()` | Stay where I am, fighting from here |
| `Repath ()` | Plan my way to my `MoveTo` target afresh |
| `Hop (p)` | Whether I will be carried to `p`, for a stuck soldier |
| `PassBlocker (p)` | Whether something between me and `p` that only NPCs collide with was found and I may now pass through it |
| `Detour (p)` | A point beside the solid entity between me and `p` that I can walk to, or `nil` |
| `BlockerKind (ent)` | What an entity across my path is to me: `"teammate"`, `"enemy"` or `nil` |
| `DoorToOpen ()` | The point to look at while approaching an unlocked door, else `nil` |
| `WanderSpot ()` | A random spot on the ground to wander to, or `nil` |
| `PatrolSpot (center, radius)` | A random spot on the nav mesh within `radius` of `center`, or `nil` |
| `CoverSpot (center, radius, threat, exclude, taken)` | A spot near `center` that the threat cannot see, or `nil` |
| `Pose ()`, `Unpose ()` | Take a battle stance where I stand (returns its name, or `nil`); end it |
| `Watch (p)` | While I stand with no enemy in sight, face `p` |
| `LookAt (p, seconds[, priority])` | Look at `p` a while, unless I fight |
| `Gesture (occasion)` | Play a [gesture](body.md#nextsoldierbodygestures) occasion |
| `Announce (concept)` | Call out what I am doing, a [response rules](body.md#nextsoldierbodyresponserules) concept |
| `Scope (level)` | Whether the gun in my hand is at that zoom or deeper |
| `Mark (kind, detail, to)` | Tell whoever debugs me that my orders stepped in on my movement |
| `Sit ()`, `Stand ()`, `IsSeated ()`, `FollowCart ()`, `Unfollow ()` | The gamemode's cart |
| `Heal (handle)`, `CallMedic ()`, `FindHealthKits ()`, `UseGadget (p)` | The gamemode's medics, health kits and gadgets |

## nextsoldier.behavior.group_identity

The legs: the tree a soldier runs beside its main one, as Left 4 Dead 2's survivors run
theirs. It answers "who am I with, and where does that put my feet". A squad is given an
**order** (`Muster`, `FallBack`, `Assault`), and each member is given a place of its own
by the order.

<!-- reference: module nextsoldier.behavior.group_identity lua/nextsoldier/behavior/group_identity.lua -->

| Name | What |
|---|---|
| `MODE` | A squad's modes, each a whole number on its order: stationary, alert, cautious, panic, close |
| `CASUALTY_SHARE` | The share of a full squad lost that is heavy casualties: its leader calls the fall back |
| `ROOM_INSET` | How clear of a room's walls an assault's places keep |
| `STACK_REACH` | How near the entrance an assault's stack stays |
| `STACK_COVER` | How much cover to spare each place in the stack has from the room |
| `BREACH_REACH` | How near the entrance the assault points lie, going in |
| `BREACH_FUNNEL` | How far to either side of the line in through the doorway the assault points keep |
| `ENCIRCLE_RADIUS` | With an enemy known in the room, how far off it the assault points ring it |
| `ENCIRCLE_BAND` | The give either way on that radius |
| `ENCIRCLE_MIN` | The least the ring is drawn in to |
| `ENCIRCLE_STEP` | How much the ring is drawn in at a time |
| `SHOW_OUT` | How far outside the front entrance a decoy shows itself |
| `SQUAD_BATTERY` | A squad's [battery](../nextbot2/behavior.md#nextbot2behaviorbattery) settings: its effectiveness |
| `CASUALTY_COST` | What a casualty costs a squad's battery |
| `Hidden (room, entrance, count, spacing, admitAt)` | `count` places by an entrance, out of the room's sight |
| `Muster (point)` | Makes a muster order at a point |
| `FallBack (point, from)` | Makes a fall back order to `point`, away from `from`; `nil` where the point is on the threat |
| `Assault (room)` | Makes an assault order on a room: `{ center, lo, hi, entry, seen (point), score (point), enemy }`; refused without `seen` or `score` |
| `InitialAction (kinds, first)` | The legs' root action, holding `first`; `kinds` is `nextsoldier.engine` |
| `Give (ent, engine, kinds, me, first)` | Puts the legs on `ent`. Returns whether it could; where either binary is not bound, a soldier goes without |
| `NEIGHBOR_RANGE` | Cohesion: a member is covered by the teammates within this range it has a clear line to |
| `WORRY_TIME` | A member out of sight of every teammate this long regroups |
| `Coverage (at, teammates)` | How many teammates cover a member standing at `at` |
| `Orphans (members)` | The members with no other member within `NEIGHBOR_RANGE` |
| `OwnedOrphan (me, members, travel)` | The orphan that `me` owns: the nearest to it by travel that no other member is nearer to; `nil` for none |
| `OutOfTouch (seconds)` | Whether a member out of sight of every teammate for `seconds` should regroup |

An order's own methods (`Places`, `SetMode`, `Lead`, `Casualty`, `Staged`, `Signal`,
`Breached`, `CallClear`, `Seat`, ...) are not listed here yet.

## nextsoldier.behavior.gib_behaviors

The legs' actions: what a member does under the legs' root. An order's action
(`LegsMuster`, `LegsFallBack`, `LegsAssault`) contains the action of its squad's mode.

| Mode | Action | What the member does |
|---|---|---|
| stationary | `LegsStationary` | Rests at a seat near its place |
| alert | `LegsPatrol` | Patrols spots round the squad's point |
| cautious | `LegsWander` | Wanders near its own place |
| panic | `LegsEvacuate` | Runs out by the way furthest from the threat, to hide |
| close | `LegsStayClose` | Keeps near its leader |

<!-- reference: module nextsoldier.behavior.gib_behaviors lua/nextsoldier/behavior/gib_behaviors.lua -->

| Name | What |
|---|---|
| `GAIT` | How a member heads for a spot: walking, running, or to rest there |
| `PATROL_RADIUS` | How far round the squad's point a patrol goes |
| `PATROL_REST` | How long a patrol rests at a spot |
| `WANDER_RADIUS` | How far from its place a member wanders |
| `WANDER_REST` | How long a wanderer rests at a spot |
| `EVACUATE_DISTANCE` | How far from the threat an evacuating member runs with no way out known |
| `EXIT_CLEARANCE` | How far past a way out it runs, clear of the room |
| `HIDE_APART` | How far apart the members of an evacuated squad hide |
| `REST_RADIUS` | How far from its place a member looks for a seat |
| `STAY_CLOSE_RANGE` | How far from its leader a member staying close lets itself be |
| `STAY_CLOSE_RADIUS` | How near its leader it runs back to |
| `REGROUP_RANGE` | How far from its squad's point a member has strayed |
| `REGROUP_NEAR` | How near its place it has regrouped |
| `FALL_BACK_LINE` | The line a leader calls the fall back by |
| `STAGE_REACH` | How near its place in the stack a member is staged |
| `STACK_PATIENCE` | How long a staged leader waits for the rest before it signals |
| `ENTER_REACH` | How near its place in the room a member going in has arrived |
| `SIGNAL_LINE` | The line a leader signals the assault by |
| `CLEAR_GRACE` | How long no member must have met the enemy for the room to be clear |
| `CLEAR_LINE` | The line a leader calls the room clear by |
| `DECOY_PATIENCE` | How long a decoy shows itself drawing no one before it hides again |
| `HOP_PAUSE` | How long a member waits crouched on the near side of a doorway before running across |
| `TIMER_SPREAD` | A timer is drawn between (1 - this) and (1 + this) times its constant, so a squad never moves in lockstep |
| `RETREAT_CLEAR` | A retreat is done this many ranges off the threat |
| `RETREAT_UNSEEN` | Or once the threat has been out of sight this long |
| `RETREAT_MOVED` | A retreat is planned again once the threat has moved this far |
| `RETREAT_REACH` | How near its retreat spot counts as reached |
| `FAIL_NO_PATH_EXISTS` | Why a move failed, as `OnMoveToFailure` is told |
| `FAIL_STUCK` | Why a move failed |
| `FAIL_FELL_OFF` | Why a move failed |
| `Legs` | The action every legs action derives from. Being held and let go by a main-tree action are the family's responders |
| `LegsWait` | Stands its ground until every action holding the legs has let go; also a member with no group |
| `LegsAtEase` | A member with no order (read from its name and the header) |
| `LegsMuster` | A muster order's action |
| `LegsFallBack` | A fall back order's action |
| `LegsStationary` | The stationary mode's action |
| `LegsPatrol` | The alert mode's action |
| `LegsWander` | The cautious mode's action |
| `LegsEvacuate` | The panic mode's action |
| `LegsStayClose` | The close mode's action |
| `LegsRegroup` | A member strayed far from its squad's point runs back to its place |
| `LegsAssault` | An assault order's action |
| `LegsStage` | Staging at its place in the stack, out of the room's sight |
| `LegsEnter` | Going in, running for its assault point |
| `LegsClear` | Holding its assault point until the room is clear |
| `LegsDecoy` | Showing itself at the front while the rest go in by the sides and back |
| `LegsRetreat` | Retreating from a danger near the member itself |
| `MODE_ACTIONS` | The action for each squad mode |
| `DangerRetreat (self, me)` | A suspension for a retreat when a danger is near the member, else `nil`. An order's action asks each update |

The legs' actions ask more of the soldier than the soldier port: `LegsOrder ()`,
`LegsSense ()`, `LegsHeadFor (spot, gait[, keepOut])`, `LegsPlace ()`, `LegsAt ()`,
`LegsDraw ()`, `LegsAdmit (around)`, `LegsSeats (place, radius)`, `LegsDanger (point)`,
`LegsThreat ()`, `LegsWayFrom (at, range)`, `LegsTeammates ()`, `LegsPace ()`,
`LegsRepath ()`, `LegsRelease ()`, `LegsContact ()` and `LegsSay (line)`.

## nextsoldier.behavior.danger

How much of a threat an enemy is, in two tiers as Left 4 Dead 2's survivors judge it:
*dangerous* (it will reach us) and *immediate* (it attacks now).

<!-- reference: module nextsoldier.behavior.danger lua/nextsoldier/behavior/danger.lua -->

| Name | What |
|---|---|
| `TIER` | The tiers: none, dangerous, immediate |
| `VERY_CLOSE` | Within this range an alert enemy facing us in a clear line is immediate |
| `MEDIUM_RANGE` | Within this range an enemy is dangerous; a boss is immediate |
| `FAR_RANGE` | Within this range an enemy with a pack near it is dangerous |
| `VERY_FAR` | Within this range a boss is dangerous |
| `PACK_RANGE` | How near an enemy others must be to count as its pack |
| `PACK_SIZE` | How many others make a pack |
| `HIT_GRACE` | Seconds after a hit during which a soldier is too busy to help |
| `Rate (threat)` | A threat's tier. `threat` is `{ range, alert, facing, lineClear, boss, packNear }` |
| `Worst (tiers)` | The highest of a list of tiers; none for an empty list |
| `MoreDangerous (a, b)` | The threat of the higher tier, the nearer of a tie, or `nil` when neither is a danger |
| `Available (situation)` | Whether a soldier may go and help: `{ hurtSince, worst, canMove }` |

## nextsoldier.behavior.pace

How fast a squad member's legs move it, from what it is exposed to and how its group moves.

<!-- reference: module nextsoldier.behavior.pace lua/nextsoldier/behavior/pace.lua -->

| Name | What |
|---|---|
| `PACE` | The paces: stop, walk, run |
| `EXPOSURE_WALK` | A leader exposed to more than this much unlooked-at ground, in square units, walks |
| `SEPARATION_RANGE` | A buddy within this range sets a member's pace by its own |
| `SEPARATION_DANGER` | A buddy strayed past this makes a member run after it |
| `GaitOf (pace)` | The legs' gait for a pace |
| `Choose (situation)` | The pace for `{ hurry, movingBackward, leading, exposedArea, buddyRange, buddyRunningFor, buddySneaking, reaction }` |

## nextsoldier.behavior.ctfbot

TF2's flag carrier as actions: fetch the flag, deliver it, and (for a soldier built to)
tend its team's buildings. An example of a behaviour built on the native monitors.

<!-- reference: module nextsoldier.behavior.ctfbot lua/nextsoldier/behavior/ctfbot.lua -->

| Name | What |
|---|---|
| `TAUNT_SECONDS` | How long a taunt stands (read from its name) |
| `Taunt` | An action: stands for its time |
| `TendBuildings` | An action: goes to the building of its team needing it most and swings its wrench at it until all are whole |
| `DeliverFlag` | An action: runs the flag in |
| `FetchFlag` | An action: goes for the flag where it lies |
| `MONITORS` | The scenarios this soldier plays, by round mode: the flag in MvM and CTF, elsewhere nothing |
| `Choose (me)` | The place it plays in its round's mode, or `nil` for nothing |
| `InitialAction (kinds, options)` | The tree it runs: the native monitors over the scenario it chooses. `kinds` is `nextsoldier.engine`; `options.tends` for a soldier that keeps buildings up |
