# NextSoldier

The soldier AI on NextBot2, published as the global `nextsoldier`. Use it when you want a
bot that holds weapons, belongs to factions, speaks, and works in a squad; for a plain bot,
[NextBot2](../nextbot2/index.md) alone is enough.

| Page | What it covers | State |
|---|---|---|
| [nextsoldier.host](host.md) | What a soldier needs of its gamemode, and the default host | Full |
| [base_nextsoldier](base-nextsoldier.md) | The soldier entity: factions, intention, weapons, aim | Stub |
| [nextsoldier_bot](nextsoldier-bot.md) | The soldier as a bot player: its port, walk, legs and threats | Stub |
| [nextsoldier.body](body.md) | Gestures, guns, response rules (speech) | Stub |
| [nextsoldier.behavior](behavior.md) | The soldier port, the legs and their actions, danger and pace | Stub |
| [nextsoldier.squad](squad.md) | Orders, radio, director, chain of command, missions | Stub |
| [nextsoldier.locomotion](locomotion.md) | Path cost strategies | Stub |
| [nextsoldier.engine](engine.md) | The binary module's native action kinds and path walkers | Full |

## How the pieces fit

A soldier runs **two trees of actions**. Its *main tree* decides what it fights and does;
its *legs* decide where its feet are, according to its squad's order. The split is Left 4
Dead 2's.

- The entity [`base_nextsoldier`](base-nextsoldier.md) is one soldier, usable on its own:
  it finds enemies by faction, chases and shoots.
- A **squad** is not an entity. It is an *order* (a table made by
  [`nextsoldier.behavior.group_identity`](behavior.md#nextsoldierbehaviorgroup_identity) or a
  mission in [`nextsoldier.squad`](squad.md)) that the gamemode gives to each member's legs.
- What sits above the squad (which squads exist, where they are sent) is the gamemode's and
  is outside this library.
