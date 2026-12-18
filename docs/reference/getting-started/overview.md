# What NextBot2 and NextSoldier are

Welcome. If you have ever written a NextBot for Garry's Mod and wished it behaved more like
the actors of Team Fortress 2 or Left 4 Dead 2, this addon is for you. It gives you two Lua
libraries, one built on the other, so you can take as much or as little as your actor needs.

- **NextBot2** (the global `nextbot2`) is the base every actor stands on: the entity
  `base_nextbot2`, bot players run by a Lua class, and what both read (actions, vision,
  locomotion helpers, a debug layer). It reads nothing of NextSoldier, so a plain actor needs
  nothing more.
- **NextSoldier** (the global `nextsoldier`) is a soldier built on NextBot2: the entity
  `base_nextsoldier`, its gestures, weapons and speech, and squad behaviours. Reach for it
  when your actor should fight alongside others.

Two more pieces have to be in place before an actor runs.

- **foundation** is a third addon both libraries stand on (data structures, a statechart,
  ports). It must be installed too, and the addon's autorun loads it first.
- **`gmsv_nextbot2`** is the first of two binary modules that ship beside the libraries. The
  libraries load without the modules, but every actor needs this one.

## How NextBot2 differs from `base_nextbot`

If you have written a stock GMod NextBot, these are the differences that matter first.

| `base_nextbot` | `base_nextbot2` |
|---|---|
| `ENT:RunBehaviour ()` is a coroutine you write | No coroutine. An actor's behaviour is a tree of **actions**: classes with `OnStart`, `Update`, `OnEnd` hooks that the engine starts, updates, suspends and ends |
| `self:MoveToPos (pos)` blocks the coroutine | `self:FollowPath (goal)`, `self:ChasePath (target)` and `self:PrecisePath (goal)` are asked once and return the move the actor's locomotion keeps; the action hears how it ended (`OnMoveToSuccess`, `OnMoveToFailure`) |
| `BehaveStart` and `BehaveUpdate` drive it | They are not called, unless the class turns its behaviour component off (`ENT.NextBotFeatures`) |
| Works on any server | Needs the binary module `gmsv_nextbot2`; without it a `base_nextbot2` entity says why and is removed |
| The `NEXTBOT` hooks (`ENT:OnInjured`, `ENT:OnKilled`, `ENT:OnContact`, ...) | Still fire |

## Words used throughout

**Actor**
:   A non-human gameplay participant: an NPC or a bot player.

**Entity**
:   A technical gameplay object. Players, actors and the game world are all entities.

**NPC**
:   An actor that does not mimic player behaviour: an entity on `base_nextbot2`.

**Bot player**
:   An actor that mimics player behaviour and takes up a player slot. It is a player the server made with the binary's `nextbot2.engine.CreateBotPlayer` and that a Lua class
    runs. The source also calls it a `CLuaNextBotPlayer`.

**Input controller**
:   The instance of a bot player's class. It holds what the bot player means to do (`self.state`).
    Every method of it takes the player as its first argument, named `me`.

**Action**
:   One behaviour: a table of hooks. Actions form a stack (one action can suspend for
    another) and a tree (an action can contain a child action). This is TF2's and L4D2's
    NextBot `Action<Actor>`.

**`me`**
:   What an action's hooks are handed after the action itself. For a `base_nextbot2` entity
    it is the entity; for a bot player it is the player.

**Root**
:   The action at the top of an actor's behaviour. `base_nextbot2`'s is registered as
    `"NextBot2"`, a bot player's as `"NextBotPlayer"`. A class names its own in
    `ENT.Behavior` or `BOT.Behavior`.

**Legs**
:   An optional second tree of actions that runs beside the main one, after it, each update
    (as Left 4 Dead 2's survivors have). No actor has them by default. An entity equips them
    with [`engine.InsertGroup`](../nextbot2/engine.md); a bot player's class returns their first
    action from `BOT:GetResponder`.

**Profile**
:   A class's tunable values, grouped in tables named `...Defaults`
    (`LocomotionDefaults`, `BodyDefaults`, ...). A class sets only the values it changes;
    each actor gets its own copy.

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
