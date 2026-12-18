# NextBot2

The NextBot base, published as the global `nextbot2`, with its registry of actions
(`action_registry`), its nav annotations (`nav_notes`), its entities and its bot player classes.

## Start here

| Page | What it covers | State |
|---|---|---|
| [base_nextbot2](base-nextbot2.md) | The entity an NPC derives from | Full |
| [nextbot2.behavior.action](action.md) | Writing actions: hooks, results, events, queries | Full |
| [action_registry](action-registry.md) | Registering actions by name; required responders | Full |
| [nav_notes](nav-notes.md) | Annotations dropped on the nav mesh at run time | Stub |
| [nextbot2.player](player.md) | Bot players: classes, loading, making bots | Full |
| [base_nextbot_player](base-nextbot-player.md) | The class a bot player's class derives from | Full |
| [nextbot2.player.usercmd and commands](usercmd.md) | A bot player's keys and console commands | Full |
| [nextbot2.host](host.md) | What every bot needs of its gamemode | Full |

## The collections

| Page | What it covers | State |
|---|---|---|
| [nextbot2.bots](bots.md) | The set of live `base_nextbot2` bots | Full |
| [nextbot2.world](world.md) | Clips, doors, portals between nav areas, travel queries | Full |
| [nextbot2.body](body.md) | Attention, gaze, noise, a bot player's aim, sentences, melee timing | Full |
| [nextbot2.locomotion](locomotion.md) | Walking a bot player with the engine's follower; flight; retreat search | Stub |
| [Extensions to navmesh and Path](extensions.md) | `Path ("follow")`, sprint jumps, `CNavArea` and `CNavLadder` additions | Stub |
| [nextbot2.vision](vision.md) | The vision component; hearing gunfire | Stub |
| [nextbot2.behavior](behavior.md) | Event and query names, the battery, intention rules | Full |
| [nextbot2.components](components.md) | A bot's four components; cutting and replacing them | Full |
| [nextbot2.player.actors](player-actors.md) | What a bot player's components answer the engine | Full |
| [nextbot2.engine](engine.md) | The binary module's functions | Stub |
| [nextbot2.debug](debug.md) | The debug layer's rules | Stub |

## Entities, classes and the console

| Page | What it covers | State |
|---|---|---|
| [nextbot_walker](nextbot-walker.md) | A ready-made bot player that walks where it is sent | Stub |
| [nextbot_cscanner](nextbot-cscanner.md) | HL2's city scanner: a flying bot and a family of actions | Stub |
| [info_annotator](info-annotator.md) | The controller of the map's nav annotations | Stub |
| [func_nav_prerequisite](func-nav-prerequisite.md) | TF2's brush that sends bots through a place first | Stub |
| [npc_pathfollower](npc-pathfollower.md) | A bench for testing paths | Stub |
| [Console commands and convars](console.md) | Every command and convar | Stub |
