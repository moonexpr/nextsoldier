# nextbot2.vision

**Realm:** server · **Source:** `lua/nextbot2/vision.lua`

What a bot perceives, named after NextBot's `IVision`: its vision, the bodies it looks at, and
gunfire heard.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextbot2.vision

A bot's vision component, made by the binary module, and the world it looks at. The vision
looks, remembers, ranks and reports, and never calls into Lua: a bot's class sets it up and
reads what changed from its events. [`base_nextbot2`](base-nextbot2.md#vision-and-enemies)
wraps it in the entity's own methods, which is where most code should reach it.

A bot also hears gunfire, as TF2's bots do: one that hears a shot within earshot turns to look,
and its vision does the rest. A listener is `{ team, pos }`; a shot is `{ team, pos, dir }`
(`team` is `nil` for a shot from no side, `dir` a unit vector).

<!-- reference: module nextbot2.vision lua/nextbot2/vision.lua -->

| Name | What |
|---|---|
| `HEARING_RANGE` | `3000`: how far away a shot is heard, in units |
| `HEARING_AIM_REACH` | `1000`: on hearing an ally's shot, a listener looks this far along the shot's aim, toward what the ally fights |
| `HeardLookAt (listener, shot)` | Where the listener looks on hearing the shot (an enemy's or a sideless shot: at the shooter), or `nil` when out of earshot |
| `Factions (ent)` | **Returns** the factions `ent` is in, as every vision reads them: a bot player's its own (its input controller's `GetFactions`), another player's as the mode says (the host's `PlayerFactions`), any other body's own `GetFactions ()`; `nil` for a body in none |
| `Vision (bot, sight)` | Makes the vision of `bot` (a `base_nextbot2` entity, or a bot player made by `nextbot2.engine.CreateBotPlayer`). `sight` is a table: `track`, `cullByPVS`, `reaction` and `memory` (seconds), `range` and `noticeNear` (units), `fieldOfView` (degrees), `hostility` (`"relations"`, with `defaultDisposition` and `allyDisposition`, or `"teams"`). An unknown key or a value out of range is an error naming it; so is a server whose binary has no vision |

The methods of the vision it returns are not listed here yet.
