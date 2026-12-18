# nextsoldier.behavior

**Realm:** server · **Source:** `lua/nextsoldier/behavior.lua`, `lua/nextsoldier/behavior/`

A soldier's behaviours. The names of the events and queries they hear are NextBot2's
([nextbot2.behavior](../nextbot2/behavior.md)). What NextSoldier adds is the **soldier
port** (the questions and orders a behaviour may put to the soldier it drives), the
**legs** (a second tree of actions that puts a squad member's feet where its squad needs
them), and rules for judging danger and pace.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextsoldier.behavior: the soldier port

A behaviour written against the soldier port runs on an NPC and on a bot player alike, as the
gamemode implements the port over each.

<!-- reference: module nextsoldier.behavior lua/nextsoldier/behavior.lua -->

A gamemode holds its soldier to the port before it hands it to a behaviour, and the error
names every method the soldier lacks:

```lua
local soldier = nextsoldier.behavior.PORT:Check (MySoldier)
```

<!-- reference: rest nextsoldier.behavior -->

### The soldier port's methods

<!-- reference: port nextsoldier.behavior.PORT lua/nextsoldier/behavior.lua -->

Each is called as a method of the soldier, which a behaviour's hooks are handed as `me`.

<!-- reference: rest nextsoldier.behavior.PORT -->

## nextsoldier.behavior.group_identity

The legs: the tree a soldier runs beside its main one, as Left 4 Dead 2's survivors run
theirs. It answers "who am I with, and where does that put my feet". A squad is given an
**order** (`Muster`, `FallBack`, `Assault`), and each member is given a place of its own
by the order. Its root is native (`nextsoldier.engine.NextLegs`), and the actions that run under
it are those of [gib_behaviors](#nextsoldierbehaviorgib_behaviors).

<!-- reference: module nextsoldier.behavior.group_identity lua/nextsoldier/behavior/group_identity.lua -->

A mode makes an order for a squad, places its members, and gives each member the legs:

```lua
local GroupIdentity = nextsoldier.behavior.group_identity

local order = GroupIdentity.Muster ({ x = 0, y = 0, z = 0 })
local places = order:Places ({ { x = 100, y = 0, z = 0 }, { x = 0, y = 100, z = 0 } }, 64)
GroupIdentity.Give (ent, nextbot2.engine, nextsoldier.engine, me)
```

The cohesion rules (`Coverage`, `Orphans`, `OwnedOrphan`, `OutOfTouch`) are those of Left 4
Dead 2's team situation. They read plain tables of positions, so a mode measures its members
and passes the result in.

<!-- reference: rest nextsoldier.behavior.group_identity -->

### The order

<!-- reference: class nextsoldier.behavior.group_identity.Order lua/nextsoldier/behavior/group_identity.lua -->

An order is shared by every member of its squad. The mode places the members once (`Places`), and
the squad's leader changes the order for the squad as it goes: its mode, its casualties, its calls.

An assault goes in two steps. First each member stages around the entrance, out of the room's
sight (`StagingOf`), until its leader signals (`Staged`, `AllStaged`, `Signal`). Then each goes
in to an assault point (`BreachOf`) and holds it until the room is clear (`Breached`,
`AllBreached`, `Contact`, `QuietSince`, `CallClear`). A room with more than one entrance also has
a decoy (`DecoyOf`, `Decoy`, `Engage`), and the rest hop from door to door to their stacks
(`HopsOf`).

A squad's battery is its effectiveness, and it is held on the order. Each casualty draws on it.
Only the squad's own missions read it: the leader of an ambush, an occupation or a fortification
([nextsoldier.squad](squad.md)) reads it each update (`Recharge`). The orders the legs run
themselves (`Muster`, `FallBack`, `Assault`) never read it. A spent battery sets the squad's mode to
`CLOSE` until it recovers. `Mustering` then answers true. The battery recharges with time, under any
order, and once it has recovered, `Recharge` gives the squad back the mode it had before. A mission's
actions read only one mode, `PANIC`, on which they fall back. They never read `CLOSE`, so a spent
squad on a mission keeps going while it recharges. To gather it in the meantime is the gamemode's
part, by a `Muster` order with a full battery of its own. No gamemode gives one yet. Batteries are
off by default
([batteries](../nextbot2/behavior.md#nextbot2behaviorbattery)).

<!-- reference: rest nextsoldier.behavior.group_identity.Order -->

### The assault order

<!-- reference: class nextsoldier.behavior.group_identity.Assault lua/nextsoldier/behavior/group_identity.lua -->

An assault places its members in its room and around its entrance, so its `Places` takes one
argument more than any other order's.

<!-- reference: rest nextsoldier.behavior.group_identity.Assault -->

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

The legs' actions ask more of the soldier than the soldier port does, and the gamemode hosting the
soldier answers them. `LegsOrder ()` answers the order the member is on, or nil. `LegsPlace ()`
answers its place in its squad, or nil, and `LegsAt ()` where it stands. `LegsSense ()` has the
member sense its group, once each update. `LegsHeadFor (spot, gait[, keepOut])` heads it for `spot`
at `gait`, its way kept out of the nav areas whose ids `keepOut` holds. `LegsRepath ()` asks for its
route again, and `LegsRelease ()` lets the body go. `LegsDraw ()` answers a random number from 0
to 1.

`LegsAdmit (around)` answers the map's word on spots near `around`: a function that takes a spot
and answers where a body would stand there, or nil, as `Places` takes it. `LegsSeats (place,
radius)` answers the spots within `radius` of `place` that the member could rest at.

`LegsDanger (point)` answers where a danger near `point` is, one its squad should leave, or nil.
`LegsThreat ()` answers the danger nearest the member itself, `{ at, range, visible }`, or nil.
Its `range` is how far off the member must be to clear it. `LegsWayFrom (at, range)` answers where
the mesh lets the member retreat to from `at` within `range`, as
`nextbot2.locomotion.retreat_search` finds it, or nil. `LegsContact ()` answers whether the member
is fighting an enemy now.

`LegsTeammates ()` answers the squad's other members near enough to matter, as `{ at, visible }`s:
where each stands, and whether the member has a clear line to it. `LegsPace ()` answers the
member's situation, from which `nextsoldier.behavior.pace` chooses its pace. `LegsSay (line)` has
the member call `line` out.

An action of the legs looks up the action of a squad's mode in `MODE_ACTIONS`:

```lua
local GIB = nextsoldier.behavior.gib_behaviors
local MODE = nextsoldier.behavior.group_identity.MODE

local action = GIB.MODE_ACTIONS [MODE.ALERT]:New ({ order = order })
```

<!-- reference: rest nextsoldier.behavior.gib_behaviors -->

## nextsoldier.behavior.danger

How much of a threat an enemy is, in two tiers as Left 4 Dead 2's survivors judge it:
*dangerous* (it will reach us) and *immediate* (it attacks now). A soldier judges each threat
for itself and for each friend, and fires only on one dangerous to any of them.

<!-- reference: module nextsoldier.behavior.danger lua/nextsoldier/behavior/danger.lua -->

The host measures what lies between one enemy and one subject, and the rules rate it:

```lua
local Danger = nextsoldier.behavior.danger

local tier = Danger.Rate ({ range = 250, alert = true, facing = false, lineClear = true, boss = false, packNear = 0 })
print (tier == Danger.TIER.DANGEROUS) -- true
```

<!-- reference: rest nextsoldier.behavior.danger -->

## nextsoldier.behavior.pace

How fast a squad member's legs move it, from what it is exposed to and how its group moves.

<!-- reference: module nextsoldier.behavior.pace lua/nextsoldier/behavior/pace.lua -->

The legs ask for a pace each update and hold their mode's gait to it, the slower of the two
winning:

```lua
local Pace = nextsoldier.behavior.pace

local pace = Pace.Choose ({ hurry = false, movingBackward = true, leading = false, exposedArea = 0, reaction = 0.3 })
print (Pace.GaitOf (pace) == nextsoldier.behavior.gib_behaviors.GAIT.WALK) -- true
```

<!-- reference: rest nextsoldier.behavior.pace -->

## nextsoldier.behavior.ctfbot

TF2's flag carrier as actions: fetch the flag, deliver it, and (for a soldier built to)
tend its team's buildings. It is an example of a behaviour built on the native monitors.

```
TacticalMonitor (native) > ScenarioMonitor (native) > FetchFlag
                                                    > DeliverFlag, burying them while it has the flag
```

<!-- reference: module nextsoldier.behavior.ctfbot lua/nextsoldier/behavior/ctfbot.lua -->

The actions ask more of the soldier than the soldier port does, and the gamemode hosting the
soldier answers them. `HasTheFlag ()` answers whether the soldier carries the flag, and
`IsFlagHome ()` whether the flag is at its home. `GetsFlagAsItSpawns ()` answers whether its team's
flag goes to it as it spawns, as MvM's bomb goes to a robot. `SecondsAlive ()` answers how long it
has been alive, and `Now ()` its clock, both in seconds. `PickUpFlag ()` takes the flag and answers
whether it did. `FlagToFetch ()` answers where the flag lies, or nil where there is none to fetch.
`FlagCaptureZone ()` answers where the capture zone is, or nil. `FollowPath (goal)` and
`StopMoving ()` keep its move, as the core contract says ([nextbot2.contract](../nextbot2/contract.md)).
`RoundMode ()` answers the name of its round's mode, which `Choose` reads.

A soldier built to tend its team's buildings is also asked three more. `BuildingToTend ()` answers
where the building of its team that needs it most stands, or nil. `WithinWrenchReach (spot)`
answers whether `spot` is within its wrench's reach. `SwingAt (spot)` swings its wrench at `spot`.
One built without it (MvM's bomb carrier, `npc_ctfbot`) is never asked them, as in TF2, where an
engineer's actions run only for engineers.

Wetsands' `npc_ctfbot` builds its tree from it, and a bot player with a wrench asks for tending:

```lua
local tree = nextsoldier.behavior.ctfbot.InitialAction (nextsoldier.engine, { tends = true })
nextbot2.engine.Insert (ply, tree, soldier)
```

<!-- reference: rest nextsoldier.behavior.ctfbot -->
