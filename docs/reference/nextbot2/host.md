# nextbot2.host

**Realm:** shared · **Source:** `lua/nextbot2/host.lua`

What an actor on NextBot2 needs of the gamemode hosting it. The gamemode installs one table of
methods, a *host*, as it loads and before any actor is made. NextBot2 reads it whenever it
needs an answer only the mode can give.

A gamemode that also hosts soldiers installs through
[`nextsoldier.host.Install`](../nextsoldier/host.md#nextsoldierhostinstall-host) instead,
which calls this module's `Install` and keeps the soldier's part too. With this addon the
default host is already installed by the time your code runs; see
[The host a gamemode installs](../getting-started/host.md) for the walkthrough.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: module nextbot2.host lua/nextbot2/host.lua -->

## `nextbot2.host.NEXTBOT`

<!-- reference: entry nextbot2.host.NEXTBOT -->

Its methods are listed under [The host's methods](#the-hosts-methods). As a port it also has
foundation's own methods; the one most often wanted is `NEXTBOT:Methods ()`, the list of the
names a host answers.

```lua
for _, method in ipairs (nextbot2.host.NEXTBOT:Methods ()) do print (method) end
```

## `nextbot2.host.Install (host)`

<!-- reference: entry nextbot2.host.Install -->

A host that changes one answer of the current host reads the rest through it:

```lua
local Host = setmetatable ({}, { __index = nextbot2.host.current })

function Host:SolidMask () return MASK_PLAYERSOLID end

nextbot2.host.Install (Host)
```

Installing again replaces the host. Actors read the host as they need it, so answers that are
read once as an actor spawns (its solid mask) keep the value they had then.

## The installed host: `nextbot2.host.current`

<!-- reference: entry nextbot2.host.current -->

With this addon the autorun installs the default before any gamemode file runs.

```lua
local stepHeight, jumpHeight = nextbot2.host.current:Movement ()
local team = nextbot2.host.current:TeamOf (ent)
```

## The host's methods

<!-- reference: port nextbot2.host.NEXTBOT lua/nextbot2/host.lua -->

Each is called as a method of the host.

<!-- reference: rest nextbot2.host.NEXTBOT -->

### Notes

- `PathClearance (bot)`'s clearance is a handle of
  [`nextbot2.locomotion.clearance`](locomotion.md#nextbot2locomotionclearance), which says what it
  measures and when it is warm.
- `PathDebug ()`'s object is also read for `MoveOfSegment (segmentType)` and
  `SOURCE_ENGINE` when a bot player's watched path search is reported
  (`BOT:ComputePath`). `nextbot2.debug.model` has both; a host returning its own recorder
  needs them for that report.
- The default host's answers are listed under
  [nextsoldier.host.DEFAULT](../nextsoldier/host.md#default).
