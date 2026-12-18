# nextsoldier.squad

**Realm:** server, but for `overlay`, which is shared · **Source:** `lua/nextsoldier/squad/`

The squad above a soldier's legs. A squad has an **order** (a mission: assault a room,
ambush, occupy, fortify, snipe), a **radio** its leader speaks on, a **director** its
leader answers to, and a chain of command when the leader falls. Each kind of order
registers the legs action its members run.

The orders themselves are made by the gamemode hosting the squad and given to its members;
this page lists what each module offers it.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextsoldier.squad.orders

The seam between the legs and the squad. The legs know three orders of their own (muster,
fall back, assault); a kind the squad adds registers its legs action here, along with its
mission's rules.

<!-- reference: module nextsoldier.squad.orders lua/nextsoldier/squad/orders.lua -->

| Name | What |
|---|---|
| `Register (entry)` | Registers a kind of order: `{ kind, action?, awaiting? (order), underway? (order) }`. Registering a kind again replaces it |
| `Action (kind)` | The legs action class an order of `kind` runs; an unknown kind is an error |
| `Awaiting (order)` | Whether the order's squad awaits its leader's word (its members hold their fire); `false` for none, or a kind without the rule |
| `Underway (order)` | Whether the order's mission is under way; `false` likewise |
| `Kind ()` | Makes a class of order on the legs' own order class |
| `New (class, fields)` | Makes an order of a class: a muster's fields at `fields.point`, with `fields` |

## nextsoldier.squad.comms.radio

A squad's radio. Its leader holds the channel: it speaks to its director, to the whole
squad or to one member; a member speaks only to its leader, and the director only to the
leader.

<!-- reference: module nextsoldier.squad.comms.radio lua/nextsoldier/squad/comms/radio.lua -->

| Name | What |
|---|---|
| `DIRECTOR` | The director, as someone to speak to or from |
| `SQUAD` | The whole squad, as someone to speak to |
| `CALLS` | What can be said: each call's text, `%s` naming who it is about |
| `Calls (order)` | The order's channel: every call so far, oldest first |
| `Say (order, from, to, call, ...)` | Says a call. Returns `{ from, to, call, text }`, kept on the channel. An unknown call, a member speaking to anyone but its leader, or the director to anyone but the leader, is an error |
| `Line (order, from, line)` | The entry for a line the legs call out aloud, from the leader to the squad; `nil` for a line that is no call |

## nextsoldier.squad.interactions.director

A squad's director: who its leader answers to, given by the gamemode. Before the squad
leaves a place it holds, its leader asks for clearance and waits for one of four answers:
vacate (clear to go), defend (hold, with a plan), attack (assault the next room, with a
target) or stand by.

<!-- reference: module nextsoldier.squad.interactions.director lua/nextsoldier/squad/interactions/director.lua -->

| Name | What |
|---|---|
| `PORT` | The port a director answers: `Request (order, request)` |
| `ANSWERS` | The answers: `VACATE`, `DEFEND`, `ATTACK`, `STANDBY` |
| `ADHERENCE_GRACE` | Seconds a directive may stand unmet before its squad counts as failing it wholly |
| `MET_REWARD` | What a squad's battery gains as a directive is met |
| `FAILED_COST` | What it loses, once, when one is failed wholly |
| `Set (order, director)` | Gives the order its director (checked against `PORT`) |
| `Request (order, request)` | Asks the director, once: returns `true` the first time. With no director, the leader's own word stands |
| `Answer (order, kind, decision)` | The director's answer to the leader, over the radio; kept as the order's directive. An unknown kind is an error |
| `Directive (order)` | The answer, or `nil` while none is given |
| `Requested (order)` | Whether the director has been asked |
| `Forget (order)` | Forgets the request and its answer, to ask again |
| `Met (order)` | Marks the directive as carried out |
| `Adherence (order, now)` | 1 with no directive or one met, else falling to 0 over `ADHERENCE_GRACE` seconds |

## nextsoldier.squad.interactions.command

The chain of command: when a squad's leader is killed while its mission is under way, the
first member to hear of it abandons the mission, takes the lead and calls the fall back.

<!-- reference: module nextsoldier.squad.interactions.command lua/nextsoldier/squad/interactions/command.lua -->

| Name | What |
|---|---|
| `Casualty (order, member, at)` | Tells the order a member was killed at `at`; call it before the order's own `Casualty` |
| `Abandon (order, me)` | Abandons the mission, once, `me` then leading. Returns the radio's entry, or `nil` otherwise |

## nextsoldier.squad.behaviors.member

A squad member's main tree: what it fights, apart from its legs. On a mission its leader
has yet to start, it listens: it holds its fire so that none gives the squad away.

<!-- reference: module nextsoldier.squad.behaviors.member lua/nextsoldier/squad/behaviors/member.lua -->

| Name | What |
|---|---|
| `SquadMember` | An action, its root: listening or fighting, as its order says |
| `SquadMemberListen` | An action: answers `ShouldAttack` no, until the order no longer awaits its leader |
| `SquadMemberCombat` | An action: answers `ShouldAttack` yes, until a new mission awaits its leader |

## nextsoldier.squad.behaviors.legs

What the squad's own legs actions share.

<!-- reference: module nextsoldier.squad.behaviors.legs lua/nextsoldier/squad/behaviors/legs.lua -->

| Name | What |
|---|---|
| `Speak (me, order, to, call, ...)` | Says a call over the radio and aloud. Returns the radio's entry |
| `OnOrders (self, me)` | The result a legs action returns for what its orders now say: back to ease on a new order, a retreat from a danger near, taking the lead when the leader is lost |
| `Evacuating (self)` | A change to evacuating once the squad falls back, else `nil` |
| `Floor (room, spacing, admit)` | The room's floor as a lattice of spots, clear of its walls |
| `Nearest (slots, from, count, spacing)` | `count` of the slots, `spacing` apart, nearest `from` first |
| `Assign (point, slots, members)` | Member index → slot, the member furthest from `point` choosing first |
| `Hidden (watched, p, door)` | Whether one walking up to `door` sees neither `p` nor the ground round it |

## nextsoldier.squad.behaviors.assault

The legs' own assault as a squad mission: it awaits its leader's signal and is under way
until the room is called clear or the squad falls back. The module registers the kind and
exports nothing.

<!-- reference: module nextsoldier.squad.behaviors.assault lua/nextsoldier/squad/behaviors/assault.lua -->

## nextsoldier.squad.behaviors.ambush

A squad lies in wait inside a room, beside the entrance most of the enemy comes in by,
where one walking up does not see, and is sprung by its leader once one of them sees an
enemy near the entrance or is hurt.

<!-- reference: module nextsoldier.squad.behaviors.ambush lua/nextsoldier/squad/behaviors/ambush.lua -->

| Name | What |
|---|---|
| `AMBUSH_REACH` | How far from the entrance its members lie in wait |
| `SPRING_RANGE` | How near the entrance an enemy springs it |
| `AMBUSH_REWARD` | What a squad's battery gains from an ambush sprung on sight |
| `Ambush (room)` | Makes an ambush order; refused where the squad cannot hide, or no enemy is known to come |
| `LegsAmbush` | Its legs action: to its place at a run, there crouched; sprung, it fights from where it lies |

## nextsoldier.squad.behaviors.occupy

A squad holds a room: guards walk a loop outside it, the rest hold inside. The leader asks
each guard for a status report at intervals; a guard that stays silent is missing, and the
squad stacks up by the exit nearest where it was last heard from.

<!-- reference: module nextsoldier.squad.behaviors.occupy lua/nextsoldier/squad/behaviors/occupy.lua -->

| Name | What |
|---|---|
| `PATROL_OUT` | How far outside the room the guards' loop runs |
| `GUARD_SPAN` | The length of loop each guard covers |
| `PATROL_STOP` | How long a guard stops at each corner |
| `CHECK_INTERVAL` | How often the leader asks each guard for a status report |
| `CHECK_TIMEOUT` | How long a silent guard is waited for before it is missing |
| `Occupy (room)` | Makes an occupation order |
| `LegsOccupy` | Its legs action |
| `LegsGuard` | A guard walking its loop |
| `LegsHold` | A member holding inside |
| `LegsStackUp` | The squad stacked up by an exit on a missing guard's alarm |

## nextsoldier.squad.behaviors.fortify

A squad sets up works in a room in TF2's engineer's order (a teleporter entrance, sentries,
a dispenser, a teleporter exit), its support members building and the rest mustered round
them.

<!-- reference: module nextsoldier.squad.behaviors.fortify lua/nextsoldier/squad/behaviors/fortify.lua -->

| Name | What |
|---|---|
| `SENTRY` | A kind of work |
| `DISPENSER` | A kind of work |
| `ENTRANCE` | A kind of work: a teleporter's entrance |
| `EXIT` | A kind of work: a teleporter's exit |
| `BUILD_STANDOFF` | How far behind its work a builder stands |
| `BUILD_CLEARANCE` | How clear of the works the squad keeps |
| `BUILD_RETRY` | Seconds before a work the map refused is tried again |
| `BUILD_REACH` | How near its stand a builder kept from it may set its work down |
| `TELEPORT_MIN` | The least walk a teleporter is set up for |
| `EXIT_BESIDE` | How far from the sentry the exit stands, when nowhere better |
| `DISPENSER_BESIDE` | How far from the sentry the dispenser stands |
| `EXIT_REACH` | Hidden inside the room, how near the objective the exit stands |
| `ENTRANCE_REACH` | How near the entrance's spot a member must be to build it as it sets out |
| `SENTRIES_MAX` | The most sentries, one a member |
| `SENTRY_SPREAD` | How far to a side further sentries stand from the first |
| `SENTRY_CLEAR` | How clear of every other work a further sentry must be |
| `SENTRY_SPOTS` | The spots round the first sentry tried for the others, in order |
| `Fortify (room, home)` | Makes a fortification order; `home` is where the squad set out from |
| `LegsFortify` | Its legs action: a builder runs to its work's stand and builds; the rest go to their places |

## nextsoldier.squad.behaviors.snipe

A sniper's mission, a squad order of one. Its legs action draws which mission it is on by
the order's odds: *dominate* (holds over an open zone), *roam* (walks between the zone's
spots) or *objective* (holds over the scenario's objective).

<!-- reference: module nextsoldier.squad.behaviors.snipe lua/nextsoldier/squad/behaviors/snipe.lua -->

| Name | What |
|---|---|
| `PATIENCE` | How long it holds a spot without an enemy before it is bored |
| `ROAM_PATIENCE` | The same for a roamer, shorter |
| `HOME_REACH` | How near its spot counts as home |
| `NEAR_SPOT` | How near its prior spot another counts as near it |
| `FLEE_RANGE` | An enemy within this range makes it run away |
| `FLEE_CLEAR` | How far it gets from the enemy before it stops running |
| `CLAIM_TERM` | How long a spot is claimed at a time, renewed while it holds it |
| `MISSIONS` | The missions, in the order the odds are read in |
| `Draw (odds, r)` | A mission's name, drawn by `r` |
| `Pick (spots, prior, failed, taken, r)` | A spot to snipe from: near its prior one when it was bored fewer than twice since its last enemy, else any free one; `nil` with none free near |
| `Snipe (fields)` | Makes a snipe order from `{ point, claims }`: `claims` is a lease the side's snipers share so that no two hold one spot |
| `LegsSnipe` | Its legs action |

## nextsoldier.squad.overlay

NextSoldier's layer of the `nb2_debug` overlays (see [nextbot2.debug](../nextbot2/debug.md)). As it
loads, NextSoldier claims the first vacant addon slot, `ADDON1` where nothing came before it. While
a superadmin shows that slot, the server sends them the squads its soldiers make up, and their
client draws a ring at each leader's feet, a line from each member to its leader, the order's
point, and above the leader its order, its legs' mode and its strength. This module decides what
is drawn; both realms load it, and only the server calls `Squads`.

<!-- reference: module nextsoldier.squad.overlay lua/nextsoldier/squad/overlay.lua -->

| Name | What |
|---|---|
| `HOLDER` | The holder NextSoldier claims its slot as |
| `LABEL` | What the `nb2_debug` command's help shows for NextSoldier's slot |
| `Squads (soldiers)` | Each squad the soldiers (`{ me, at, index }`s) make up by the order their legs share, in the order its first member comes: `{ kind, mode, point, leader, leaderAt, members, lines }`. A soldier with no order is in none; a leader not among the soldiers given is not drawn |
