# nextsoldier.host

**Realm:** shared · **Source:** `lua/nextsoldier/host.lua`

What a soldier needs of the gamemode hosting it, on top of what every NextBot2 actor needs
([`nextbot2.host`](../nextbot2/host.md)). A gamemode installs **one** host for both,
through this module. It also holds the default host, which answers with Garry's Mod's own
rules so that actors work on any gamemode.

See [The host a gamemode installs](../getting-started/host.md) for a walkthrough.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: module nextsoldier.host lua/nextsoldier/host.lua -->

## `nextsoldier.host.Install (host)`

<!-- reference: entry nextsoldier.host.Install -->

A host that answers the six `NEXTBOT` methods and none of `SOLDIER` is accepted: plain
NextBot2 actors run on it, and `Soldier ()` raises an error if a soldier asks for the rest. A
soldier's host written before `NearestHealth` and `NearestAmmo` is refused; derive it from
`DEFAULT` to take the default's answers.

```lua
local Host = setmetatable ({}, { __index = nextsoldier.host.DEFAULT })

-- Two factions, hostile to each other on sight.
local ENEMY_OF = { rebels = "combine", combine = "rebels" }

function Host:PlayerFactions (ply) return { ply:Team () == 1 and "rebels" or "combine" } end
function Host:FactionEnemy (faction) return ENEMY_OF [faction] end

nextsoldier.host.Install (Host)
```

## `nextsoldier.host.Soldier ()`

<!-- reference: entry nextsoldier.host.Soldier -->

`base_nextsoldier` reads the soldier's part through this. Use it in your own code for the
same five methods; read the other six through `nextbot2.host.current`.

```lua
local enemy = nextsoldier.host.Soldier ():FactionEnemy ("rebels")
```

## `nextsoldier.host.SOLDIER`

<!-- reference: entry nextsoldier.host.SOLDIER -->

Its methods are listed under [The soldier's methods](#the-soldiers-methods).

## `nextsoldier.host.PORT`

<!-- reference: entry nextsoldier.host.PORT -->

Check a soldier's host whole before installing it: `Check` raises an error naming every method it lacks.

```lua
nextsoldier.host.PORT:Check (Host) -- an error naming every method Host lacks
nextsoldier.host.Install (Host)
```

## `nextsoldier.host.DEFAULT` { #default }

<!-- reference: entry nextsoldier.host.DEFAULT -->

Its answers are listed under [The default's answers](#the-defaults-answers). Derive from it to
change a few answers and keep the rest:

```lua
local Host = setmetatable ({}, { __index = nextsoldier.host.DEFAULT })

function Host:SolidMask () return MASK_PLAYERSOLID end

nextsoldier.host.Install (Host)
```

## The soldier's methods

<!-- reference: port nextsoldier.host.SOLDIER lua/nextsoldier/host.lua -->

Each is called as a method of the host. The native `TacticalMonitor` asks `NearestHealth` of a
soldier its config calls hurt and `NearestAmmo` of one low on ammo, as TF2's
CTFBotTacticalMonitor does, and hands the place to its config's `health.action (me, where)` or
`ammo.action (me, where)` as the host answered it.

<!-- reference: rest nextsoldier.host.SOLDIER -->

## The default's answers

<!-- reference: class nextsoldier.host.DEFAULT lua/nextsoldier/host.lua -->

<!-- reference: rest nextsoldier.host.DEFAULT -->

## Notes

- `Install` replaces the previous host whole. To restore the default, install
  `nextsoldier.host.DEFAULT` again.
- Whether the installed host is a soldier's is decided when it is installed. Adding the
  five methods to the table afterwards does not make `Soldier ()` succeed; install it
  again.
- `nextsoldier.host` loads on both realms because `GazeUpdate` runs on clients.
