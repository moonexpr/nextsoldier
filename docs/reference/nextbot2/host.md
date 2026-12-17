# nextbot2.host

**Realm:** shared · **Source:** `lua/nextbot2/host.lua`

What a bot on NextBot2 needs of the gamemode hosting it. The gamemode installs one table of
methods, a *host*, as it loads and before any bot is made. NextBot2 reads it whenever it
needs an answer only the mode can give.

A gamemode that also hosts soldiers installs through
[`nextsoldier.host.Install`](../nextsoldier/host.md#nextsoldierhostinstall-host) instead,
which calls this module's `Install` and keeps the soldier's part too. With this addon the
default host is already installed by the time your code runs; see
[The host a gamemode installs](../getting-started/host.md) for the walkthrough.

<!-- reference: module nextbot2.host lua/nextbot2/host.lua -->

## `nextbot2.host.NEXTBOT`

The port a host is held to: a `core.port` (foundation's interface type) naming the six
methods every host answers. Each is called as a method of the host.

| Method | Returns | What it is for |
|---|---|---|
| `Movement ()` | `stepHeight`, `jumpHeight` (numbers, units) | How a body steps and jumps |
| `PathClearance (bot)` | a [hull's clearance](locomotion.md#nextbot2locomotionclearance), or `nil` | What a path is priced by: an area or opening the hull does not fit is not walked. `nil`: every one fits |
| `PathDebug ()` | an object with `NewCostRecorder ()` and `NewPathReport (report)` | What records a watched path search. `nextbot2.debug.model` is NextBot2's own, for a host that shows the `nb2_*` debug layer |
| `Marksmanship ()` | `{ track = { alpha, beta, gamma }, pan = { frequency, damping, pursuit } }` | `track`: how a bot's eyes read where an enemy is going. `pan`: how a bot player's hand pans its aim onto it |
| `SolidMask ()` | a contents mask | What a body collides with on this map, player clips or not |
| `TeamOf (ent)` | a team number | The team `ent` fights for. A vision that is hostile by teams treats different game teams as enemies |

As a port it also has foundation's own methods; the one you are likely to use is
`NEXTBOT:Methods ()`, the list of names above.

```lua
for _, method in ipairs (nextbot2.host.NEXTBOT:Methods ()) do print (method) end
```

## `nextbot2.host.Install (host)`

Installs `host` as the current host.

| Parameter | Type | |
|---|---|---|
| `host` | table | Answers every method of `NEXTBOT` |

**Returns** the host.

**Errors** when `host` lacks a method, naming each one missing.

```lua
local Host = setmetatable ({}, { __index = nextbot2.host.current })

function Host:SolidMask () return MASK_PLAYERSOLID end

nextbot2.host.Install (Host)
```

Installing again replaces the host. Bots read the host as they need it, so answers that are
read once as a bot spawns (its solid mask) keep the value they had then.

## The installed host: `nextbot2.host.current`

After `Install`, the host is the module's field `current`. It is `nil` until a host is
installed; with this addon the autorun installs the default before any gamemode file runs.

```lua
local stepHeight, jumpHeight = nextbot2.host.current:Movement ()
local team = nextbot2.host.current:TeamOf (ent)
```

## Notes

- `PathDebug ()`'s object is also read for `MoveOfSegment (segmentType)` and
  `SOURCE_ENGINE` when a bot player's watched path search is reported
  (`BOT:ComputePath`). `nextbot2.debug.model` has both; a host returning its own recorder
  needs them for that report.
- The default host's answers are listed under
  [nextsoldier.host.DEFAULT](../nextsoldier/host.md#default).
