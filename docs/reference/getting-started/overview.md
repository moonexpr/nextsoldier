# What NextBot2 and NextSoldier are

Two Lua libraries ship in one addon, with two binary modules beside them. The libraries
load without the modules, but every bot needs the first, `gmsv_nextbot2`.

| Library | Global | What it is |
|---|---|---|
| NextBot2 | `nextbot2` | The NextBot base: the entity `base_nextbot2`, bot players run by a Lua class, and what both read (actions, senses, locomotion helpers, a debug layer). It reads nothing of NextSoldier. |
| NextSoldier | `nextsoldier` | The soldier on NextBot2: the entity `base_nextsoldier`, its gestures, weapons and speech, and squad behaviours. |

Both stand on a third addon, **foundation** (data structures, a statechart, ports), which
must be installed too. The addon's autorun loads foundation first.

## How NextBot2 differs from `base_nextbot`

If you have written a stock GMod NextBot, these are the differences that matter first.

| `base_nextbot` | `base_nextbot2` |
|---|---|
| `ENT:RunBehaviour ()` is a coroutine you write | No coroutine. A bot's behaviour is a tree of **actions**: classes with `OnStart`, `Update`, `OnEnd` hooks that the engine starts, updates, suspends and ends |
| `self:MoveToPos (pos)` blocks the coroutine | `self:FollowPath (goal)`, `self:ChasePath (target)` and `self:PrecisePath (goal)` are called every update and answer `"moving"`, `"reached"`, `"obstacle"` or `"unreachable"` |
| `BehaveStart` and `BehaveUpdate` drive it | They are not called, unless the class turns its behaviour component off (`ENT.NextBotFeatures`) |
| Works on any server | Needs the binary module `gmsv_nextbot2`; without it a `base_nextbot2` entity says why and is removed |
| The `NEXTBOT` hooks (`ENT:OnInjured`, `ENT:OnKilled`, `ENT:OnContact`, ...) | Still fire |

## Words used throughout

**Bot**
:   A NextBot2 entity (an NPC on `base_nextbot2`), or a bot player.

**Bot player**
:   A player the server made with the binary's `nextbot2.engine.CreateBotPlayer` and that a Lua class
    runs. The source also calls it a `CLuaNextBotPlayer`.

**Input controller**
:   The instance of a bot player's class. It holds what the bot means to do (`self.state`).
    Every method of it takes the player as its first argument, named `me`.

**Action**
:   One behaviour: a table of hooks. Actions form a stack (one action can suspend for
    another) and a tree (an action can contain a child action). This is TF2's and L4D2's
    NextBot `Action<Actor>`.

**`me`**
:   What an action's hooks are handed after the action itself. For a `base_nextbot2` entity
    it is the entity; for a bot player it is the player.

**Root**
:   The action at the top of a bot's behaviour. `base_nextbot2`'s is registered as
    `"NextBot2"`, a bot player's as `"NextBotPlayer"`. A class names its own in
    `ENT.Behavior` or `BOT.Behavior`.

**Legs**
:   An optional second tree of actions that runs beside the main one, after it, each update
    (as Left 4 Dead 2's survivors have). A class names its first action in `ENT.Legs` or
    `BOT.Legs`.

**Profile**
:   A class's tunable values, grouped in tables named `...Defaults`
    (`LocomotionDefaults`, `BodyDefaults`, ...). A class sets only the values it changes;
    each bot gets its own copy.

**Host**
:   A table of functions the gamemode installs, answering what the libraries need to know
    about the mode: how a body steps and jumps, who is on which team, what a body collides
    with. See [The host a gamemode installs](host.md).

**Engine**
:   `nextbot2.engine`, the functions the binary module publishes. See
    [nextbot2.engine](../nextbot2/engine.md).

## What is not here

Strategy above the squad (fire teams, lanes, scenarios) is a separate addon, and rounds and
teams are the hosting gamemode's. Neither is documented in this reference.
