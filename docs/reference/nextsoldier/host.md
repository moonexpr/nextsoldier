# nextsoldier.host

**Realm:** shared · **Source:** `lua/nextsoldier/host.lua`

What a soldier needs of the gamemode hosting it, on top of what every NextBot2 bot needs
([`nextbot2.host`](../nextbot2/host.md)). A gamemode installs **one** host for both,
through this module. It also holds the default host, which answers with Garry's Mod's own
rules so that bots work on any gamemode.

See [The host a gamemode installs](../getting-started/host.md) for a walkthrough.

<!-- reference: module nextsoldier.host lua/nextsoldier/host.lua -->

## `nextsoldier.host.Install (host)`

Installs `host` for both libraries: as NextBot2's host, and as the soldier's where it
answers the soldier's five methods too.

| Parameter | Type | |
|---|---|---|
| `host` | table | Answers every method of `nextbot2.host.NEXTBOT`; optionally those of `SOLDIER` |

**Returns** the host.

**Errors** when `host` lacks a method of `nextbot2.host.NEXTBOT`, naming each one missing,
and when it answers some of `SOLDIER`'s methods but not all, naming those it lacks. A refused
host leaves the one installed before it in place.

A host that answers the six `NEXTBOT` methods and none of `SOLDIER` is accepted: plain
NextBot2 bots run on it, and `Soldier ()` raises an error if a soldier asks for the rest. A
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

**Returns** the installed host, as a soldier needs it.

**Errors** when the installed host does not answer `SOLDIER`: "the mode's host does not
answer a soldier's port: it lacks", then the methods it lacks.

`base_nextsoldier` reads the soldier's part through this. Use it in your own code for the
same five methods; read the other six through `nextbot2.host.current`.

```lua
local enemy = nextsoldier.host.Soldier ():FactionEnemy ("rebels")
```

## `nextsoldier.host.SOLDIER`

The port naming what a soldier's host answers beyond `NEXTBOT`. Each is called as a method
of the host.

| Method | Returns | |
|---|---|---|
| `PlayerFactions (ply)` | a list of faction names | The factions a player is in |
| `FactionEnemy (faction)` | a faction name, or `nil` | The faction this one is hostile to on sight |
| `GazeUpdate (ent, facing, fighting, hint, team, urgent, enemy)` | nothing | Turns a soldier's head. Called on clients. `enemy` is where the one it fights is, or `nil` |
| `NearestHealth (soldier)` | a place, or `nil` | Where the nearest health the soldier may take is; `nil` for none |
| `NearestAmmo (soldier)` | a place, or `nil` | Where the nearest ammo the soldier may take is; `nil` for none |

`soldier` is what the soldier's tree was inserted with: `engine.Insert`'s `me`, the bot
itself unless the mode gave its own. The native `TacticalMonitor` asks `NearestHealth` of a
soldier its config calls hurt and `NearestAmmo` of one low on ammo, as TF2's
CTFBotTacticalMonitor does, and hands the place to its config's `health.action (me, where)` or
`ammo.action (me, where)` as the host answered it.

For `GazeUpdate`'s other parameters, the default's implementation is the only description
in the source: `facing` is the yaw the body faces, `fighting` whether it is in a fight,
`hint` where its attention looks, `urgent` whether the head snaps there instead of turning
at its usual rate. What `team` is used for is the host's own business; the default ignores
it.

## `nextsoldier.host.PORT`

The port naming all eleven methods together: the six of `nextbot2.host.NEXTBOT` and the
five of `SOLDIER`. Useful to check a complete soldier's host up front:

```lua
nextsoldier.host.PORT:Check (Host) -- an error naming every method Host lacks
nextsoldier.host.Install (Host)
```

## `nextsoldier.host.DEFAULT` { #default }

The host installed by the addon's autorun before any gamemode loads. A gamemode with its
own host installs that over it. It answers all eleven methods:

| Name | Answer |
|---|---|
| `DEFAULT:Movement ()` | A step of 18 units, and the height a crouch jump reaches under the map's `sv_gravity` (GMod's default player: jump power 200, plus the 36 units the feet tuck) |
| `DEFAULT:PlayerFactions ()` | `{}`: no factions, so nobody is anybody's enemy on sight |
| `DEFAULT:FactionEnemy ()` | `nil` |
| `DEFAULT:PathClearance ()` | `nil`: every area and opening fits, so a path is priced by its length alone |
| `DEFAULT:PathDebug ()` | `nextbot2.debug.model`, NextBot2's own debug layer |
| `DEFAULT:GazeUpdate (ent, facing, fighting, hint, team, urgent, enemy)` | Turns the head (the `head_yaw` and `head_pitch` pose parameters) toward its enemy in a fight, else to where its attention looks, else ahead, at the gaze's rate, or at once when `urgent`. Client only |
| `DEFAULT:Marksmanship ()` | `track = { alpha = 0.5, beta = 0.2, gamma = 0.02 }`, `pan = { frequency = 1.8, damping = 0.6, pursuit = 0.7 }` |
| `DEFAULT:SolidMask ()` | `MASK_NPCSOLID`: NPC clips stop a body, player clips do not |
| `DEFAULT:TeamOf (ent)` | A player's `Team ()`; `TEAM_UNASSIGNED` for anything else |
| `DEFAULT:NearestHealth (soldier)` | The position of the nearest `item_healthkit` or `item_healthvial` to the soldier, in a straight line, or `nil` with none on the map. A wall charger is used, not taken, so it is not one |
| `DEFAULT:NearestAmmo (soldier)` | The position of the nearest `item_ammo_*`, `item_box_buckshot` or `item_rpg_round`, in a straight line, or `nil` |

Derive from it to change a few answers and keep the rest:

```lua
local Host = setmetatable ({}, { __index = nextsoldier.host.DEFAULT })

function Host:SolidMask () return MASK_PLAYERSOLID end

nextsoldier.host.Install (Host)
```

## Notes

- `Install` replaces the previous host whole. To restore the default, install
  `nextsoldier.host.DEFAULT` again.
- Whether the installed host is a soldier's is decided when it is installed. Adding the
  five methods to the table afterwards does not make `Soldier ()` succeed; install it
  again.
- `nextsoldier.host` loads on both realms because `GazeUpdate` runs on clients.
