# nextbot2.behavior

**Realm:** `nextbot2.behavior` is shared; its parts are server only ·
**Source:** `lua/nextbot2/behavior.lua`, `lua/nextbot2/behavior/`

The vocabulary of an actor's behaviour (the names of the events its actions hear and of the
queries they are asked) and two helpers, a battery and a soldier's intention rules. Writing
actions is covered by [nextbot2.behavior.action](action.md).

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextbot2.behavior

<!-- reference: module nextbot2.behavior lua/nextbot2/behavior.lua -->

An actor's gamemode tells its actions what happened through the engine, by one of the names in
`EVENTS`, and the engine asks them the queries of `QUERIES`.

A tool that lists the queries an actor can be asked reads them from here:

```lua
local Behavior = nextbot2.behavior

for _, name in ipairs (Behavior.QUERIES) do print (name) end
```

`IsHindrance (me, blocker)` is asked by the engine's path follower about an entity across the
path, or with `blocker` set to `true` to ask whether any hindrance is possible at all.

<!-- reference: rest nextbot2.behavior -->

### The responder

<!-- reference: class nextbot2.behavior.Responder lua/nextbot2/behavior.lua -->

A responder stands in for an action where nothing runs a chart, as on the path follower's
bench, whose tool sets its answers from checkboxes:

```lua
local responder = nextbot2.behavior.Responder ()
responder:Set ("ShouldHurry", true)
print (responder:Answers ("ShouldHurry")) -- true
```

<!-- reference: rest nextbot2.behavior.Responder -->

## nextbot2.behavior.battery

A battery is what an actor has left to spend: its fatigue, and the budget of its costly work
(sprinting, looking often, repathing, climbing). It recharges with time up to its capacity.
Spent down to `empty` it is *exhausted*, and it stays so until it has recharged to
`recovered`.

!!! note "Off by default"
    Batteries are off until `Enable (true)`. While they are off, every battery spends and
    recharges nothing and is never exhausted, so the costs and rewards in the bases are calls
    that do nothing.

<!-- reference: module nextbot2.behavior.battery lua/nextbot2/behavior/battery.lua -->

A battery is made from its measures, then spent and read at the time of each call:

```lua
local Battery = nextbot2.behavior.battery

Battery.Enable (true)
local battery = Battery.New ({ capacity = 100, recharge = 5, empty = 0, recovered = 40 })
battery:Draw (CurTime (), 30)
print (battery:Level (CurTime ()), battery:Exhausted (CurTime ())) -- 70 false
```

<!-- reference: rest nextbot2.behavior.battery -->

### The battery

<!-- reference: class nextbot2.behavior.battery.Battery lua/nextbot2/behavior/battery.lua -->

Every method takes `now`, the time in seconds, and brings the battery up to it first, so nothing
needs to tick it. `now` may be `nil` for a draw with no clock to hand (a casualty told without
its time); it is then the time the battery was last brought up to.

<!-- reference: rest nextbot2.behavior.battery.Battery -->

## nextbot2.behavior.intention

What an actor with an enemy does about it, as plain decisions.
[`base_nextsoldier`](../nextsoldier/base-nextsoldier.md) uses it.

<!-- reference: module nextbot2.behavior.intention lua/nextbot2/behavior/intention.lua -->

A soldier's class gives its ranges once, and each think decides from the enemy's distance:

```lua
local Intention = nextbot2.behavior.intention

local ranges = Intention.Ranges ({ reach = 1500, avoid = 200, range = 1200, melee = 64 })
print (Intention.Stage (800, ranges)) -- hold
print (Intention.Attack (800, ranges, true, false)) -- ranged
```

<!-- reference: rest nextbot2.behavior.intention -->
