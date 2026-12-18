# NextBot2

The NextBot base, published as the global `nextbot2`, with its registry of actions
(`action_registry`), its nav annotations (`nav_notes`), its entities and its bot player classes.

## Start here

| Page | What it covers |
|---|---|
| [base_nextbot2](base-nextbot2.md) | The entity an NPC derives from |
| [nextbot2.behavior.action](action.md) | Writing actions: hooks, results, events, queries |
| [action_registry](action-registry.md) | Registering actions by name; required responders |
| [nav_notes](nav-notes.md) | Annotations dropped on the nav mesh at run time |
| [nextbot2.player](player.md) | Bot players: classes, loading, making bot players, their components |
| [base_nextbot_player](base-nextbot-player.md) | The class a bot player's class derives from |
| [VInputCmd and nextbot2.player.commands](vinputcmd.md) | A bot player's keys and console commands |
| [nextbot2.host](host.md) | What every actor needs of its gamemode |

## The collections

| Page | What it covers |
|---|---|
| [nextbot2.npc](npc.md) | The set of live `base_nextbot2` NPCs |
| [nextbot2.world](world.md) | Clips, doors, portals between nav areas, travel queries |
| [nextbot2.body](body.md) | Attention, gaze, noise, a bot player's aim, sentences, melee timing |
| [nextbot2.locomotion](locomotion.md) | Walking a bot player with the engine's follower; flight; retreat search |
| [Extensions to navmesh and Path](extensions.md) | `Path ("follow")`, sprint jumps, `CNavArea` and `CNavLadder` additions |
| [nextbot2.vision](vision.md) | The vision component; hearing gunfire |
| [nextbot2.behavior](behavior.md) | Event and query names, the battery, intention rules |
| [nextbot2.components](components.md) | An actor's four components; cutting and replacing them |
| [nextbot2.engine](engine.md) | The binary module's functions and the handles they give |
| [nextbot2.debug](debug.md) | The debug layer's rules |

## Entities, classes and the console

| Page | What it covers |
|---|---|
| [nextbot_walker](nextbot-walker.md) | A ready-made bot player that walks where it is sent |
| [nextbot_cscanner](nextbot-cscanner.md) | HL2's city scanner: a flying actor and a family of actions |
| [info_annotator](info-annotator.md) | The controller of the map's nav annotations |
| [func_nav_prerequisite](func-nav-prerequisite.md) | TF2's brush that sends actors through a place first |
| [npc_pathfollower](npc-pathfollower.md) | A bench for testing paths |
| [Console commands and convars](console.md) | Every command and convar |
