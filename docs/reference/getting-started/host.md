# The host a gamemode installs

NextBot2 does not know your gamemode's rules. What it needs to know, it asks a **host**: one
table of methods the gamemode installs once, as it loads.

You do not have to write one. The addon installs a default host
([`nextsoldier.host.DEFAULT`](../nextsoldier/host.md#default)) with Garry's Mod's own
answers, so an actor works on Sandbox or any gamemode. Write a host when your mode's answers
differ: its teams, its movement, its factions.

## What a host answers

Six methods are needed by every actor ([`nextbot2.host.NEXTBOT`](../nextbot2/host.md)), and
three more by a soldier ([`nextsoldier.host.SOLDIER`](../nextsoldier/host.md)). Each is
called as a method (`host:Movement ()`).

| Method | Returns | Needed by |
|---|---|---|
| `Movement ()` | `stepHeight, jumpHeight`: how high a body steps and jumps, in units | every actor |
| `PathClearance (bot)` | `nextbot2.locomotion.clearance.OfBody (bot, mask)`: where the actor's hull fits, under the mask walkers move by on this map; `nil`: everywhere | every actor |
| `PathDebug ()` | what records a watched path search; `nextbot2.debug.model` is NextBot2's own | every actor |
| `Marksmanship ()` | `{ track = { alpha, beta, gamma }, pan = { frequency, damping, pursuit } }`: how an actor's eyes follow a moving target and how a bot player's aim pans onto it | every actor |
| `SolidMask ()` | the mask a body collides with (`MASK_NPCSOLID`, `MASK_PLAYERSOLID`, ...) | every actor |
| `TeamOf (ent)` | the team number `ent` fights for | every actor |
| `PlayerFactions (ply)` | a list of the factions a player is in | soldiers |
| `FactionEnemy (faction)` | the faction this one is hostile to on sight, or `nil` | soldiers |
| `GazeUpdate (ent, facing, fighting, hint, team, urgent, enemy)` | nothing; turns a soldier's head. Client side | soldiers |

## Installing your own

The simplest host changes a few answers and keeps the default for the rest. Install it from
a shared gamemode file, as the gamemode loads and before any actor exists:

```lua
-- gamemodes/mymode/gamemode/sh_bots_host.lua, included from shared.lua
local Default = nextsoldier.host.DEFAULT

local Host = setmetatable ({}, { __index = Default })

-- Actors on this mode are stopped by player clips, as players are.
function Host:SolidMask () return MASK_PLAYERSOLID end

-- Players fight for their team, and this mode's NPCs for the team it gave them
-- (MyModeTeam is this example's own field); props fight for no one.
function Host:TeamOf (ent)
	if ent:IsPlayer () then return ent:Team () end
	return ent.MyModeTeam or TEAM_UNASSIGNED
end

nextsoldier.host.Install (Host)
```

`nextsoldier.host.Install` installs the host for both libraries. It raises an error naming
any of the six `NEXTBOT` methods the table does not answer. Use it rather than
`nextbot2.host.Install` whenever NextSoldier is loaded, which it is with this addon: it
installs NextBot2's host too, and keeps the soldier's part where the table answers it.

!!! note "Install on both realms"
    `GazeUpdate` runs on clients, and the host modules load on both realms. Install your
    host from a shared file so clients have it too.

## Reading the host

Your own code can read the installed host:

```lua
local stepHeight, jumpHeight = nextbot2.host.current:Movement ()

-- the soldier's part, or an error saying what the mode's host lacks
local factions = nextsoldier.host.Soldier ():PlayerFactions (ply)
```

## Reference

- [nextbot2.host](../nextbot2/host.md): the port every actor needs.
- [nextsoldier.host](../nextsoldier/host.md): the soldier's port, and the default host.
