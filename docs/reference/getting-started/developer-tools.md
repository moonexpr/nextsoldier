# Developer tools

NextBot2 ships its own tools for seeing what an actor does, recording why, and taking parts of it
away until the fault is left alone. They are console commands (`nb2_*`), a context menu on every
actor, and a few fields on your class. This page teaches the order to use them in. What each command
accepts and prints is in [Console commands and convars](../nextbot2/console.md); the modules behind
them are in [nextbot2.debug](../nextbot2/debug.md); the hooks a class answers are under
[Debugging](../nextbot2/base-nextbot2.md#debugging) on `base_nextbot2`. This page does not repeat
them.

## Read this first: what has been checked live

[Status](../status.md) lists what has run on a real server. No `nb2_*` command is on that list.
The repository's tests cover the rules behind them (parsing, matching, report text), but the
`nb2_debug` overlays, the tracer, `nb2_probe` and `nb2_routes` are not recorded as checked on a
live server. The repository's design plan for the debugger lists live checks still owed for the tracer, the probe
and the route recorder. This page was written from the source and nothing here was run. If a
command misbehaves, assume the tool may be wrong as well as your actor, and say so in the report.

!!! note "Design note"
    The design note [`docs/layout-and-debugger-plan.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/layout-and-debugger-plan.md) (outside this site, last dated 2026-11-27) records the intent; where it differs from the code, the code is what this page describes.

## Two tool families that do not share state

| Family | Commands | Answers | Who may run it |
|---|---|---|---|
| **Overlays** | `nb2_debug_select`, `nb2_debug`, `nb2_debug_filter`, `nb2_behavior_print`, `nb2_dump` | Shows what each actor is doing right now. | A superadmin in the game. From the server console they do nothing, with no message. |
| **Tracer** | `nb2_select`, `nb2_track`, `nb2_watch`, `nb2_report`, `nb2_probe`, `nb2_routes` | Shows what an actor did over the last while, and what made it do that. | A superadmin, or the server console and rcon. Anyone else is ignored silently. |

`nb2_debug_select` and `nb2_select` are **two separate selections**. The first picks the actor the
`COST`, `NAV`, `NOTES` and `MARKS` layers draw, and the actor `nb2_dump` and `nb2_behavior_print`
use. The second picks the actors the tracer records. Selecting in one does not select in the other.
Each superadmin has their own of both, and the server console has one tracer session shared with
rcon.

The tracer sees only `base_nextbot2` entities. A bot player (a `nextbot_walker`, say) shows up in
the overlays, but `nb2_select` never records one: the tracer walks the NPCs alone. For a bot
player, use the overlays and `nb2_behavior_print`.

## The workflow

Debug in this order. Each step narrows what the next one has to explain.

1. **Look.** Aim at the actor, run `nb2_debug_select`, then `nb2_debug PATH BEHAVIOR`. Is it
   walking where you think, and in the action you think. Check both. Most bugs end here.
2. **Record.** If the overlay shows a wrong state but not how it got there, trace the actor:
   `nb2_select`, `nb2_track start`, provoke it, `nb2_report`.
3. **Catch.** If the fault is rare, add a `nb2_watch` for the step you expect and let it run. An
   alert prints the actor's last 20 steps.
4. **Isolate.** If you cannot tell which component is at fault, turn the others off in the class
   (below) and run steps 1 to 3 again.
5. **Replay.** For a routing fault, `nb2_probe` walks the same points with a bare path follower,
   and `nb2_routes` records searches you can replay outside the game.

### Look: the overlays

Replies to the overlay commands come in your chat. `nb2_debug` takes layer names, each the start
of a name in any case, and **toggles** them. With no argument it turns every layer off.

```text
nb2_debug_select
nb2_debug PATH BEHAVIOR
```

The layers that draw every actor are `PATH`, `BEHAVIOR`, `LOOK_AT` and `VISION`. `COST`, `NAV`,
`NOTES` and `MARKS` draw the selected actor only, so they draw nothing until `nb2_debug_select` has
chosen one (the command warns you when it has not). `GAME1` and `ADDON1` to `ADDON3` are slots a
library claims; they draw nothing until one does
([the custom slots](../nextbot2/debug.md#the-custom-slots)). `nb2_debug HELP` lists the claimed
ones. An abbreviation names the first layer in order that begins with it, so `N` is `NAV` and you
need `NO` for `NOTES`.

`MARKS` is wired to the hook `NextBot2DebugMark`, and nothing in this repository raises that hook.
Expect an empty layer unless your own code raises it.

The same actions are on the context menu: hold the context-menu key (C) and right-click an actor
that is a `base_nextbot2` descendant or a bot player. Superadmins see **Select NPC for Debug** and
a **Debug NPC** submenu with the layers, *Print behavior to console*, and *Dump last path search*.
A gamemode or addon can add entries with the client hook `NextBot2DebugMenu (menu, index)`.

Two commands write down what you see:

- `nb2_behavior_print` prints the actor's action stack and recent changes to your console. Give it
  an entity index, or it uses the `nb2_debug_select` actor.
- `nb2_dump` writes the selected actor's last path search as JSON under `garrysmod/data/nb2/`. It
  refuses until the actor has searched since you selected it, because a search is recorded only
  while someone watches the actor.

### Record: steps

The tracer records **steps**, one thing an actor did: a time, a component, a kind and a detail. The
steps the code on disk raises:

| Component | Kinds |
|---|---|
| `behavior` | `enter`, `done`, `suspend`, `resume`, and `changes` (a class's own named behavior changing) |
| `locomotion` | `state`, `path`, `obstacle`, `repath`, `stalled`, `beside`, `leap`, `vault`, `hop`, `ladder`, `landed hard`, and `probe` from a probe's follower |
| `vision` | `sees`, `loses sight of`, `enemy`, `enemy lost` |
| `body` | `plays`, `crouches`, `stands`, `says` |

The held weapon is not a step. A component name may be shortened to its first letters, and the
first in the order `behavior`, `vision`, `locomotion`, `body` that fits wins: `b` is `behavior`,
`bo` is `body`, `loco` is `locomotion`.

```text
nb2_select
nb2_track start locomotion behavior
nb2_report 15
```

`nb2_select` with no argument takes the actor under your crosshair; from the server console, give
an entity index, a class name (`nb2_select npc_civilian`) or `all`. `nb2_track start` refuses
until something is selected. `nb2_report 15` prints the last 15 seconds to your console;
`nb2_report file` writes `garrysmod/data/nextbot2/reports/<map>-<time>.txt`; `json` gives one step
a line. `nb2_track stop` keeps what was recorded, and `nb2_track clear` forgets it.

The `behavior` steps carry the reason an action ended, as in `enter Wander -> FightBack: "..."`,
only if the engine binary has `nextbot2.engine.SetActionObserver`. Without it the tracer compares
each traced actor's action stack every tick and reports `enter`, `done`, `suspend` and `resume` with
no reasons. To see which you have, run this on the server:

```text
lua_run print (nextbot2.engine.SetActionObserver)
```

A function means reasons; `nil` means stack comparison.

### Catch: watches

A watch is an alert rule. It needs no `nb2_track`. It watches only the actors your
`nb2_select` names.

```text
nb2_watch add behavior enter -> FightBack
nb2_watch add locomotion obstacle
nb2_watch state loco.motion.climb
nb2_watch list
nb2_watch clear 2
```

- `add COMPONENT KIND [PATTERN]`: the kind is matched whole, in lower case, or `*` for any. The
  pattern is a glob (`*` is any run of characters) searched anywhere in the step's detail.
- `state PATH`: alerts each time a value inside the actor's `self.state` changes, with the old and
  new value. The path is names joined by dots. The first look only records the value, so the first alert
  comes with the first change.

An alert goes to the server log and, for a player's session, to their chat, followed by the actor's
last 20 steps. The server console's session alerts in the log alone.

### Isolate: turn components off

`base_nextbot2` is built of four components: **behavior**, **locomotion**, **body** and
**vision**. None calls another; each asks the actor, and the actor asks the one it needs. A class can
therefore turn one off, and the actor is built with a stand-in that answers every method and does
nothing ([nextbot2.components](../nextbot2/components.md#turning-a-component-off)).

```lua
ENT.NextBotFeatures = { vision = false }
```

Name only what you change; the rest stay as the base has them. What the actor does then:

| Off | The actor |
|---|---|
| `vision` | Sees and hears no one, so it has no enemy and its class is told of none. |
| `body` | Keeps its model and hull, never crouches, and no longer animates itself; the engine calls `BodyUpdate`, where your class animates it. |
| `locomotion` | Follows no path and makes no climb. Asking it to is an error. |
| `behavior` | Adopts no root action, so nothing drives it. GMod's own behavior calls `BehaveStart` and `BehaveUpdate`, where your class drives it. |

To swap rather than remove, `ENT.NextBotOverrideComponents = { vision = { make = MyVision.New } }`
builds your own object for locomotion, body or vision, and `ENT.Behavior` names a different root
action. Use that to test a rewritten component against the stock rest.

A spawn is refused, and the actor removed, when a component you keep needs one you turned off
(native locomotion needs a body), when the class needs it (`ENT:NeededComponents`), or when one is
both off and given. `base_nextsoldier` needs all four, so you cannot turn any off on a soldier.
The refusal prints to the server console, so read it after the spawn.

How to use it: make a copy of your class with everything off except the component under test,
spawn it, and run Look, Record and Catch on it. A fault that disappears when the other three are
off is in the interaction; one that stays is in the component. The cut is checked when the actor is
built, so it takes a respawn, not a reload of the running actor.

### Replay: probe and route record

`nb2_probe` spawns an `npc_pathfollower`, which has no behavior of your class in it, and has it
walk points: `nb2_probe X Y Z X Y Z [X Y Z...]` (two points or more), or `nb2_probe path`, which
walks each selected actor's current path from where that actor stands. The follower reports in your
chat when it ends (`reached N of M points in S s, K findings`), prints its findings to the server
log, writes its report to `garrysmod/data/nextsoldier/probes/`, and is removed. It needs the
binary module. If a bare follower walks a route your actor cannot, the fault is in the actor, not the
map.

`nb2_routes record`, `stop` and `dump` record the path searches of the actors `nb2_select` names (up
to 1000) and write them to `garrysmod/data/nextbot2/routes/<map>-<time>.dat`, for the offline
replay of [`nextbot2.debug.route_record`](../nextbot2/debug.md#nextbot2debugroute_record).

## Writing for the tools

Your class is traced without doing anything. To add steps of your own, report them from where
they happen, and ask `self.DebugTraced` first so an untraced actor pays nothing to word them:

```lua
function ENT:OnTookCover (spot)
	if self.DebugTraced then self:DebugStep ("behavior", "cover", tostring (spot)) end
end
```

A step needs one of the four component names to be watchable. A kind is one word to a watch, so
`nb2_watch add behavior cover` catches it. A kind with spaces in it (the built-in `enemy lost`,
`loses sight of`, `landed hard`) cannot be named by a watch; watch `*` and a pattern, or read it
in the report.

What the overlay calls the actor is its `DebugBehavior` name or its class, from `ENT:DebugStack`.
Set `ent.DebugDrawPath = true` on the server to have its `Think` draw its paths without the
overlay. A gamemode whose actors are plain players offers them to the overlays through the hook
`NextBot2DebugBots (found)`
([nextbot2.debug.subjects](../nextbot2/debug.md#nextbot2debugsubjects)), and a library draws its
own layer by claiming a slot.

A bot player of the shipped class is put in the game with `nb2_walker_add [NAME]` and sent with
`nb2_walker_goto [X Y Z]` (no point means where you look; the server console must give one).
Both run for a superadmin or the server console. See
[A first bot player](first-bot-player.md).

## A worked session

A citizen that will not go where it should. This is a plan built from the source; none of it was
run. As a superadmin in the game, looking at the citizen:

```text
nb2_debug_select
nb2_debug PATH BEHAVIOR
```

The path leg stops short, and the behavior box says it is in `Wander`. It should have gone to
`FightBack` when hit. Record it:

```text
nb2_select
nb2_track start locomotion behavior
nb2_watch add behavior enter -> FightBack
```

Hit the citizen. If the watch fires, the alert in chat shows the 20 steps before it. If not,
read what it did instead:

```text
nb2_report 15
nb2_report file
```

The report shows `locomotion` repeating `obstacle`, then `repath`. It looks like a routing fault,
not a behavior one. Ask whether a bare follower can walk it:

```text
nb2_probe path
```

If the follower reaches every point, take the question to the actor. Turn `vision` and `body` off in
a test copy of the class (`ENT.NextBotFeatures = { vision = false, body = false }`), respawn, and
run the same watch. If it still stalls, the cause is in locomotion or the path. Write the search
down for later:

```text
nb2_debug_select
nb2_dump
nb2_routes record
nb2_routes stop
nb2_routes dump
```

(`nb2_routes record` takes the `nb2_select` actors, so the `nb2_select` above still applies.)

From the server console or rcon the tracer works the same, with no crosshair:
`nb2_select npc_civilian`, `nb2_track start`, `nb2_report`. The overlays do not run there at all.

## Mistakes people make

- **Selecting with one command and reading with the other.** `nb2_debug_select` does not feed
  `nb2_report`, and `nb2_select` does not feed the overlays or `nb2_dump`.
- **Running `nb2_debug PATH` twice.** It toggles, so the second run turns the layer off. Run it
  with no argument and every layer goes off. Read the line it prints back, which names the layers
  now on.
- **Aiming at nothing.** `nb2_debug_select` with no actor under the crosshair clears the selection
  and says so. `nb2_select` says no actor is under your crosshair and keeps the old one.
- **Expecting `COST`, `NAV`, `NOTES` or `MARKS` to draw every actor.** They draw the selected actor.
- **Expecting `MARKS` to show something.** Nothing raises its hook here.
- **`nb2_dump` right after selecting.** The actor has to search again after you select it.
- **Running `nb2_probe` and then `nb2_report` for your actor.** The probe replaces your tracer
  selection with the follower and starts tracking if you were not. Select your actor again.
- **A watch with no selection.** It watches the actors you select, and `nb2_watch` says so when you
  have none.
- **Watching a kind with a space in it.** `nb2_watch add vision enemy lost` reads `lost` as a
  pattern on the `enemy` kind.
- **A pattern broader than you meant.** `nb2_watch add behavior enter FightBack` also matches an
  action that leaves `FightBack`, since the detail reads `A -> B`. Use `-> FightBack`.
- **Reading no reasons as no cause.** Without `SetActionObserver` the behavior steps carry no
  reasons.
- **Tracing a bot player.** Not covered, see above.
- **Turning a component off in a soldier.** `base_nextsoldier` needs all four and is refused.
- **Actors that cannot see what you expect.** `nextbot2_vision_pvs` (default `1`) skips tracing for
  what the PVS leaves out; set it to `0` to trace for everything. `ENT.CullByPVS = false` does
  the same for one class.
- **Actors that look jerky on your screen.** The client convar `nextbot2_smooth` (default `1`)
  draws them between the engine's steps; `0` shows the real positions.

## Where next

- [Console commands and convars](../nextbot2/console.md): every command and convar, one section
  each.
- [nextbot2.debug](../nextbot2/debug.md): the layers, the tracer's rules, the custom slots, the
  route record, the subject port.
- [nextbot2.components](../nextbot2/components.md): the four components and their stand-ins.
- [A first NPC on base_nextbot2](first-nextbot.md) and the
  [haunted doll guide](../guides/haunted-doll.md), which turns `vision` off.
