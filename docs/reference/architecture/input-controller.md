# The input controller

This page explains why a bot player is built the way it is. It gives no API listing: the
contracts are in [`nextbot2.player`](../nextbot2/player.md),
[`VInputCmd`](../nextbot2/vinputcmd.md),
[`base_nextbot_player`](../nextbot2/base-nextbot-player.md) and
[`nextbot2.engine`](../nextbot2/engine.md#bot-players). Read
[A first bot player](../getting-started/first-bot-player.md) first.

A **VInput** is a virtual input: a key or a move a bot player presses through its own input rather than from a client's keyboard. A client sends the engine a user command each tick. A bot player has no client, so something has to make that command for it. Two layers do, and this page covers both. The Lua layer composes a user command from what the bot player's components were asked. The native layer makes the keys itself once a path is dispatched.

The term comes from the source. `BOT:DispatchVInputs` and `BOT.VInputsPan` are in `lua/nextbots/base_nextbot_player.lua`. `native/src/nb_player/vinputs.rs` and `vinputs_bind.rs` hold the native half, and `nextbot2.engine.DispatchVInputs` is the entry between them. The Lua layer is `lua/nextbot2/player*` and `lua/nextbots/base_nextbot_player.lua`; the native layer is `native/src/nb_player/`.

Sources read for this page: those files, the engine-side `native/src/nb_intention/main_nextbotplayer.rs`
and `native/src/nb_player/override_bind.rs`.

!!! note "Design notes"
    The design notes [`docs/gmod-player-bot.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/gmod-player-bot.md) and [`docs/ARCHITECTURE.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/ARCHITECTURE.md) (§1.1) record the design on the day each was written. Where they differ from the code, this page follows the code and says so.

## The problem

*GMod*'s bot player (`NextBotPlayer<CGMOD_Player>`, what `player.CreateNextBot` makes) is a player
with an `INextBot` in it, and little more. *TF2*'s `CTFBot` is the same template with three
things *GMod*'s lacks: a `PlayerLocomotion` that turns "go there" into held keys, a `PlayerBody`
that turns "look there" into eye angles, and a behaviour tree on top. In *GMod*'s binary the
locomotion, body and vision components are `INextBot`'s plain ones, which answer nothing of their
own (`native/src/nb_player/component_slots.rs` says so in its header;
[`docs/gmod-player-bot.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/gmod-player-bot.md) marks the absence of a `PlayerLocomotion` as an inference from how the
binary's vtables are referenced, not something run).

The engine's pieces (`PathFollower`, the action stack, a vision's known set) speak to those
components. They say "approach this point" and "aim the head at that". Nothing in the game turns
that into a `CUserCmd`. A bot player whose components are the plain ones follows no path. So
something has to play the missing half of `CTFBot`, and it has to answer three questions: who
turns the engine's asks into keys, where the bot player's intent lives between asks and the tick,
and who has the last word on the command.

The input controller is that answer.

## What it is

Each bot player has one **input controller**: an instance of a Lua class, registered by name,
that coordinates the bot player. It is the counterpart of the entity table of a `base_nextbot2` NPC, and
`base_nextbot_player` is its `base_nextbot2`. Two decisions shape the rest of the design.

**Nothing of the controller is put in the player.** `lua/nextbot2/player.lua` keeps the
controllers in a table keyed weakly by the player (`inputControllers`). Every method is called
`(inputController, me, ...)` with the player as `me`. A bot player is a regular player to the
game: its team, spawns, health, loadout and death are the gamemode's, and the player's own
methods (*GMod*'s `Player` and `Entity`) stay its own. A class method named `Kill` or `Alive`
cannot shadow them, because it is never on the entity. (`docs/ARCHITECTURE.md` §1.1 says
`Attach` "copies the class into the player's entity table". That was true of an earlier
design; the code on disk does not do it.)

**The controller is the server's alone.** `nextbot2/player.lua` and its parts are loaded with
`LoadServer`. Clients simulate no bot player's controller and nothing of it is networked; a class that
draws something sends its own client files as any addon does. This follows from where the work
is: a user command is made on the server for a player nobody is typing for.

## Class registry and lifecycle

A class is a table registered by name (`Register`), and its `Base` field names its parent. `Get`
resolves the chain when a class is used, not when it is registered, so a class file may load
before its base. It links each class to its base by `__index`, including the profile tables the
class lists in `ProfileTables` (each table reads through to the base's table of the same name).
The root of every chain is `base_nextbot_player`, named by `ROOT_CLASS`.

Class files are found in `nextbots/` folders: every addon's `lua/nextbots/`, then each gamemode in
the chain under `<FolderName>/entities/nextbots/`, outermost base first. A later class of a name
replaces an earlier one. `LoadClass` runs the file with the global `BOT` set to a fresh table,
registers it, and calls `Refresh`, which points every live bot player of that name at the new
class. A reloaded class file therefore reaches live bot players. The controller's own parts (its
profile's values, its `state`) are kept, and `Initialize` does not run again.

A bot player's life, in the order the code runs it:

1. `Create (name, botName)` checks the class resolves (`Get`), asks `Refused ()`, and asks the
   installed services' `CreateBot`, which NextBot2 sets to `nextbot2.engine.CreateBotPlayer`.
   It returns `nil` and a reason where any step fails. `Attach` alone adopts a player something
   else made, but its parameter is documented as a player `CreateBotPlayer` made. A player made
   any other way, such as by *GMod*'s own `player.CreateNextBot`, is one "the engine runs no
   actions on".
2. `Attach` makes the controller `{ ClassName = name }` read through to the class, and runs
   `Initialize (ply)`.
3. `Initialize` gives the controller its own copy of each profile table (`SetupProfile`,
   `OnProfile`), makes `self.state`, begins a life (`Reset`), connects the components
   (`SetupComponents`), inserts the root action into the engine's `Behavior`, and inserts the
   responder the class equips, if any. The root is the registered action `BOT.Behavior` names.
4. Each tick, on *GMod*'s `Think` hook, every controller runs `UpdateMove`, `Think` and
   `BodyUpdate`. On `StartCommand`, the command is made (below). The engine runs the tree itself,
   not Lua, and the root action's `Update` sets the bot player's pace.
5. Each life begins with `PlayerSpawn` → `OnSpawn` → `Reset`: fresh `state.life`, `loco`,
   `body`, `vision` and `input`, the kept move let go, a full battery. Damage and death arrive
   through the game's own hooks (`OnInjured`, `OnKilled`, then, after the game has acted,
   `OnHurt`, `OnDied`).
6. Removal, on `EntityRemoved`, drops the controller and runs `OnRemove`, which ends the
   engine's tree under `pcall`, since the binary's own `EntityRemoved` may have let it go first.

The module installs its eight hooks once, under one id, through `Install`, with the game's
functions passed in as **services** (`CreateBot`, `Now`, `Angle`, `RunConCommand`, `AddHook`).
That indirection lets a test install fakes, and lets a mode swap how bot players are made. Each
hook does nothing for a player with no controller.

`Refused` is where the module admits what it depends on. No bot player is made unless the
binary is installed and bound, has `Insert` and `DispatchVInputs`, can search a path, can follow
one, and can measure a hull against the mesh. Nothing of a bot player runs from Lua alone, so
the module has no fallback.

## The user command as a value

A **user command** is what a client sends each tick: buttons, three moves, eyes, mouse counts, an
impulse. A bot player's is a **VInputCmd**, a frozen table made by the global library of that name
(`lua/nextbot2/player/vinputcmd.lua`): calling `VInputCmd (fields)` parses every field once
and refuses the whole command, with an error naming the field, if any is wrong (an unknown field,
a negative or fractional mask, an unknown button name, an impulse outside 0 to 255, a NaN, or
eyes given as a pitch without a yaw). A write to a built command raises an error. Its methods
return copies: `cmd:With (mask, impulse)` with more buttons, `cmd:Press (name)` and
`cmd:Release (name)` a button at a time, `cmd:Hold (word)` after a `+` or `-` key.
`cmd:Has (name)` reads one.

```lua
local cmd = VInputCmd { buttons = { "attack" }, forward = 200, pitch = 0, yaw = 90 }
local crouched = cmd:Press ("duck")

print (cmd.buttons, crouched.buttons)           --> 1 5
print (pcall (function () cmd.forward = 0 end)) --> false (the error says it is a value)
```

Why a value, and not the engine's `CUserCmd` handed around to be edited:

- **Several parties have a say in one tick's command.** The class composes it (or the mode
  gave one), the held `+`/`-` keys add to it, `OnVInputCmd` may replace it, and a ladder may force a
  jump. With a value each party takes one command and returns another, so no party can
  half-write what the next one reads. It is validated once, as it is made, so a wrong button
  never turns up halfway through a tick.
- **The engine's object is a hook argument.** *GMod* hands `StartCommand` a `CUserCmd` that is
  valid only inside the hook. A value can be built ahead of time, made in a test, kept as a field
  of `state`, and compared.
- **Writing happens in one place.** `cmd:Apply (target, angle)` is the only function that touches the
  engine's command: it clears movement and buttons, then sets buttons, the three moves and the
  impulse, and the eyes only where the command has them (a command with no `pitch` and `yaw`
  leaves the player's eyes as they are). It does not select the weapon; `BOT:StartCommand` does
  that with `me:SelectWeapon`.

`Steer (eyeYaw, moveYaw, speed)` exists because a player's moves are relative to where it
looks: walking one way while looking another needs both a forward and a side component.

## `+` and `-` commands

A bot player can be run by console text, as a client's typed commands are, through
`BOT:RunCommand (me, text)`. `commands.Parse` splits the line as *Source*'s `CCommand` does, at
semicolons and line ends outside double quotes. `ClientCommand` then passes each command through
four handlers in order: the class's `OnCommand`; a held key; a player's own command (`say`,
`say_team`, `kill`, `use <weapon>`, `impulse <n>`); and last Lua's console commands through
`concommand.Run`. The engine's `nb_command` reaches the same path through the root action.

`+name` and `-name` are the reason this layer exists at all. *Source*'s key commands are a
**latched** interface: `+attack` holds a key until `-attack`, whoever types it and across many
ticks. Making a bot player hold a key by the same text a human uses means a mod written for
players works on bot players. `Hold (mask, name)` is a pure function from a mask of held keys to a new one, for
the buttons named in `BUTTONS`, and returns `nil` for anything else so the command falls
through to the next handler. The mask lives in `state.input.held`, is OR-ed into every command
(including one given by `SetVInputCmd`), and is reset with each life.

```lua
local Commands = nextbot2.player.commands

local held = Commands.Hold (0, "+attack")  -- 1
held = Commands.Hold (held, "+duck")       -- 5
held = Commands.Hold (held, "-attack")     -- 4
print (held, Commands.Hold (held, "+bogus")) --> 4 nil
```

`impulse` is the exception: it is one-shot, consumed by the next command.

## How the engine's asks become a command

Two kinds of thing happen in a tick, and they run at different cadences:

- **The engine asks, at its own pace, in the middle of its own updates.** A `PathFollower` calls
  `Approach` and `FaceTowards` on the bot player's locomotion; an action calls `AimHeadTowards` on its
  body; a query asks `GetRunSpeed` or `IsOnGround`. These may arrive any number of times in a
  tick and from different callers.
- **The game wants exactly one command per tick**, at `StartCommand`.

The controller's components bridge them (`lua/nextbot2/player/components.lua`). A bot player's
`ILocomotion`, `IBody` and `IVision` are each given a Lua table through
`engine.OverrideComponent`. The binary keeps the engine's own component object in place, copies
its vtable, and takes only the slots the table defines. Every other slot stays the component's.
A method is called `(component, ply, ...)`. Each component is the controller's own, a table
whose `inputController` field is the controller and which reads through to the class's table
(`GetComponentClass`), so a class extends `nextbot2.player.Locomotion`, `Body` or `Vision` and
overrides what it needs.

What a method does is the design:

- **Intent methods record, and answer true.** `Approach` writes `state.loco.goal`; `FaceTowards`
  writes `state.body.face`; `Jump` sets `state.loco.jump`; `AimHeadTowards` records an aim with
  its priority and an expiry, taken unless a higher priority one still holds; `SetDesiredPosture`
  records a posture. Answering `true` tells the engine the call was fully handled.
- **Question methods answer from the profile and the player.** `GetStepHeight`, `GetHullWidth`,
  `GetMaxVisionRange` and the like read the controller's profile tables
  (`LocomotionDefaults`, `BodyDefaults`, `VisionDefaults`), so a class sets numbers and not
  functions. `IsOnGround` and `GetSpeed` ask the player.
- **Answering `nil` hands the call back to the engine's own component.** So does a method that
  raises: the error is printed through `ErrorNoHalt` with a traceback, and the engine gets its
  component's answer. A panic in the Rust side of a hook is caught by `guard` for the same effect.

Then `ComposeVInputCmd` drains the **mailbox** (the intent those methods recorded in `state`) once,
at `StartCommand`. It aims the move at `loco.goal` (clearing it on arrival). It takes where the
eyes should go from `GetLookTarget` (an unexpired aim wins, else a one-tick `face`, else the way
it is going) and moves them there as the native path does: an aim pans by the hand of
`VInputsPan`, any other turn goes at 720 degrees a second, and the turn becomes a mouse's counts
(see [Aiming](#aiming-vision-and-looks-with-the-mouse-under-them)). It steers with `Steer` at the
bot player's pace, presses jump if one was asked, and ducks while the posture is crouch.

`StartCommand` then takes the command `SetVInputCmd` gave (once) or the composed one, ORs in the
held keys and impulse, gives `OnVInputCmd` the last word, presses jump while a ladder is being let
go of, and `Apply`s it.

So the shape is: *engine → component method → intent in `state` → one composed value → one
write*. The mailbox exists because intent changes at the engine's cadence and keys must be made
at the game's. Making keys inside the component methods would write a command several times a
tick, from callers who do not know about each other, and a later `Approach` could undo an
earlier `Jump`.

The next section covers a second path, on which the engine makes the keys.

## The native path: VInputs

Composing a command in Lua every tick for every bot player costs Lua time on a path that is mostly the
same arithmetic. `BOT:UpdateMove` therefore does not compose when it can avoid it:

1. A behaviour asks `FollowPath`, `ChasePath` or `PrecisePath` once. The move is kept.
2. Each tick `UpdateMove` searches the path (`ComputePath`, under a shared budget) the first
   time, then calls `DispatchVInputs` with `{ now, interval, speed, pan, path }`.
3. From then on the **engine makes the keys**. On each of the bot player's `Upkeep` ticks, in
   `native/src/nb_intention/main_nextbotplayer.rs`, a bot player with dispatched VInputs runs
   `vinputs_bind::upkeep`. That runs the engine's own `PathFollower` on the path (whose `Approach`
   and `FaceTowards` land in a *Rust* locomotion, `PlayerLocomotion`, not in Lua's table). It
   reads the player's place, eyes, velocity and ground, and the enemy from the vision, and makes a
   `VInputCmd` from them in `vinputs.rs` (eyes panned by a spring-and-damper hand, turn rate
   capped at 720 degrees a second, the turn as mouse counts, stuck detection, ladders). Last, it
   sets the eyes and presses keys through the bot player's `INextBotPlayerInput`: `SetButtonScale`
   for the moves and `Press…Button` or `Release…Button` for the rest.
4. `PathOutcome` tells Lua how the path ended (`arrived`, `failed`, `stuck`), and `UpdateMove`
   settles the move and stops dispatching. A path the bot player is stuck on for 3 seconds is given up.

While VInputs are dispatched, `BOT:StartCommand` **writes no keys**, so the native keys stand. It
writes only the mouse counts the VInputs made, and only for a class that sets `BOT.WriteVInputMouse`.

Everything in the previous section is dormant until the dispatch ends: a `SetVInputCmd` waits,
`OnVInputCmd` is not called, held `+` keys are not applied, and `FaceTowards` waits. The base class
says so in each of those methods' comments. `nextbot_walker` goes further: while it walks, it does
not even call the base's composer, so no Lua runs in its tick.

Why two paths:

- The engine's `PathFollower` is the better walker: ledges, vaults, laid sprint jumps, and
  ladders the follower itself never asks the bot player to climb (the VInputs climb them). It speaks only
  to `ILocomotion`. Giving it a native locomotion is cheaper and more exact than reproducing it
  in Lua.
- A class that wants a fully hand-built command (a test, a scripted bot player, a class that
  dispatches nothing) keeps the Lua path, with `SetVInputCmd` or `OnVInputCmd`.

The seam between them is the ladder. A dispatch that ends with the bot player held on a ladder it used
none of leaves the game holding it there until the jump key clears it. The native side presses
jump (`vinputs_bind::let_go`) while no dispatch runs; where a Lua command is written instead,
`Engine.LettingGoOfLadder` says so and `StartCommand` presses jump over what `OnVInputCmd` returned.

## Aiming: vision and looks, with the mouse under them

A bot player's author aims it by saying what it sees and what it should look at. The binary turns
that into mouse movement, the way a player's hand does for where the player wants to look. Moving
the mouse by hand is possible, and it is the lowest tool on offer.

- Vision: on the native path, the enemy its vision recognizes and has in sight is what its hand
  pans onto: `upkeep` reads the vision's estimate of the enemy's place and motion, raises the point
  by the commands' `aimLift`, and pans toward it, following its sweep across the view by
  `VInputsPan`'s `pursuit`. To change where a bot player aims in a fight, change what its vision
  recognizes and which enemy it takes ([`nextbot2.vision`](../nextbot2/vision.md)), and how its
  hand moves (`BOT.VInputsPan`: `frequency`, `damping`, `pursuit`).
- Looks: a point to face comes in the dispatch's commands as `look`, and `lookPriority` holds
  it over the enemy's aim, as a bot player using a door must. On the Lua path the same comes from
  `GetLookTarget`: what its body aims at, else what `FaceTowards` turned it to.
- The mouse: every turn of the eyes, on either path, is reckoned as a player's mouse would make
  it: counts across (`mousedx`, positive turning right) and up and down (`mousedy`, positive
  looking down), at 0.022 degrees a count times a sensitivity. With `VInputsPan.sensitivity` set,
  the eyes move a whole count at a time, as a player's do. Without it they move as the hand says
  and the counts follow, the fraction carried to the next tick. Lua reckons this with
  `VInputCmd.Mouse`, and the binary with the same arithmetic in `vinputs.rs`.

Each tick's result is a **VInputCmd**, the engine's `CUserCmd` in shape: its view angles, its
moves, its `IN_` buttons and its mouse counts. Lua's [`VInputCmd`](../nextbot2/vinputcmd.md)
holds one as a value, and [`nextbot2.engine.VInputCmd`](../nextbot2/engine.md#nextbot2enginevinputcmd-ply)
gives the one the binary made last.

Who reads the mouse decides whether the counts matter. The eyes turn without them, since the
view angles set the eyes. They are for code that reads a player's mouse from the command. The Lua
path always writes them (`vinputcmd.Apply`). The native path writes them only for a class that sets
`BOT.WriteVInputMouse`, because that costs a call from Lua each tick, which the native path
otherwise avoids. *Inference, unchecked:* *GMod*'s physics gun rotates a held prop by the mouse,
and some servers' anti-cheats compare the mouse with the turn; those are the readers this is for.

To move the mouse by hand, give `SetVInputCmd` or `OnVInputCmd` a command with `mousedx` and
`mousedy`. These move no eyes, which `pitch` and `yaw` set; they only change what a reader of the
mouse sees.

Limits:

- None of this has been run on a server. [VERIFY: the counts written by `WriteVInputMouse` on a
  live server, and whether `StartCommand` runs before or after the bot player's `Upkeep` in a tick.]
  The counts are drained each time they are read, so they are never written twice; read after
  `Upkeep`, they reach the engine one tick late.
- A sensitivity of 3 is assumed when none is given. It is a choice, not a reading of any player's
  convar.
- On the Lua path the hand pans toward where the target is, with no lead on its motion: the Lua
  path has no estimate of the target's velocity, which the native path takes from the vision.

## Realm and thread boundaries

- Realm: server only, as above. `nextbot2.engine` is the binary's table and exists only where
  it bound; otherwise it is `{ refused = "..." }` and no bot player is made.
- One thread: the binding's own comments say each function runs on "Lua's one thread" or "the
  game's thread", and the two are the same thread. Hooks into the engine's vtables (`Upkeep`, each
  overridden component slot) are called by the engine on that thread, and call Lua on it
  through a protected `pcall` with the engine-side state not borrowed across the call
  (`override_bind.rs` clones the implementation out first, so a method may re-enter the
  binding). There is no cross-thread queue in this path to reason about, and none to rely on.
- Re-entry: a Lua component method can run in the middle of the engine's update, including
  inside `PathFollower`'s call into locomotion. Lua can then call back into the binding
  (`DispatchVInputs`, `StopDispatchingVInputs`). The native `upkeep` is written for that: it
  releases its borrows of the bot player's state around the follower's run, "its events may run Lua,
  which may send commands".
- Order inside a tick: the native keys are pressed in the bot player's `Upkeep`; the Lua command is
  written in *GMod*'s `StartCommand` hook, which is later in the same tick because `Apply` clears
  the buttons first and the code relies on it to replace what the native input pressed. How the
  two are placed against `PhysicsSimulate` is an inference in [`docs/gmod-player-bot.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/gmod-player-bot.md) (from
  code shape) and is not shown by anything I ran. Between bot players, the `Think` hook visits
  controllers in `pairs` order over a weak-keyed table, which is not defined.

## The native binding and its platform constraints

The binary patches no engine code. For a bot player it changes one vtable pointer on the
intention (a copy that owns the engine's `Behavior`), and one on each component Lua overrides
(a copy of the vtable with the defined slots replaced, restored at unload). Everything else is
reading and calling through offsets the binary has to find in the running game.

Constraints, each from the code:

- **x86-64, two engines, bound only on its own.** `native/build.rs` knows `win64` (MSVC's
  `server.dll`) and `linux64` (GCC's `server.so`). The binding is built only when the target is
  the engine's own; elsewhere the binary publishes a refusal and no bot player is made.
- **Layouts differ, so they are data.** `native/layout.toml` holds each constant per engine. The
  input subobject sits at `+0x3348` on win64 and `+0x33A0` on linux64. Component slots are
  numbered MSVC's way; `Slot::place` shifts to GCC's, one later, because `ILocomotion` has no
  overloads there. The calling shape differs: MSVC's input slot is the function taking the
  input, GCC's is a thunk (`sub rdi, OFFSET; jmp`) to a function taking the whole player.
  `input.rs` reads the code bytes of each slot at bind to confirm it is what it expects.
- **The binary checks itself and refuses.** At bind it holds the engine to what it needs: the
  vtable of the input at its offset with 25 slots, a component's slot count in the running
  binary, the ILocomotion order. When something does not match, a `*Refused` field says why
  (`OverrideComponentRefused`, `DispatchVInputsPathRefused`, `HullClearanceRefused`), and
  `nextbot2.player.Refused` reports it rather than building on a guess. A game update that
  moves an offset therefore costs bot players, not a crash. That is the intent; see the limits below
  for what has been checked.
- **Reading, not owning, the engine's objects.** Offsets for eyes, velocity, ground, move type
  and the like are read through the layout. The code marks each `unsafe` with the invariant it
  relies on (a live bot player, on the game's thread).

## Costs and limits

- **Two producers of keys, and the Lua one goes quiet during the native one.** A mode that mixes
  them (hold `+attack` while a path is followed; give a `SetVInputCmd` mid-walk) finds the Lua
  half does nothing until the dispatch ends. The code comments say so, and so does
  `BOT:SetVInputCmd`'s doc, but it is easy to write by accident. A class that wants to
  press keys mid-walk has to end the walk (`StopMoving`) first.
- **Lua's locomotion and body tables do not survive a dispatch.** Read from the source, not run:
  `engine.DispatchVInputs` puts native `PlayerLocomotion` and `PlayerPosture` implementations on
  the bot player's locomotion and body, which releases the Lua tables `SetupComponents` installed, and
  `engine.StopDispatchingVInputs` gives the bot player its plain components back ("its locomotion is
  plain again"), not the tables. Nothing in `lua/` calls `OverrideComponent` again after
  `Initialize`. So after a bot player's first kept move has settled, the asks the engine makes of its
  locomotion and body no longer reach `state.loco` and `state.body`, and only the vision table
  is still there. A class that composes commands from engine asks and also uses kept moves should
  not count on the first half after the second. [VERIFY: that this is so on a live server, and
  whether it is meant; `state.components` in Lua still lists the released tables.]
- **The mailbox is lossy by design.** Only the last `Approach` goal and the last `FaceTowards`
  point survive to the command; aims arbitrate by priority and expiry. That is what makes one
  command out of many asks, and it means no per-ask history.
- **A failing component method is silent to the engine.** The error is printed, but the engine
  gets its component's plain answer (the plain `ILocomotion` moves nothing; `GetRunSpeed` is 0),
  so a typo shows as a bot player that stands still.
- **Cost is not measured here.** [`docs/gmod-player-bot.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/gmod-player-bot.md) lists "Cost" as open: a native
  `PlayerLocomotion` moves path following from Lua keys to Rust, and "should be measured
  against today's `player_body.lua` path before the Lua one is retired". That measurement is
  not in the tree. Per tick the Lua path calls a Lua function per engine ask and one Lua
  `StartCommand` per bot player; the native path runs no Lua in the walk. The claim that native is
  cheaper is an inference.
- **`player_body` is still loaded.** `nextbot2.body.player_body`, the older key path, is still read
  by `base_nextbot_player` (for `ARRIVE`) and by `base_nextsoldier`. The design notes list its
  retirement as open; I did not check whether `body/player_body.lua`'s key path is still used by
  anything else.
- ***GMod*'s own NextBot players are not driven.** A player from `player.CreateNextBot` is told apart
  by `engine.IsNextBotPlayer` and listed by `player.GetNextBots (true)`, but the engine runs no
  actions on it.

### What has been checked live

`../status.md` is the record. This section restates what it says on this subject and adds
nothing to it.

- Checked on a running server: bot players need the binary, and none is made without it. On
  **linux64**, on **one build of the server (27328237)**, a bot player's components have
  answered the engine from Lua and its keys have been pressed, and bot players walked an 8v8 war
  on `ctf_2fort` and the scripted moves of `gm_construct` (ladders, hops, vaults, sprint jumps).
  On **Windows**, an adopted root has run on srcds under *Wine*.
- Not checked live: everything else on this page. The status page says the offsets the binding
  reads came from one build (27328237) and the smoke run used that build alone. The design
  notes name other builds for the win64 reads (`docs/gmod-player-bot.md`: Steam build 25375525,
  file version 2026.09.16; `native/src/nb_player/input.rs`: a `server.dll` of 2026.04.29), and on
  that side the status page claims only an adopted root under *Wine*. A game update is unchecked
  until someone runs the smoke again. [VERIFY: which build each win64 constant in
  `native/layout.toml` was read from.]
- `.workbench/bin/srcds_smoke` has no script that exercises `SetVInputCmd`, `ComposeVInputCmd` or
  `OnVInputCmd`. The status page does not say whether the Lua-composed command has run live.
  [VERIFY: whether `ComposeVInputCmd` and `vinputcmd.Apply` have been run on a live server, and on
  which build; the page above describes them from the source and from `reference_check`'s
  compile of the examples only.]

## Where to go next

- The class surface a controller has: [`base_nextbot_player`](../nextbot2/base-nextbot-player.md),
  and its [user command](../nextbot2/base-nextbot-player.md#the-user-command) and
  [moves](../nextbot2/base-nextbot-player.md#moves) sections.
- The registry and hooks: [`nextbot2.player`](../nextbot2/player.md), and its
  [components](../nextbot2/player.md#components).
- The value and the `+`/`-` commands: [`VInputCmd`](../nextbot2/vinputcmd.md).
- The binary's side: [`nextbot2.engine`, bot players](../nextbot2/engine.md#bot-players).
- A class that dispatches and composes nothing: [`nextbot_walker`](../nextbot2/nextbot-walker.md).
