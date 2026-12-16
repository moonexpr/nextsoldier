# nextbot2.behavior

**Realm:** `nextbot2.behavior` is shared; its parts are server only ·
**Source:** `lua/nextbot2/behavior.lua`, `lua/nextbot2/behavior/`

The vocabulary of a bot's behaviour (the names of the events its actions hear and the
queries they are asked) and two helpers, a battery and a soldier's intention rules.
Writing actions is covered by [nextbot2.behavior.action](action.md).

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextbot2.behavior

<!-- reference: module nextbot2.behavior lua/nextbot2/behavior.lua -->

| Name | What |
|---|---|
| `EVENTS` | The names of the events a bot and its gamemode tell its actions: `OnInjured`, `OnSight`, `OnLostSight`, `OnContact`, `OnContactLost`, `OnNavAreaChanged`, `OnHeard`, `OnOtherKilled`. Send one with `nextbot2.engine.Event (bot, name, ...)` |
| `QUERIES` | The names of the queries a bot asks its actions: `ShouldAttack`, `ShouldHurry`, `ShouldRetreat`, `ShouldPickUp`, `IsHindrance`, `ThreatToKeep` |
| `YES_NO_QUERIES` | Those of `QUERIES` answered yes or no: all but `ThreatToKeep`, which answers a threat (the entity a bot's vision is pinned to) |
| `Responder ()` | Makes a responder with no actions behind it: it answers the yes-or-no queries as it is set (no until then) and ignores events |

| Method of a responder | What |
|---|---|
| `responder:Set (name, yes)` | Sets its answer to a yes-or-no query; an error for any other name |
| `responder:Answers (name)` | Whether it answers yes |
| `responder:Query (name)` | Its answer as an action's would be: yes, no, or undefined for a query that is not yes-or-no |
| `responder:Event ()` | Does nothing |

`IsHindrance (me, blocker)` is asked by the engine's path follower about an entity across
the path, or with `blocker` set to `true` to ask whether any hindrance is possible at all.

## nextbot2.behavior.battery

A battery is what a bot has left to spend: its fatigue, and the budget of its costly work
(sprinting, looking often, repathing, climbing). It recharges with time up to its capacity.
Spent down to `empty` it is *exhausted*, and stays so until it has recharged to
`recovered`.

!!! note "Off by default"
    Batteries are off until `Enable (true)`. While off, every battery spends and recharges
    nothing and is never exhausted, so the costs and rewards in the bases are calls that
    do nothing.

<!-- reference: module nextbot2.behavior.battery lua/nextbot2/behavior/battery.lua -->

| Name | What |
|---|---|
| `Enable (on)` | Turns every battery on or off at once |
| `Enabled ()` | Whether batteries are on |
| `New (spec)` | Makes a full battery from `{ capacity, recharge, empty, recovered }` (`recharge` is per second) |

| Method of a battery | What |
|---|---|
| `battery:Level (now)` | Its charge now |
| `battery:Fraction (now)` | Its charge as a share of its capacity, 0 to 1 |
| `battery:Draw (now, amount)` | Spends what it can of `amount`; returns what it spent |
| `battery:Reward (now, amount)` | Recharges by `amount`, up to its capacity |
| `battery:Exhausted (now)` | Whether it is spent and not yet recovered |

## nextbot2.behavior.intention

What a bot with an enemy does about it, as plain decisions. [`base_nextsoldier`](../nextsoldier/base-nextsoldier.md)
uses it.

<!-- reference: module nextbot2.behavior.intention lua/nextbot2/behavior/intention.lua -->

| Name | What |
|---|---|
| `CHASE` | `"chase"`: the enemy is farther than the bot's reach |
| `AVOID` | `"avoid"`: the enemy is nearer than the bot's avoid range |
| `HOLD` | `"hold"`: neither |
| `MELEE` | `"melee"`: attack with a melee weapon |
| `RANGED` | `"ranged"`: attack with a gun |
| `Ranges (spec)` | Makes a ranges value from `{ reach, avoid, range, melee }`; refused when one is not a number |
| `Stage (distance, ranges)` | `CHASE`, `AVOID` or `HOLD` for an enemy `distance` away |
| `Attack (distance, ranges, visible, melee)` | `MELEE`, `RANGED` or `nil`; only an enemy in sight is attacked |
