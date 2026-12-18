---
icon: fontawesome/solid/diagram-project
---

# :fontawesome-solid-diagram-project: Theory & Architecture

These pages explain why NextBot2 and NextSoldier are built the way they are. For what a function
takes and returns, use the libraries' pages in the sidebar.

| Page | What it explains |
|---|---|
| [The input controller](input-controller.md) | How a bot player's keys are made: the input controller, the user command, and the native input slots under them. |
| [Spatial operations on the nav mesh](spatial-mesh-operations.md) | How the mesh is queried, searched and annotated, and which side runs each. |

## Design notes

The longer **design notes** live in the repository's `docs/` folder and are not part of this site.
Each records how the code was on the day it was written; where a note disagrees with the code, the
code is right.

- [ARCHITECTURE](https://github.com/moonexpr/nextsoldier/blob/indev/docs/ARCHITECTURE.md): how NextSoldier sits on *Source*'s NextBot, its memory layout, and where *Rust*, Lua and C++ meet.
- [PERFORMANCE](https://github.com/moonexpr/nextsoldier/blob/indev/docs/PERFORMANCE.md): what a soldier costs a server and what has been done about it.
- [Batteries](https://github.com/moonexpr/nextsoldier/blob/indev/docs/batteries.md): actor, squad and team fatigue as a budget of costly work.
- [A `NextBotPlayer<CGMOD_Player>` consumer](https://github.com/moonexpr/nextsoldier/blob/indev/docs/gmod-player-bot.md): notes on matching `CTFBot` on *GMod*'s bot player.
- [Lua audit](https://github.com/moonexpr/nextsoldier/blob/indev/docs/lua-audit.md): what the native side replaced in `lua/nextsoldier`.
- [NextBot2 split plan](https://github.com/moonexpr/nextsoldier/blob/indev/docs/nextbot2-split-plan.md), [layout and debugger plan](https://github.com/moonexpr/nextsoldier/blob/indev/docs/layout-and-debugger-plan.md), [ephemeral nav annotations](https://github.com/moonexpr/nextsoldier/blob/indev/docs/nav-annotations-plan.md), [API authoring plan](https://github.com/moonexpr/nextsoldier/blob/indev/docs/api-authoring-plan.md): the plans.
