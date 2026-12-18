# NextSoldier architecture

**Design history.** This document records how NextSoldier was designed and
built, and why. It is not kept level with the code: sections were revised as
the work went on, and a sentence here describes the code on the day it was
written. The API as it stands is the reference
([moonexpr.github.io/nextsoldier](https://moonexpr.github.io/nextsoldier/),
`docs/reference/`), which a check holds to the source.

This document describes the code as of commit `54282ac`: how NextSoldier sits
on Source's NextBot, how its memory is laid out, where Rust and Lua and C++
meet, and what runs on which thread. Then it compares it with GMod's own
NextBot, the Source SDK 2013 `CTFBot`, and Left 4 Dead 2's bots, and with
community work on NextBot. What runs every tick, what it costs, and what has
been done about it is [PERFORMANCE.md](PERFORMANCE.md).

**Citations.** Links into this repository point at files and lines. The
other sources are pinned:

- **[SDK]**: `ValveSoftware/source-sdk-2013` at
  [`e1f1fd4`](https://github.com/ValveSoftware/source-sdk-2013/tree/e1f1fd42271805072f052051c26c21caa2c87b04),
  under `src/game/server/`.
- **[JM]**: `moonexpr/jaycemod` (the host monorepo) at
  [`e68ff5f`](https://github.com/moonexpr/jaycemod/tree/e68ff5fd8128463b0f61543972d2b1dd021bb76e),
  for its design notes and measurements.
- **[Wiki]**: the Garry's Mod wiki, `wiki.facepunch.com/gmod/`.
- **[Booth]**: Michael Booth (Valve), *The AI Systems of Left 4 Dead*,
  GDC 2009 ([PDF on Valve's CDN](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf)),
  cited by slide (`pN` is PDF page N). It describes L4D, whose AI L4D2
  carries on. L4D2's server source is not public, so anything beyond the
  talk comes from Valve's tracker and community reconstructions, and says so.

Statements marked *inference* are my reading of the code and were not
measured or run. Foundation's crate (`foundation::lua`, `foundation::userdata`)
was not available when this was written, so what it does is described only
from the calls made here.

---

## 1. The shape

![GMod's server.dll calls into NextSoldier: the manager's Upkeep and Update reach Rust; a CLuaNextBot's CLuaBehaviour and our LuaActions reach Lua; a bot player's swapped intention runs the main and NextLegs trees](img/architecture-shape.svg)

NextSoldier has two kinds of soldier:

- **An NPC** (`base_nextbot2`, a `CLuaNextBot`; `base_nextsoldier`, the
  soldier, is a class on it). Its intention holds two Behaviors, as L4D2's
  survivors' does (§5.2). The primary's root is the entity's own behaviour:
  as the bot initializes, an `Action` of ours, the one `ENT.Behavior` names
  in `action_registry`, replaces GMod's `CLuaBehaviour` (`engine.SetupNextBot2`,
  [engine.rs L996-L1049](../native/src/engine/binding.rs#L996-L1049)). It keeps
  `CLuaBehaviour`'s handlers, so the `NEXTBOT` hooks (`OnInjured`,
  `OnKilled`, `OnContact`, ...) fire as on any GMod NextBot; everything else
  is the action's: its update (a NextBot's pace in `NextBot2`, the soldier's
  intention in `NextSoldier`) and the class's first behaviour, which it
  contains ([root.rs L1-L13](../native/src/nb_intention/root.rs#L1-L13);
  [sv_main.lua](../lua/entities/base_nextbot2/behavior/sv_main.lua#L1-L46)). No
  `BehaveStart` or `BehaveUpdate` runs. `CLuaNextBot::Spawn` resets the
  intention before it calls Lua's `Initialize`, so the root holds for the
  bot's life (read from `server.dll`: slot 22 calls the base `Spawn`, whose
  `INextBot::Reset` is `[rcx+0x2240]`'s slot 42, before `"Initialize"`). The
  legs, the second Behavior (`engine.InsertGroup`, which a bot calls to equip them), give the
  intention a copy of its vtable whose `NextContainedResponder` answers them
  after the primary and whose `Update` runs GMod's own and then them: the
  engine's events reach both, its queries ask the primary first, and nothing
  in Lua updates them ([main_nextbot.rs](../native/src/nb_intention/main_nextbot.rs#L1-L83);
  [engine.rs L1276-L1313](../native/src/engine/binding.rs#L1276-L1313)). A NextBot
  that adopts none keeps `CLuaBehaviour`, and the binding links our actions
  under it ([engine.rs L914-L970](../native/src/engine/binding.rs#L914-L970)). The
  entity's Lua hooks keep running alongside: `Think` handles locomotion and
  attention, `BodyUpdate` ticks the body
  ([base_nextbot2 init.lua L238-L255](../lua/entities/base_nextbot2/init.lua#L238-L255);
  [base_nextsoldier init.lua L61-L80](../lua/entities/base_nextsoldier/init.lua#L61-L80)).
- **A bot player** (`player.CreateNextSoldier`, a
  `NextBotPlayer<CGMOD_Player>`). Its plain `IIntention` gets a copied vtable.
  The copy owns an engine `Behavior` (the main tree), optionally a second one
  (NextLegs), and a head that turns in Rust
  ([main_nextsoldier.rs L1-L25](../native/src/nb_intention/main_nextbotplayer.rs#L1-L25)).
- **A CLuaNextBotPlayer** (`nextbot2.player`): that bot player run by a Lua
  class, as a `CLuaNextBot` is by its `ENT`. It is to
  `NextBotPlayer<CGMOD_Player>` what `CTFBot` is to `NextBotPlayer<CTFPlayer>`.
  It appears in the game as a regular player, and it is to replace the bot
  players the modes make and drive by hand. §1.1 says how far that has got.

The binary patches no engine code. It changes one child link on a NextBot,
one vtable pointer on a player's intention, one vtable pointer on each
component of a bot player that Lua overrides, and, on linux64 alone, one slot of
one shared vtable: the `operator()` of the IPathCost GMod's `Path:Compute`
builds (below, `path_compute::read`)
([engine.rs L1-L9](../native/src/engine/binding.rs#L1-L9);
[JM nextsoldier-engine-behaviors.md L31-L38](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L31-L38)).

### 1.1 Adopting the CLuaNextBotPlayer

[gmod-player-bot.md](gmod-player-bot.md) asks whether NextSoldier can build a
consumer of GMod's bot player to match TF2's `CTFBot`, and lays out the work.
This section says how far that work has got, as of the merge of the
CLuaNextBotPlayer into `main`. Until now, each mode that wanted bot players
made them itself: with `player.CreateNextSoldier` where the binary is bound,
else with `player.CreateNextBot`. It then drove each one through its own
`StartCommand`, `PlayerSpawn` and `PlayerDeath` hooks, which turn
`player_body`'s output into keys. The CLuaNextBotPlayer is to replace that
with one mechanism: a class registered with `nextbot2.player`, made by
`nextbot2.player.Create`, whose user command the class builds.

**What is in place.**

| Part | What it does | Where |
|---|---|---|
| Classes | `Register(name, class)`, `IsRegistered(name)` (what a class's file asks as it loads, to find what its last load left on the class), `Get(name)`: a class reads through to its `Base`, profile tables included. `Attach` copies the class into the player's entity table, where a player's own reads find it, then runs `Initialize` | [player.lua L50-L116](../lua/nextbot2/player.lua#L50-L116) |
| Making one | `Create(class, botName)` asks the installed services' `CreateBot`: `player.CreateNextSoldier` where the binary is bound, else `player.CreateNextBot`, as the modes did | [player.lua L121-L127](../lua/nextbot2/player.lua#L121-L127), [sh_init.lua L100-L110](../lua/nextsoldier/sh_init.lua#L100-L110) |
| A regular player | Its team, spawns, health, model, loadout and death stay the gamemode's. The module's hooks only tell the class (`OnSpawn`, `OnInjured`, `OnKilled`, `OnRemove`) and return nothing, so the gamemode's own run as for any player | [player.lua L136-L181](../lua/nextbot2/player.lua#L136-L181) |
| `base_nextbot2`'s interface | As `base_nextbot2` now has it: its behaviour is the action `BOT.Behavior` names in `action_registry` (`NextBotPlayer`, which sets its pace each update and contains `GetInitialAction`, or a class's deriving from it), the responder its class equips (`BOT:GetResponder`, none by default), a battery (`BatteryDefaults`, `IsExhausted`, `SpendBattery`, `RewardBattery`: exhausted, it walks and would rather retreat), the profile, its life, `Think`/`BodyUpdate`, `DebugStack`. Bound, its behaviour is the main tree's top; unbound, `Think` starts and updates it (`UpdateUnbound`), and `state.unbound` says why | [base_nextbot_player.lua](../lua/nextbots/base_nextbot_player.lua) |
| Console commands | `RunCommand(text)`: the class's `OnCommand`, then `+`/`-` keys held, a player's own (`say`, `say_team`, `kill`, `use`, `impulse`), then `concommand.Run`. `nb_command` reaches it through its root | [base_nextbot_player.lua](../lua/nextbots/base_nextbot_player.lua), [commands.lua](../lua/nextbot2/player/commands.lua) |
| User commands | `SetVInputCmd(fields)` parses a `vinputcmd` (refused whole when any field is not one) for the next tick. Otherwise `ComposeVInputCmd` builds one from what its components were asked, at its root's pace. Held keys are added and `OnVInputCmd` has the last word, but for the jump a dispatch's end on a ladder presses. While a kept move's VInputs are dispatched, no command is made, and one given waits for the dispatch to end | [base_nextbot_player.lua](../lua/nextbots/base_nextbot_player.lua), [vinputcmd.lua](../lua/nextbot2/player/vinputcmd.lua) |
| Overridden components | `engine.OverrideComponent(ply, kind, table)` gives the bot player's `ILocomotion`, `IBody` or `IVision` a copy of its vtable. The component is written to a pure trait (`component::{Locomotion, Body, Vision}`, a typed method per slot, made from the same table as `component_slots::SLOTS`); the Lua table is one implementation of it (`LuaComponent`, answering every slot by name), and NextBot2's `PlayerLocomotion` in Rust another. Each slot the implementation answers gets a hook that turns the engine's arguments into a `Call` and dispatches it, under `hook::guard`; `None` (nil from Lua), a Lua error or a panic leaves the call to the component's own slot. The default components (`nextbot2.player.Locomotion`, `Body`, `Vision`) keep what the engine asks on the input controller's `state.{loco, body, vision}`, which `ComposeVInputCmd` reads. `actor.body` and `actor.vision` call through the same vtables, so they reach an overriding table too | [component.rs L172-L283](../native/src/nb_player/component.rs#L172-L283), [component_slots.rs L169-L197](../native/src/nb_player/component_slots.rs#L169-L197), [override_bind.rs L35-L379, L686-L755](../native/src/nb_player/override_bind.rs#L35-L379), [components.lua](../lua/nextbot2/player/components.lua) |
| A path the engine follows | `engine.DispatchVInputs`' `commands.path` has the engine's `PathFollower::Update` run on a bot player each tick before its keys are made, the path kept in Lua's registry while it is followed. Its `ILocomotion` is NextBot2's `PlayerLocomotion`, answered in Rust: `Approach` and `FaceTowards` become its VInputs' target and look, `GetGroundNormal` answers up, and its step, jump and drop are the bot's measures (`engine.SetBodyMeasures`). `engine.VInputsReport(ply)` counts the follower's updates and, for VInputs dispatched with `audit`, the slots called, and `engine.PathOutcome(ply)` says how the path ended | [follow.rs](../native/src/nb_player/follow.rs), [follow_bind.rs](../native/src/nb_player/follow_bind.rs), [locomotion.rs](../native/src/nb_player/locomotion.rs), [path_follow.rs](../native/src/nb_locomotion/path_follow.rs) |

**What is verified, and what is not.** `IBody`'s and `IVision`'s overridable slots
are the SDK's as MSVC lays them out. A test holds them to `layout.rs`'s, which
`actor.rs` reads from the binary: `AimHeadTowards` (the entity overload at 49,
the vector one at 50), the head, activity, hull and mask slots, and vision's
range, field of view and line-of-sight slots. `IsIgnored` and
`IsVisibleEntityNoticed` are the two slots between `IsAbleToSee` and
`IsInFieldOfView`. `bind` also holds each class to its slot count.

`ILocomotion` answers as the other two do. The binary's has 103 slots under
MSVC and the SDK's 102: GMod adds one virtual, after `ShouldCollideWith`.
`layout::LOCOMOTION_METHODS` names every slot in order, and a test holds the
names to what each recognisable slot's code does, in MSVC's code and in GCC's
(`root.rs`). `ILocomotion` has no overloaded virtual, so linux64's order is
the same, one later. `engine.OverrideComponentRefused[kind]` still says why a kind has
no override when its class is not as read
([component_slots.rs](../native/src/nb_player/component_slots.rs),
[override_bind.rs](../native/src/nb_player/override_bind.rs)). A bot
player's locomotion is NextBot2's `PlayerLocomotion`, in Rust, and the
engine's own `PathFollower` walks it: `engine.DispatchVInputs`' `commands.path`
runs the follower on the bot each tick, and `engine.PathOutcome` says how the
path ended (the table above; [vinputs.rs](../native/src/nb_player/vinputs.rs),
[follow.rs](../native/src/nb_player/follow.rs)). Nothing of the walk runs in
Lua.

`Get{Locomotion,Body,Vision}Interface` are `layout.rs`'s `GET_BODY` and
`GET_VISION`; locomotion's, the slot before them, is inferred.
CLuaNextBotPlayers have run on live servers: on linux64 they have fought an
8v8 war (the README's Status). The Lua is also tested over fakes
([JM tests/nextsoldier_player_test.lua](https://github.com/moonexpr/jaycemod/blob/main/tests/nextsoldier_player_test.lua)).

**What still drives bot players by hand.**

| Consumer | How it makes and drives them | What adopting it takes |
|---|---|---|
| The AI war's bots ([sandcastle `features/aiwar/sv_bots.lua` L155-L176, L520-L578](https://github.com/moonexpr/sandcastle/blob/dbd4664ac111ada864fc1dc7500f1e200c6e34dc/gamemodes/wetsands/gamemode/features/aiwar/sv_bots.lua#L155-L176); its soldier port, then `sv_bot_soldier.lua`; since moved into the bot's class, `entities/nextbots/player_beachbot/sv_port.lua`, which makes its own enlistment, and whose generic half is now this addon's `player_nextsoldier`, the class it derives from) | `player.CreateNextSoldier or player.CreateNextBot`, `group_identity.Give`, a paced engine tree (`EngineBehaviorFor(..., true)`), keys pressed by `Controller:Drive` from its own `StartCommand` | A class whose `InitialAction` (or `Behavior`) is the war's tree, whose `Legs` are `group_identity`'s, whose `OnVInputCmd` or `ComposeVInputCmd` is `Drive`, and whose `OnSpawn`/`OnKilled`/`OnInjured` take over its `PlayerSpawn`/`PlayerDeath`/`PlayerHurt` hooks. `bot_mimic` has to keep bypassing it |
| The ctfbot soldiers ([sandcastle `sv_next_soldiers.lua` L261-L287, L304-L319](https://github.com/moonexpr/sandcastle/blob/dbd4664ac111ada864fc1dc7500f1e200c6e34dc/gamemodes/wetsands/gamemode/sv_next_soldiers.lua#L261-L287)) | `player.CreateNextSoldier`, `engine.Insert` of `CTFBot.InitialAction`, `engine.SetupLook` for the head, keys from `Soldier:Drive`, the wrench given on `PlayerSpawn` | A class whose `InitialAction` is the ctfbot tree, whose user command is `Drive`'s, and whose `OnSpawn` gives the wrench |
| Dev tools (jaycemod's probes `nextsoldier_engine_check` and `nextsoldier_components_check` (`dev.probe`); `sandcastle_dev`'s easylua) | Call `player.CreateNextSoldier` directly to probe the engine | Can stay as they are: they check the engine below the class |

Three constraints apply to every consumer that adopts it:
- **Its tree goes in under the class's root.** The root is the main tree's
  top, and a second `engine.Insert` on a NextSoldier is refused ("the bot
  already runs an action"). So the consumer's tree is its `GetInitialAction`, or
  a root of its own deriving from `NextBotPlayer` and named in `Behavior`.
- **One driver for the head.** `engine.SetupLook` turns the head in `Upkeep`, while
  `ComposeVInputCmd` sets the view angles from the body component's aim. A class
  that keeps `engine.SetupLook` must leave the angles out of its user command.
- **No binary, no bot player.** `nextbot2.player.Create` answers nil and why
  (`Refused`: the engine not bound, driving no bot player, or following no path)
  and `Attach` refuses: nothing of a bot player runs from Lua alone. A mode that
  wants plain bots makes them itself, outside this library.

**Where the host monorepo stands.** jaycemod's `addons/nextsoldier` pins
`97f94c6`. Its harness does not yet put `lua/includes/modules/` on the path,
so it cannot load a NextSoldier whose `sh_init.lua` requires `action_registry`;
the CLuaNextBotPlayer's tests pass with that path given (`LUA_PATH`). Many of
its other NextSoldier tests still name modules `main` has retired.

### 1.2 base_nextbot2 as built

This section is the inventory of `base_nextbot2`, the NPC base, as of commit
`88d23f6`; the rest of the document cites it by line, and those links were
re-read against that commit. It is GMod's `base_nextbot` remade on this
technology, organised as TF2's `NextBot` is: the bot, and its locomotion,
body, vision and intention as components, each one table under `self.state`
([shared.lua L1-L30](../lua/entities/base_nextbot2/shared.lua#L1-L30)). No
coroutine runs, so there is no `RunBehaviour` or `MoveToPos`. It **requires
the binary**: without `nextbot2.engine.SetupNextBot2` a spawned bot names what is
missing and is removed on the next tick
([init.lua L61-L82](../lua/entities/base_nextbot2/init.lua#L61-L82)).

**Files.** The server's `init.lua` is the composition root; each component's
state and update are its own file's.

| File | Component | What it holds |
|---|---|---|
| [shared.lua](../lua/entities/base_nextbot2/shared.lua) | profile, net, cache | The four profile tables and their per-bot copies; the networked look fields; the model cache |
| [sh_helpers.lua](../lua/entities/base_nextbot2/sh_helpers.lua) | helpers, both realms | `_Hull`, `_Timer`, `_TraceHull`, `_TraceLine`: DrGBase's names for them, kept apart with a leading `_` as the base's own |
| [init.lua](../lua/entities/base_nextbot2/init.lua) | `life`, `battery`, the root | Setup, `Reset`, life and death, the battery, the hooks' defaults, the `Think` and `BodyUpdate` that run the components, the debug view |
| [sv_main.lua](../lua/entities/base_nextbot2/behavior/sv_main.lua) | the root action | `NextBot2`, the `Action` at the top of its engine `Behavior` |
| [sv_locomotion.lua](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua) | `loco` | The path followed and priced, three ways to move, climbs, ladders |
| [sv_jumps.lua](../lua/entities/base_nextbot2/locomotion/sv_jumps.lua) | `loco`'s jumps | Sprint jumps, ledges, gaps, vaults, hops |
| [sv_vision.lua](../lua/entities/base_nextbot2/vision/sv_vision.lua) | `self.vision`, `attention` | What its vision asks of the world and the class, the class's hooks it tells, and its attention |
| [sv_body.lua](../lua/entities/base_nextbot2/body/sv_body.lua) | `self.body` | What its body asks of the bot and the class, its hull from the profile, eyes and acts |
| [cl_init.lua](../lua/entities/base_nextbot2/cl_init.lua) | client | Reads the networked look (`GetLookPoint`), draws the model |

**A class's profile.** Four tables of defaults: `NextBotDefaults`
(`SpawnHealth`, `RagdollOnDeath`), `LocomotionDefaults` (`WalkSpeed` 90,
`RunSpeed` 220, `ClimbLedges`, `ClimbLedgesMaxHeight`, `DeathDropHeight`,
`SprintJumps`), `BodyDefaults` (`Model`, and optionally `BloodColor`,
`CollisionBounds`, `IdleAnimation`, `WalkAnimation`, `RunAnimation`) and
`BatteryDefaults`. A class sets only what it changes in a table of the same
name. `SetupProfile` gives each bot a table of its own that reads through the
class's, and each class's through its base class's, so a class's
`OnProfile` can change one bot's (a model drawn at random, a pace varied)
without touching the class
([shared.lua L38-L112](../lua/entities/base_nextbot2/shared.lua#L38-L112)).
A class with a table of its own lists it in `ProfileTables`.

**Spawn.** `Initialize` reads the profile (`SetupProfile`, `OnProfile`),
sets health, the host's solid mask and `FL_NPC`, takes the engine's
components (`engine.Components`: `self.intention`, and the pass-through
`self.body` and `self.vision` that the next two replace), then builds in this
order: its body (its model and blood, its hull, and `self.body`, the
`CLuaNextBotBody`), the model cache, `life`, `loco` (the engine's locomotion
set once from the profile and the host), `battery`, its vision (`self.vision`,
the `CLuaNextBotVision`) and its attention. A refusal by either component
removes the bot. It then adopts its root (`engine.SetupNextBot2`, from `GetRootAction`, which names
`ENT.Behavior` in `action_registry`). A refusal of it removes the bot too. Legs are not the
base's: a class that wants them equips them after this, with `engine.InsertGroup`
([init.lua L73-L117](../lua/entities/base_nextbot2/init.lua#L73-L117)).

**Its components, and what implements them.** The bot is its components'
mediator. Locomotion (`state.loco`), body (`self.body`) and vision (`self.vision`)
are each an object behind an interface declared once
([components.lua](../lua/nextbot2/components.lua), `INTERFACES`): the methods
the bot asks of it, and nothing else. No component touches another: locomotion
asks the bot whether it `CanSeeEntity` its enemy, the body asks it for the
`GetClimb`, and attention, which is the vision's own (`Attend`, `Unattend`, its
focus told among its events), lives beside it. Only `init.lua` and a component's own
folder (`locomotion/`, `body/`, `vision/`) may touch its object, and only through its
interface. The jumps keep their own state
(`state.jumps`) and reach locomotion through the bot. Behaviour is not an object:
it is the root the bot adopts, or not.

Each component has three kinds of implementation, each a spec
`{ make = function(bot) -> object, needs = { names } }`:

| Kind | Where | What |
|---|---|---|
| native | `Loco.NATIVE`, `Body.NATIVE`, `Vision.NATIVE` | The base's own. The native locomotion needs a body: its paths are priced for a hull that crouches |
| stand-in | [standins.lua](../lua/nextbot2/components/standins.lua) | What `ENT.NextBotFeatures = { vision = false }` builds. It answers every method and does nothing |
| given | `ENT.NextBotOverrideComponents = { vision = { make = ..., needs = {...} } }` | A class's own |

`nextbot2.components.Parts` parses `ENT.NextBotFeatures`, `ENT.NextBotOverrideComponents` and the class's
`NeededComponents()` before anything is built. It refuses the spawn for:
- an unknown name or a malformed spec;
- a component that is both off and given;
- a kept implementation that needs one turned off;
- a class that needs one turned off (`base_nextsoldier` needs all four; the base needs none).

`parts:Make` checks what each implementation makes against its interface as it is
made, so a missing method fails at the spawn, not at its first call.

| Off | Its stand-in | What the engine keeps |
|---|---|---|
| `behavior` | no root adopted, no legs | GMod's `CLuaBehaviour`, which calls `BehaveStart` and `BehaveUpdate`: the class drives the bot there, or from `Think` |
| `locomotion` | `Still`: no update. `Chase`, `Follow`, `Precise`, `PlanFollow` and `Begin` raise an error, and `CanClimb` is false, so ledge climbs are declined | `self.loco`, configured from the profile and paced as before: the bot still falls and turns |
| `body` | `HEADLESS`: plays nothing and never crouches (`SetCrouching` raises an error). The model, blood and hull are still set (`Body.Form`) | GMod's own `IBody`, which calls `BodyUpdate`, where the class animates its model |
| `vision` | `BLIND`: no events and no enemy, sees and recognizes no one, stress 0, and its head turns to nothing | nothing: `engine.Components(self, false)` leaves the stock `IVision` unmade. Only the native vision makes it, as it takes its place |

Two tests hold this, under plain LuaJIT:
- [components_test.lua](../tests/lua/components_test.lua) covers the parse, the
  stand-ins and the conformance check.
- [architecture_test.lua](../tests/lua/architecture_test.lua) checks that the native
  implementations cover their interfaces (read from `nextbot_bind.rs` and
  `locomotion/sv_locomotion.lua`), and that no file of the bot classes reaches another component's object or
  asks it for anything outside its interface.

**Its root and legs.** `NextBot2` is what the intention runs each update:
alive and not climbing, it sets the pace (the class's `GetDesiredSpeed`,
held to the walk while the battery is exhausted, with a sprint above the walk
paid for by the second, and held down for `IMPACT_RECOVERY` (0.45 s) after a
hard landing). It answers `ShouldRetreat` yes while exhausted, asked last so
what the bot runs answers first, and contains the class's `GetInitialAction`
([sv_main.lua L21-L46](../lua/entities/base_nextbot2/behavior/sv_main.lua#L21-L46)).
A class with more to do each update derives from it and names it in
`ENT.Behavior`. `BehaveStart` and `BehaveUpdate` are empty: only
`CLuaBehaviour` calls them, on a bot whose behaviour was refused and is about
to go. `OnRemove` ends root and legs while the entity is whole, since the
engine's own end would come from a destructor, when an `OnEnd` could no
longer use it. `IsAdopted` says whether the root still holds (false once
something reset the intention and put a `CLuaBehaviour` back).

**What runs each tick.** `Think` runs `loco:Update`, tells the class what
its vision found (`DrainVision`) and updates its attention, for a live bot, and
asks to be called again at once (`NextThink(CurTime())`). `BodyUpdate` ticks
`self.body`. The vision looks as the engine updates it, and again when
the class's intention asks (`VisionLook`). The intention, at the engine's NextBot
rate, runs the root and then the legs
([init.lua L238-L255](../lua/entities/base_nextbot2/init.lua#L238-L255)).
What each costs is [PERFORMANCE.md](PERFORMANCE.md)'s.

**Life.** `OnInjured` notes whoever did it, to be noticed at the next look
wherever it stands, and has the head turn to them at once. `OnKilled`
marks it dead, drops its enemy and climb, raises `OnNPCKilled`, then the
class's `OnDeath`, then a ragdoll (`RagdollOnDeath`) or removal once
`Linger` has run; `DeathSequence` plays one sequence as its last
([init.lua L164-L212](../lua/entities/base_nextbot2/init.lua#L164-L212)).

**Battery.** One `nextbot2.behavior.battery` per life, filled from
`BatteryDefaults` (`Capacity` 100, `Recharge` 8 a second, `Empty` 5,
`Recovered` 50). Work draws on it (`SpendBattery`): a sprint a second
(`SprintCost`), a look (`ScanCost`, scaled by `ScanCurve`), a path computed
(`RepathCost`), a climb (`ClimbCost`), a sprint jump
(`SprintJumpCost`). Clever play gives some back (`RewardBattery`): a
climb made with no stress on it (`ManeuverReward`), an ambush
(`AmbushReward`). Exhausted, the bot walks, looks at its slowest and would
rather retreat ([init.lua L145-L162](../lua/entities/base_nextbot2/init.lua#L145-L162);
[batteries.md](batteries.md)).

**Locomotion.**
- *Three ways to move*, each a mode of `nextbot2.locomotion.pursuit` with
  TF2's repath guards: `ChasePath(target)` (a moving target: led, repathed
  often, approached straight on once close and clear), `FollowPath(goal)` (a
  goal that stands) and `PrecisePath(goal)` (a spot to stand on exactly). Each
  answers `"unreachable"`, `"reached"`, `"obstacle"` or `"moving"`
  ([sv_locomotion.lua L296-L381](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L296-L381)).
- *Planning.* `Plan` asks the mode (`Pursuit.Decide`) whether to keep the
  path, retune it for another mode, or compute it afresh. A search is bounded
  in cost and in links (`nextbot2_path_links`, default `Pursuit.SEARCH_LINKS`
  3000), shares a per-tick time budget with every bot (`nextbot2_path_budget_ms`,
  default 2 ms: the rest wait a tick) and, failing, holds its goal for
  `0.005 × distance` seconds, at most 2 s
  ([L247-L289](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L247-L289)).
- *Pricing.* `GetPathCostSpec` is the path's cost as data: the host's hull
  clearance, the mode's strategy, a link rising past its jump or falling past
  its death drop refused, a sprint jump the bot cannot make refused, the
  class's `GetLinkCost` on each link, and the bounds. A class with no
  `GetLinkCost` is priced by the engine's own search with no Lua a link
  (`engine.ComputePath`); otherwise by `GetPathGenerator`, which is the Lua
  twin unless the class sets `NativePathCost` and the binary reads the
  engine's areas directly. The twin stays the default until the native beats
  it ([L486-L533](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L486-L533)).
  A debugger watching a bot gets each search as `OnPathComputed`.
- *A path's traits* (a ladder, a climb or gap, a laid sprint jump) are read
  once per path, not each tick (`Loco:Traits`).
- *Each tick* (`Loco:Update`): a climb under way, else the target it
  approaches straight on or the path its intention followed within
  `FOLLOW_HOLD` (0.5 s), and the visible enemy faced while it walks
  ([L101-L114](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L101-L114)).
- *Stuck.* Reported once as `"obstacle"`, then cleared and the path planned
  again from where it stands, as TF2's `ClearStuckStatus` does: GMod's
  locomotion would stay stuck until told.
- *Climbs* (`Climb`): a parametric motion `at(t)` run over ticks, its
  momentum stopped each step, with the animation it plays; nothing else moves
  the bot and its intention waits until it ends. *Ladders* are climbed this
  way (`ClimbPathLadder`), as GMod's follower never moves up one. `HoldStill`
  stands it for seconds (a taunt); a hard landing, which its locomotion notices itself, slows it
  and tells its class (`OnFallImpact`).

**Jumps** ([sv_jumps.lua](../lua/entities/base_nextbot2/locomotion/sv_jumps.lua)), each
a climb:
- *Sprint jumps* the mesh lays (`nav_gaps`), made from within 48 units of the
  take-off when its run, jump and gravity carry the flight, with the verdict
  per laid link kept across searches; spent, it holds 0.5 s
  and recharges rather than leap short.
- *Ledges and gaps* its path asks for, when the class sets `ClimbLedges` and
  `ShouldClimb` agrees: a jump along `leap`'s arc after checking the way
  up, across and the landing, not tried again for a second after finding no
  way (`CustomClimbing`).
- *Vaults* over what it cannot stand on (a railing), planned by tracing the
  obstacle's top and the floor beyond (`Leap.VaultFits`). A class asks for one with
  `PerformVault (dir | plan)` and for a sprint jump with `PerformSprintJump (point | area)`;
  the rest of both is the locomotion's, in `sv_jumps`' own table.
- *Hops* on a command (`Hop`): a vault if one fits, else a plain hop at
  `HOP_SPEED`, run at its next step (`TakeHop`), with why no vault fitted.

**The seam: `self.vision` and `self.body`.** A class built on `base_nextbot2` (the soldier is
one) talks to a bot's vision and body through two handles on the bot, never through
Lua tables of its own: `self.vision` is its `CLuaNextBotVision` and `self.body` its
`CLuaNextBotBody`, both in Rust (`engine.SetupVision`, `engine.SetupBody`;
[native/src/nextbot/](../native/src/nextbot)). They stand in the place of the engine's own
`IVision` and `IBody`, so the engine's questions of them (`GetFieldOfView`,
`IsLineOfSightClear`, `SetDesiredPosture`, `StartActivity`, `AimHeadTowards`, ...) reach them
too. A bot without the binary, or whose components it refuses, is removed.

| Handle | Methods |
|---|---|
| `self.vision` | `Look()`, `Events()` (`{ kind, entity }`: `OnSight`, `OnLostSight`, `OnContact`, `OnContactLost`), `Enemy()`, `Visible(ent)`, `Recognized(ent, now)`, `Estimate(ent, at)` (position and velocity as `{ x, y, z }`), `Stress(now)`, `Hurt(ent)`, `Hear(ent, pos)`, `Forget(ent)`, `Reset()` |
| `self.body` | `Tick()`, `IsCrouching()`, `SetCrouching(b)`, `Attend(key, pos, priority, seconds)`, `Focus()`, `Forget(key)`, `Reset()` |

The Lua left in `sv_vision.lua` and `sv_body.lua` is what the handles ask of the bot and its
class, and the class's hooks they tell in turn; it holds no look, no memory and no animation
logic:

- *Vision's host.* `NativeWorld` hands Rust the bodies it may look at, once a game tick for every
  bot (`Snapshot`: the players, NPCs and NextBots that are alive and targetable, as a flat array
  of ten numbers each) and says whether looks use the PVS; `NativeOpinion` is the class's say
  (`Disposition`, cached a second in Rust, `IsMoreDangerous`, the urgency of its looks from
  `ShouldWorry`, what a look costs its battery). The traces and the PVS are the engine's own
  (*Native trace and PVS* below). `DrainVision` tells the class's `OnSpotted`, `OnLost`,
  `OnNewEnemy`, `OnEnemyChange` and `OnLastEnemy` what `Events()` says, each tick and after each
  look its intention makes (`VisionLook`).
- *Body's host.* `BodyHost` gives the body the bot's ground, motion and activity, the climb
  under way, the jump acts its model has, the class's `OnBodyAim`, `GetAnimation` and
  `GetDefaultAnimation`, and a model's cache refreshed. The engine's update of the body and the
  entity's `BodyUpdate` both tick it, once a game time.
- *Attention.* What its head looks at is the body's (`Attend`, `Focus`); `sv_vision.lua` keeps
  the class's attention strategy (`interval`, `urgent`, `requests`, `Notice`) and tells the
  clients its focus as networked fields.

What each does in Rust is in the table below. The vision looks every `scan_interval` of its
urgency, from 1 s at ease to 0.2 s (exhausted: always the slowest; each bot's first look is
phased by entity index over eighths of the shortest): the hostile within 15000 units, in a
150° cone or near (200) or noticed (its enemy, whoever hurt it, a noise it heard for two
seconds), by a line from its eyes to their centre or their eyes, skipping the trace for what
its PVS leaves out except what it knows of and on every fifth look (`ENT.CullByPVS`,
`nextbot2_vision_pvs`). It recognizes after 0.1 s, remembers for 30 s and ranks by danger
(the threat its orders keep to, pinned each think from their `ThreatToKeep`, then its
relations' priority, then range). The body hull comes from the profile
(`_Hull`, `CrouchHeight`), crouching at once, and its animation each tick is the climb's,
then the jump in the air (the start for 0.2 s, then the fall, once its feet have left the ground
0.1 s), then its class's, then its own.

| Rust | What it is |
|---|---|
| [nextbot/known.rs](../native/src/nb_vision/known.rs) | What it knows of enemies: recognition after the reaction time, memory, the contact, the alpha-beta-gamma reading of where an enemy goes, and the urgency of a look |
| [nextbot/vision.rs](../native/src/nb_vision/nextbot_vision.rs) | `CLuaNextBotVision`: the look, hearing, being hurt, stress, and the `IVision` slots it answers |
| [nextbot/body.rs](../native/src/nb_body/nextbot_body.rs) | `CLuaNextBotBody`: hull and posture, the choice of animation, what its head is asked to look at, and the `IBody` slots it answers |
| [nextbot/world.rs](../native/src/engine/component_world.rs) | `World` and `Opinion`, what vision asks of the world and of the class; `body.rs` has `Anatomy` and `Style` |
| [nextbot_bind.rs](../native/src/engine/nextbot_bind.rs) | The binding: Lua-table adapters for those interfaces, the two handles, and an entity removed forgotten by every vision at once so none keeps an address past its entity |
| [override_bind.rs `adopt`](../native/src/nb_player/override_bind.rs) | Takes a CLuaNextBot's component over, a copy of its class's vtable with the slots the implementation answers (see *Overridden components* above) |

**Native trace and PVS.** [engine_world.rs](../native/src/engine/world.rs) calls the engine's own
`IEngineTrace::TraceRay` and `IVEngineServer`'s `GetClusterForOrigin`, `GetPVSForCluster` and
`GetClusterCount`, with no Lua in between. The interfaces come from `engine.dll`'s `CreateInterface`
(`EngineTraceServer003`, `VEngineServer021`, which GMod's build names, as holylib gets its own)
and are held at bind to the engine's classes (`CEngineTraceServer`, `CVEngineServer`: the
vtable is theirs, and `IVEngineServer` has the 132 slots of GMod's header). A look makes one PVS,
then tests each candidate with a cluster lookup and a bit; it traces with a static filter and
a 256-byte buffer on the stack. Where GMod's build differs from the SDK's headers, found live
by holding the trace to `util.TraceLine` (`ns_smoke.lua`, on a real server under Wine):
`TraceRay` is the fifth slot of an interface of 23, as the header's order has it;
its filter has a third virtual at +0x10 that it reads as a bool (a flag for what it traces
against), so the filter's vtable is padded; and `Ray_t` has its two flags at 64 and 65, before
the transform pointer at 72, which the SDK's header has after it. With those, 500 random lines at
five masks agree with `util.TraceLine` in fraction, entity hit and start-solid, and a trace costs
1.7 µs against Lua's 5.2.

An *implementation* is what answers for an engine component in its slots: a Lua table for a bot
player's (`engine.OverrideComponent`), or a component in Rust for a CLuaNextBot's. The trace and the PVS have run on a live
server (above); a `base_nextbot2` bot's vision and body in Rust have not: those are tested over
fakes, the binding compiles for win64 and the Lua parses.

**Console variables.**

| Variable | Default | What it does |
|---|---|---|
| `nextbot2_path_links` | 3000 | The most links one path search prices; 0 for no limit |
| `nextbot2_path_budget_ms` | 2 | What every bot's path searches may spend together in a tick; the rest wait a tick; 0 for no limit |
| `nextbot2_vision_pvs` | 1 | Whether a look skips tracing for what the bot's PVS leaves out |

**Hooks a class overrides**, all with empty defaults here: `OnProfile`,
`OnDeath`, `OnNewEnemy`, `OnEnemyChange`, `OnLastEnemy`,
`OnSpotted`, `OnLost`, `GetAnimation`, `GetLinkCost`, `ShouldClimb`,
`OnSoundHeard`; with defaults of use: `GetDesiredSpeed`,
`GetAttentionStrategy`, `GetDisposition`, `GetAmbientStress`, `GetHoldType`,
`OnBodyAim`, `ShouldPlayJump`, `NetworkedFields`, `GetInitialAction`,
`GetRootAction`, `GetPathGenerator`, `GetPathCostSpec`.

**Not here.** No coroutine; no `Run` or `Walk` (the root sets the speed);
`IsPotentiallyTraversable` is answered through the path cost's clearance
(`engine.HullClearance`); the soldier's weapons, aim and factions are `base_nextsoldier`'s.

---

## 2. Memory layout

### 2.1 Engine objects we read and build

The offsets in this section's tables are GMod's **win64** `server.dll`'s. They
were read from the binary, not from headers
([layout.rs L1-L5](../native/src/memory/layout.rs#L1-L5)). linux64's are beside
them in `layout.toml`; §2.5 says how a row there becomes a constant and what a
bind then checks.

| Object | Size | Fields we use | Source |
|---|---|---|---|
| `CLuaNextBot` | — | `INextBot` subobject at `+0x2240` | [layout.rs L49-L51](../native/src/memory/layout.rs#L49-L51) |
| `NextBotPlayer<CGMOD_Player>` | — | `INextBot` at `+0x32C0` | [layout.rs L78](../native/src/memory/layout.rs#L78) |
| `CLuaNextBotIntention` | — | its `Behavior*` at `+0x28`; `IContextualQuery` vtable at `+0x20` | [layout.rs L53-L57, L85](../native/src/memory/layout.rs#L53-L57) |
| `INextBotComponent` (and our shadow of it) | 6 words (`0x30`) | vtable `+0`, update interval `f32 +0x0C`, bot `+0x10`, query vtable `+0x20`, behavior `+0x28` | [layout.rs L72-L87](../native/src/memory/layout.rs#L72-L87) |
| `Behavior<CLuaNextBot>` | 14 words (`0x70`) | two vtables (`+0`, `+8`), root action `+0x10`, last actor `+0x48` | [layout.rs L66-L70](../native/src/memory/layout.rs#L66-L70) |
| `Action<CLuaNextBot>` | `0x68` | see below | [layout.rs L123-L137](../native/src/memory/layout.rs#L123-L137) |
| `CGlobalEntityList` | — | `CEntInfo[]` at `+8`, `0x20` per entry, entity pointer first | [layout.rs L89-L93](../native/src/memory/layout.rs#L89-L93) |
| `CBaseEntity` | — | `m_iTeamNum` at `+0x2A4`; virtual slots 66 (`IsAlive`), 81 (`IsPlayer`), 132 (`EyePosition`), 133 (`EyeAngles`) | [layout.rs L42-L47](../native/src/memory/layout.rs#L42-L47) |

`Action<CLuaNextBot>` as `#[repr(C)]`
([layout.rs L123-L137](../native/src/memory/layout.rs#L123-L137)), with offsets
asserted in tests ([L155-L185](../native/src/memory/layout.rs#L155-L185)), and our
`LuaAction` extending it
([layout.rs L139-L148](../native/src/memory/layout.rs#L139-L148)):

![LuaAction in memory: the engine's Action<CLuaNextBot> is 0x68 bytes, its two vtables our clones, its links, pending event result and flags the engine's; LuaAction appends id (the slot of its Lua table), state (a native kind's own) and ended, 0x80 bytes in all](img/action-layout.svg)

`docs/img/action-layout.svg` is drawn from the offsets by
`.workbench/bin/draw_action_layout.py`; run it again when `layout.rs` changes.

The engine treats a `LuaAction*` as an `Action*` and never reads past
`0x68`. The hooks cast back to `LuaAction` only after checking, through
`ours()`, that the vtable is one of ours
([engine.rs L180-L188](../native/src/engine/binding.rs#L180-L188)).

`ActionResult` (`0x18`) and `EventResult` (`0x20`) are returned through a
hidden pointer that the hook writes and returns
([layout.rs L104-L121](../native/src/memory/layout.rs#L104-L121); e.g.
[engine.rs L486-L497](../native/src/engine/binding.rs#L486-L497)).

**At run time.** `bind` checks the classes (by RTTI), the slot counts
(91 + 9 for `Action`, 46 for `IIntention`), both `INextBot` offsets, the
`+0x20` query offset, and the machine code of two getters
(`mov rax,[rcx+0x28]; ret` and `mov rax,[rcx+0x10]; ret`)
([engine.rs L1595-L1669](../native/src/engine/binding.rs#L1595-L1669)). It **does not**
check `Action`'s own field offsets. Those are checked only against the one
build they were read from
([JM nextsoldier-engine-behaviors.md L232-L235](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L232-L235)).
`reach.rs` reads the virtual slots and the team field from the Lua glue's own
machine code, and refuses to bind if they have moved
([reach.rs L52-L82](../native/src/nb_body/reach.rs#L52-L82)).

**What `actor.rs` checks in the code.** The components' slots (`actor.body`,
`actor.vision`, `actor.intention`) were read from `server.dll`'s code, not
from the SDK's headers, because MSVC reorders overloads (below). `actor::read`
checks the slot counts, then holds each slot whose meaning a GMod update could
move to what its machine code does
([actor.rs L18-L29, L64-L131](../native/src/memory/actor_layout.rs#L18-L29)). A check that
fails refuses only `Components` (`engine.ComponentsRefused`), not the
binding. Each slot's first 400 bytes are searched on win64 (`CODE_BYTES`); on
linux64 a function is read up to the class's next one, at most 1024 bytes,
because GCC's run longer. The bytes in the table are MSVC's. GCC's differ in
three ways the reader accepts: it loads a vtable slot into a register and
calls the register (`mov r64, [reg+slot*8]` … `call r64`), it decodes the
handle in other registers, and it keeps a frame pointer around a one-line
getter.

| Check | Bytes (win64) | Where | What it proves |
|---|---|---|---|
| `COMPARES_TEAM_ANY` | `41 83 FE FE`, `cmp r14d, -2` | `IVision` slot 51 | 51 is the `GetClosestKnown` that takes a team (it compares with `TEAM_ANY`); the offline test also checks that 50, the filter overload, does not |
| entity overload calls its point twin | `call [reg+slot*8]` to the twin (`reach::calls_slot`) | `IVision` 61 → 64, 60 → 65, 64 → 65, 71 → 72 | which of each pair takes an entity: `IsAbleToSee`, `IsInFieldOfView` and `IsLookingAt` each build a point and call the other overload, never the reverse |
| `KNOWN_HANDLE` | `8B 51 08`, `mov edx, [rcx + 8]` (any register) | `CKnownEntity` slot 3, `GetEntity` | a known entity's handle is a dword at `+0x8`, which the binding reads without calling the engine (`x86::loads_dword`) |
| `HANDLE_MASK`, `HANDLE_SERIAL` | `81 E1 FF 3F 00 00` (`and ecx, 0x3fff`), `C1 EA 0E` (`shr edx, 14`) | `CKnownEntity` slot 3, `GetEntity` | a known entity's handle keeps its index in its low 14 bits and its serial above them, as `actor::handle_index` decodes it |
| `RETURNS_POSITION` | `48 8D 41 0C C3`, `lea rax, [rcx + 0xc]; ret` | `CKnownEntity` slot 4 | the last known position is a field at `+0xC`, returned by address |
| `GETS_RANGE`, `SETS_RANGE` | `F3 0F 10 81 60 02 00 00 C3`, `F3 0F 11 89 60 02 00 00 C3` | `CLuaNextBotVision` slots 58 and 73 | a `CLuaNextBot`'s vision range is a float at `+0x260`, and 73 is the one slot `CLuaNextBotVision` adds: `SetMaxVisionRange` |
| `ALWAYS_YES` | `B0 01 C3`, `mov al, 1; ret` | `IBody` slot 52, `IsHeadSteady` | GMod's body never turns its head, so head aim is ours (`body::look`), not the engine's |

**Offline: the layout records.** Every slot and field above is also saved
per platform, with the binary it was read from (size and SHA-256), in
[`native/layout/linux64.json`](../native/layout/linux64.json) and
[`native/layout/win64.json`](../native/layout/win64.json). jaycemod's
`.workbench/bin/nextbot_layout.py` writes them and checks a new build against
them without running it:

    uv run --with capstone .workbench/bin/nextbot_layout.py read  SERVER_SO TF2_SERVER_SO SERVER_DLL --write DIR
    uv run --with capstone .workbench/bin/nextbot_layout.py check DIR SERVER_SO TF2_SERVER_SO SERVER_DLL

GMod's linux64 `server.so` has no C++ symbols, but it keeps its Itanium
RTTI, so each class's vtables are found the way `image.rs` finds them in
`server.dll`: name string, then typeinfo, then the tables that point at it
(`dt source/elf-vtables`). Its slots are named from TF2's linux64
`server_srv.so`, which keeps its symbols and is built on the same NextBot
SDK. Each GMod table is lined up with TF2's once TF2's VScript slots
(`GetScriptDesc`) are dropped, and only when the two counts then agree.

win64's slots are then **predicted** from the named linux64 tables and held
against `layout.rs`. The prediction applies three rules:

1. Itanium gives a virtual destructor two slots (complete and deleting);
   MSVC gives it one.
2. Itanium adds a primary-table entry for a function that overrides a
   secondary base's virtual (`IIntention`'s `IContextualQuery` answers);
   MSVC does not.
3. MSVC groups a class's overloads of one name where the first is declared,
   in reverse order. That is why `IBody` slot 49 (`BODY_AIM_HEAD`) is the
   overload taking an **entity**, and the point's comes after it.

All 79 slots and slot counts `layout.rs` names agree. The fields read from
the virtual getters' code (`+0x28`, `+0x10`, `+0x20`, `+0x8`, `+0xC`,
`+0x260`) are the same on both platforms. The subobjects are not:

| | linux64 | win64 |
|---|---|---|
| `INextBot` in a `CLuaNextBot` | `+0x2250` | `+0x2240` |
| `INextBot` in a `NextBotPlayer<CGMOD_Player>` | `+0x3310` | `+0x32C0` |
| `IContextualQuery` in an `IIntention` | `+0x20` | `+0x20` |
| `Action` and `IVision` slots | win64's + 1 past the destructor | as `layout.rs` |

**Compiled from the SDK.** The binaries are one witness; the compiler is
another. jaycemod's `.workbench/bin/sdk_layout.py` compiles a probe of the
SDK's NextBot headers (`~/Repositories/source-sdk-2013`) with clang, twice,
never linking: as MSVC (`x86_64-pc-windows-msvc`) and as Itanium
(`x86_64-apple-darwin` with the SDK's own macOS configuration: LP64 Itanium,
which lays these classes out as x86-64 Linux does). clang's
`-fdump-record-layouts` and `-fdump-vtable-layouts` give every field offset
and every slot. The SDK is the 2025 TF2 update, so the probe compiles through
an overlay that takes its VScript out of NextBot (the `GetScriptDesc` slot
and `INextBotComponent`'s `HSCRIPT` field), which GMod's build lacks.
Without it, `INextBotComponent` is `0x28` bytes, not GMod's `0x20`. The
result is saved in [`native/layout/sdk2013.json`](../native/layout/sdk2013.json).

    uv run .workbench/bin/sdk_layout.py [--write addons/nextsoldier/native/layout]

On both ABIs, the compiler agrees with all 69 slot constants it can name and
with every field and size `layout.rs` holds for the SDK's classes: `Action`
(`0x68`, its ten members as `layout.rs`'s `offset_of!` assertions have them),
`Behavior` (`0x70`, `m_action` `0x10`, `m_me` `0x48`),
`INextBotComponent`'s interval and bot, `IIntention`'s query base, and
`CKnownEntity`'s handle. That confirms `BEHAVIOR_ME` and `Action`'s links,
which the linux64 binary alone could not, and it states MSVC's overload
order from the compiler rather than from a reading. GMod's own classes
(`CLuaNextBot`, its components, `NextBotPlayer<CGMOD_Player>`) are not in the
SDK, so where their subobjects sit comes only from the binaries.

Neither source derives `CBaseEntity`'s slots on linux64 (GMod's and TF2's
differ too much to line up), nor `m_iTeamNum` or the entity list in GMod's
build. The server's datamaps hold field names next to their offsets as
static data, so reading those is the next step for the entity fields.

### 2.2 Who owns what

| Allocation | Allocator | Freed by | Source |
|---|---|---|---|
| An adopted root (a `LuaAction` with `root_primary`'s vtable) in place of `CLuaBehaviour` | Rust `Box::into_raw`; the `CLuaBehaviour` it replaces is deleted at once through its own destructor (an unstarted one, or started with nothing under it) | the engine, as any `LuaAction`, when the bot's `Behavior` goes; at unload, the intention's own `Reset` (slot 42), which deletes the `Behavior` through our destructors and builds a `CLuaBehaviour` with the engine's allocator, the only one one may come from | [engine.rs L996-L1049](../native/src/engine/binding.rs#L996-L1049), [L1799-L1851](../native/src/engine/binding.rs#L1825-L1877) |
| `LuaAction` | Rust `Box::into_raw` | the engine, through our `destructor` hook in slot 0, which calls the engine's original destructor with `flags=0` and then drops the `Box` when `flags & 1` | [engine.rs L300-L336](../native/src/engine/binding.rs#L300-L336), [L426-L446](../native/src/engine/binding.rs#L441-L461) |
| A soldier's `Behavior` (`0x70`) and shadow intention (`0x30`) | Rust `Box<[u64]>` leaked to a raw pointer | `release_tree`: the engine's `~Behavior` (which ends and deletes its actions), then the `Box` is rebuilt and dropped | [engine.rs L97-L111](../native/src/engine/binding.rs#L97-L111), [L858-L867](../native/src/engine/binding.rs#L873-L882) |
| Cloned vtables (`primary`, `query`, one pair per native kind, the player intention) | `Box<[usize]>` in the `Binding` | never; they live as long as the module. `gmod13_close` first deletes every live action and restores every swapped intention | [engine.rs L1685-L1738](../native/src/engine/binding.rs#L1685-L1738), [L1805-L1851](../native/src/engine/binding.rs#L1831-L1877) |
| Reason and name strings the engine keeps by pointer | `Box::leak(CString)` in an intern map | **never** (by design). A reason built from a changing value grows without bound | [engine.rs L150-L169](../native/src/engine/binding.rs#L150-L169); [JM … L256](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L256) |
| An action's Lua table and its `me` | the Lua registry table `nextbot2.engine.actions`, at `[id*2]` and `[id*2+1]` | set to nil by the destructor hook; `id` goes back on a free list | [engine.rs L276-L299](../native/src/engine/binding.rs#L276-L299), [L431-L441](../native/src/engine/binding.rs#L446-L456) |
| An overridden component's vtable (a copy of `ILocomotion`'s, `IBody`'s or `IVision`'s, hooks in the slots its table defines) | `Box<[usize]>` in its entry, keyed by the component's address | `release`: the component's own vtable pointer is put back first, on `engine.RestoreComponent`, `EntityRemoved`, its destructor (slot 0, hooked) or unload | [override_bind.rs L757-L775](../native/src/nb_player/override_bind.rs#L757-L775) |
| An overriding Lua table and its player | the Lua registry table `nextbot2.engine.components`, at `[id*2]` and `[id*2+1]` | set to nil by `release` | [override_bind.rs](../native/src/nb_player/override_bind.rs) |
| `nextbot2.body.attention`, compiled scenarios | foundation userdata (`userdata::push`) | Lua's GC | [attention_bind.rs L46-L54](../native/src/nb_attention/attention_bind.rs#L46-L54) |

Every action table also gets `_engine_action`, the address stored as a Lua
number, plus three C closures (`QueryBelow`, `GetActionBuriedUnderMe`,
`IsSuspended`). Before any of those uses the address, it is checked against
`Binding.live` (a `HashSet<*mut LuaAction>`), so a stale table reads nil
instead of freed memory
([engine.rs L210-L244](../native/src/engine/binding.rs#L210-L244)).

### 2.3 The binding's state

There is one global, `static mut BINDING: Option<Binding>`, and
`binding()` hands out `&'static mut` to it
([engine.rs L142-L148](../native/src/engine/binding.rs#L142-L148)). It holds:

- `live: HashSet<*mut LuaAction>`, plus `next_id` and the `free_ids` free list
- `soldiers: HashMap<usize, Soldier>`, keyed by the **address of the player's
  intention** ([main_nextsoldier.rs L29-L39](../native/src/nb_intention/main_nextbotplayer.rs#L29-L39))
- `bot_groups: HashMap<usize, Tree>`, keyed by the **address of the
  `CLuaNextBot`**. It is cleared on `EntityRemoved`, so a new bot allocated at
  the same address starts without the old tree
  ([engine.rs L884-L911](../native/src/engine/binding.rs#L884-L911))
- `overridden`: the components' own vtables as read at bind time (or why there are
  none to override), and the components overridden, by address
  ([override_bind.rs](../native/src/nb_player/override_bind.rs))
- the vtable addresses read at bind time and `reasons: HashMap<Vec<u8>, &'static CStr>`

A `Soldier` holds `head: Option<Head>`. A `Head` is a `Look` (its sources as
a `Vec`, a log `VecDeque` capped at 32 that fills only while watched) plus
the head's own clock ([look.rs L96, L127-L138](../native/src/nb_body/look.rs#L127-L138)).
`Attention` keeps its requests in a `Vec` and scans it linearly
([attention.rs L39-L120](../native/src/nb_attention/attention.rs#L39-L120)).

### 2.4 Lua side

Each soldier's state is one table, `self.state` (`self.NS` is the same
table), with one subtable per component (`body`, `intention`, `life`,
`loco`, `attention`, `net`, `cache`, and `debug`, the engine stack's view; its vision and body
are `self.vision` and `self.body`),
built in base_nextbot2's
[init.lua L73-L117](../lua/entities/base_nextbot2/init.lua#L73-L117), the
soldier's `intention` and its body's weapons and aim in base_nextsoldier's
([init.lua L23-L57](../lua/entities/base_nextsoldier/init.lua#L23-L57)).
`Reset` rebuilds `life`, `loco`, `battery` and `attention` for each life
([L136-L143](../lua/entities/base_nextbot2/init.lua#L136-L143)). Every repath
allocates a new GMod `PathFollower`
([sv_locomotion.lua L278](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L278)).
Vision builds a new list of what it saw on every look
([vision.rs `sight`](../native/src/nb_vision/nextbot_vision.rs#L295)).
One process-wide combatant list is rebuilt at most once a second
([sv_vision.lua L79-L89](../lua/entities/base_nextbot2/vision/sv_vision.lua#L79-L89)).

### 2.5 From `layout.toml` to a bound engine

Three things stand between a number in a file and a hook in the engine's
vtable: the data, the build, and the bind. Each has one job, and a number
passes through all three before anything is written to the engine's memory.

```
layout.toml ──build.rs──▶ constants ──compiled into──▶ readers ──bind──▶ Binding
 (per engine)  (one engine's)                        (check the         (or a refusal,
                                                      running binary)    by name)
```

**The data: `layout.toml`.** Every value that differs between the two engines
is a row of a TOML file, one file per crate:

| File | Table | Included by | Holds |
|---|---|---|---|
| [`native/api/layout.toml`](../native/api/layout.toml) | `[action]` | [action.rs](../native/api/src/memory/action.rs) | `Action`'s slots, the event and query slots, what a kind's binary and the engine must agree on |
| [`native/layout.toml`](../native/layout.toml) | `[layout]` | [layout.rs](../native/src/memory/layout.rs) | class names (RTTI), slot numbers and counts, subobject and field offsets |
| | `[trace]` | [trace.rs](../native/src/engine/trace.rs) | where a `Ray_t` keeps its flags |
| | `[world]` | [world.rs](../native/src/engine/world.rs) | the engine interfaces' class names |
| | `[physics]` | [physics_layout.rs](../native/src/memory/physics_layout.rs) | `IPhysicsObject`'s slots a flyer's push calls, and its class where vphysics names it |
| | `[input]` | [input.rs](../native/src/nb_player/input.rs) | where a bot player's `INextBotPlayerInput` sits, and what sits in it |

A row is `NAME = { win64 = …, linux64 = … }`, with an optional `doc`, or a
plain `NAME = …` where both engines agree. A whole number is a `usize`, a
string a `&str`. The file holds only what was read from a binary. A value
that is the same on both engines today may still be a plain `pub const` in
the Rust module; an expression over other constants always is. The ELF and PE
format numbers are not layout: they are the file formats' own and live in
`elf.rs` and `image.rs`.

**The build: `build.rs`.** Each crate's build script does two things, in this
order:

1. It decides which engine the build is for and says so as
   `cfg(engine = "win64" | "linux64")`: the target's own where GMod has such a
   server, win64's elsewhere, or what `NEXTBOT2_ENGINE` names. Where the
   target is that engine's own it also sets `cfg(engine_bound)`.
2. It reads the crate's `layout.toml`
   ([generate.rs](../native/layout/generate.rs)) and writes each table to
   `$OUT_DIR/<table>.rs` as `pub const`s holding that engine's value alone.
   The module `include!`s the file. A row that is not a constant's name,
   lacks an engine, mixes a number with a string or has a key that is no
   engine's stops the build with the row's name.

So the two columns never meet in compiled code: a binary knows one engine's
numbers. `toml` is a build-dependency and is not linked into the binaries.
The calling convention is not data and is not in the file. It is the handful
of seams in [platform.rs](../native/api/src/memory/platform.rs), chosen by the
same `cfg(engine)`: `sret!`, `call_returning_vector`, `install_destructor!`
and `Destructors`, `DELETING_DESTRUCTOR`, `VTABLE_HEADER` and `headed`.

| `cfg` | Set when | Effect |
|---|---|---|
| `engine = "win64"` | a Windows x86-64 target, any target with no GMod server of its own, or `NEXTBOT2_ENGINE=win64` | MSVC's values and conventions |
| `engine = "linux64"` | a Linux x86-64 target, or `NEXTBOT2_ENGINE=linux64` | GCC's values and conventions |
| `engine_bound` | the target is the chosen engine's own | the binding is built; without it the module publishes `engine.refused` ([unbound.rs](../native/src/engine/unbound.rs)) |

`NEXTBOT2_ENGINE` exists so one host can run both engines' pure tests. It
never makes a binary that binds the other engine.

**The bind: constants are claims, the running binary is the witness.** A
constant is what one build of GMod had. Nothing trusts it at run time until a
reader has held it to the server that is actually loaded:

| Reader | Constants it takes | Checks against the running binary | Refuses as |
|---|---|---|---|
| `binding::bind` | `[action]`, the classes and slot counts of `[layout]` | each class is found by its RTTI name, each vtable has its slot count, the getters' code reads the fields the offsets name | `engine.refused`: nothing binds |
| `reach::read` | entity slots and fields | the Lua glue's own code calls those slots and reads those fields | `engine.refused` |
| `actor_layout::read` | vision, body and known-entity slots | slot counts, then what each checked slot's code does (the table in §2.1) | `engine.ComponentsRefused` |
| `override_bind::read` | each component class and its slot count | the class exists with that many slots | `engine.OverrideComponentRefused[kind]` |
| `world::open` | `[world]`, `[trace]` | the interface exports and their vtables | the call that needs it raises, naming it |
| `physics::open` | `[physics]` | linux64: `CPhysicsObject`'s vtable in vphysics.so and its slot count, which each object's vtable must be; win64 (no RTTI for it): each object's vtable lying in vphysics.dll | the call that needs it raises, naming it |
| `path_compute::read` | `Path:Compute`'s rows | its code's shape: win64's calls a `Path::Compute` that takes any cost; linux64's (`path_compute_linux64.rs`) has it inlined, so what is read is the vtable of the cost it builds (one slot, one class with or without a generator, the reference read first) | `engine.ComputePathRefused` |
| `path_follow::read`, `layout_held` | `Path:Update`'s call by the path's own vtable; on linux64 a path's layout too | the one call it makes through that table (win64 slot 0xF0, linux64 0xF8: Itanium has two destructor slots). linux64's (`path_follow_linux64.rs`) also holds `layout.toml`'s [path] to the binary: each segment field where the function that names them to Lua reads it, the first segment, the stride and the count where `FirstSegment`, `NextSegment` and `IsValid` have them. Both builds hold the offset `path_compute::read` found for a nav ladder's length to `LADDER_LENGTH`, where a bot's climb reads it | `engine.DispatchVInputsPathRefused`, and the fit's answer from `ComputePath` |
| `area_layout::read` | a nav area's fields | the getters' code, MSVC's and GCC's (the wrapper's body, the index in `edi`) | `nextbot2.locomotion.path_cost.DirectRefused` |
| `area_layout::read_mesh`, the classes of the still brushes | a nav area's corners and its connections; the world's, `func_brush`'s and `func_wall`'s classes | the code of GMod's `GetSizeX`, `GetSizeY`, `GetCorner` and `GetAdjacentCountAtSide`; each class by its RTTI name | `engine.HullClearanceRefused`, and no bot player is made |
| `input::read` | `[input]`, a bot player's button slots and bits | each press sets its bit and each release clears it, AltFire passes on to Melee, SetButtonScale keeps its scales: MSVC's slot is the function on the input, GCC's a thunk (`sub rdi, OFFSET; jmp`) to one on the whole player | a named error where a bot player's keys are asked for |

`bind` either yields a whole `Binding` or a reason; the parts after it are
`Result`s held on the `Binding`, so one part refusing leaves the others bound.
Every part is read from both compilers' code. A refusal is always a
string a mode can show, and the Lua chart runs in the binary's place.

One part binds differently by build. win64 has a `Path::Compute` that takes
any `IPathCost`, so `engine.ComputePath` calls it with ours and nothing of
the engine's is written. GCC inlined that function into GMod's Lua method,
which builds its own cost on its stack: no object of ours can carry a hook.
There the binding writes an operator of ours into the one slot of that
cost's vtable (`hook::Patch`: a word of server.so's data, read-only once
relocated, made writable for the write alone, written only over the function
read, put back at unload only while still ours) and `engine.ComputePath`
calls GMod's method in its own Lua frame. The slot is shared by every
`Path:Compute` on the server, so the operator prices only the cost object
the search ComputePath started asks through (the first to ask after its
call; GMod's method runs no Lua before its search) and hands every other on
to GMod's operator. What that costs: one compare and an indirect call a link
on other addons' searches, and a GMod update that moves the slot refuses
ComputePath rather than writing elsewhere.

Only then does a number act. A hook goes into a copy of the engine's vtable
at the slot the constant names, and the copy is what the object points at:
the engine's own tables are not written (the one exception is the path
cost's slot on linux64, above). On linux64 a copy carries the two
words that precede an Itanium vtable (offset-to-top and typeinfo), and a
destructor of ours fills both destructor slots.

**Where a slot has two numbers.** A bot player's component slot is named by
MSVC's index everywhere in Rust and Lua (`component_slots::SLOTS`); `Slot::place()` is
where it lies in the running binary's vtable. Under GCC that is one later
(the second destructor), and an overloaded name keeps its declared order
where MSVC reverses it. The `[layout]` rows state both orders outright
(`BODY_AIM_HEAD = { win64 = 49, linux64 = 51 }`); `place()` derives the same
answer for the slots an override may take, and a test holds the two together.

**What reads the file besides the build.** jaycemod's
`.workbench/bin/nextbot_layout.py` and `sdk_layout.py` read `[layout]` with
`tomllib` to hold it against the binaries and against the SDK compiled both
ways (§2.1). The records in `native/layout/*.json` are those tools' output
for the builds they were run on; where a record and `layout.toml` differ
(the linux64 `INextBot` offsets in §2.1's table are an older build's),
`layout.toml` is what the binary is built from, and it was read from build
27328237.

**Changing it.** A GMod update that moves something shows up as a refusal at
bind, naming the class or slot. The fix is a row of `layout.toml`, read from
the new binary, and a rebuild; if the compiler changed the code's shape and
not the number, it is the reader's matcher instead. A new engine is a third
value in each row, a `cfg(engine)` value (`build.rs`, and `generate.rs`'s
`Engine`), and the seams of `platform.rs`.

---

## 3. FFI

### 3.1 Three boundaries

| Boundary | ABI | Direction | Where |
|---|---|---|---|
| GMod module entry | `extern "C-unwind"` `gmod13_open` / `gmod13_close` | GMod → Rust | [engine.rs L1778-L1877](../native/src/engine/binding.rs#L1778-L1877); [unbound.rs](../native/src/engine/unbound.rs#L22-L45) |
| Lua C functions (`nextbot2.engine.*`, chart methods, the native kinds' constructors) | `extern "C-unwind" fn(L) -> c_int` | Lua → Rust | e.g. [engine.rs L933](../native/src/engine/binding.rs#L933) |
| Engine virtual calls into our cloned vtables | `extern "win64"` | C++ → Rust | [engine.rs L439-L625](../native/src/engine/binding.rs#L439-L625), [main_nextsoldier.rs L49-L159](../native/src/nb_intention/main_nextbotplayer.rs#L49-L159) |
| Rust → engine virtuals (`GetIntention`, `EyePosition`, `IsAlive`, `OnCommandString`, the `Behavior`'s query, `CLuaNextBotIntention::Update`, the destructors, `SetEyeAngles`) | `transmute` of a slot or a function address to `extern "win64" fn` | Rust → C++ | [engine.rs L757-L763](../native/src/engine/binding.rs#L757-L763), [L796-L832](../native/src/engine/binding.rs#L811-L847), [L1127-L1140](../native/src/engine/binding.rs#L1142-L1155) |
| Stock Lua (tests) | `luaopen_nextsoldier`, which installs nothing in the engine | Lua → Rust | [lib.rs L30-L53](../native/src/lib.rs#L30-L53) |

The Lua C API comes from foundation (`foundation::lua::api()`, a table of
function pointers). Its resolution fails loudly at open
([lib.rs L41](../native/src/lib.rs#L41); commit `cba9203`).

### 3.2 Finding the engine without symbols

`server.dll` exports no symbols, and neither does linux64's stripped
`server.so`. `bind` does this instead (the steps are the PE's; an ELF is read
by its program headers and dynamic section in `elf.rs`, its classes found by
their Itanium typeinfo names, and a Lua method by the wrapper GCC registers,
which jumps to its body):

1. It maps the loaded module (`GetModuleHandleA("server.dll")`) and takes
   `SizeOfImage` from the PE header
   ([engine.rs L1584-L1592](../native/src/engine/binding.rs#L1584-L1592)).
2. It scans the non-executable sections in one pass per layer: type
   descriptors named `.?AV…`, then complete object locators that point back
   at themselves, then the pointers to those locators. Each vtable starts 8
   bytes after such a pointer
   ([image.rs L116-L170](../native/src/memory/image.rs#L116-L170)).
3. It reads slots until the first entry that does not point into code
   ([image.rs L208-L218](../native/src/memory/image.rs#L208-L218)).
4. It finds functions that no vtable holds, such as `SetEyeAngles`, by
   searching Lua's method tables for the name string, following the entry to
   the C glue, and decoding its `call rel32`s and `call [reg+slot*8]`s
   ([image.rs L191-L205](../native/src/memory/image.rs#L191-L205);
   [reach.rs L16-L82](../native/src/nb_body/reach.rs#L16-L82)).

`bind` then builds absolute copies of the engine's `Action` vtable and
overrides 11 slots with Lua-calling hooks
([engine.rs L1708-L1735](../native/src/engine/binding.rs#L1708-L1735)). Each native
kind (`TacticalMonitor`, `ScenarioMonitor`, `NextLegs`) gets its own copy that
overrides only what it answers
([engine.rs L1690-L1707](../native/src/engine/binding.rs#L1690-L1707)). The player
intention copy overrides 5 slots
([main_nextsoldier.rs L19-L25](../native/src/nb_intention/main_nextbotplayer.rs#L19-L25)).

### 3.3 Calling Lua from the engine: `hook`

Every Lua-backed hook goes through `hook()`
([engine.rs L349-L373](../native/src/engine/binding.rs#L349-L373)):

1. `getfield(_G, "debug")` and then `getfield(…, "traceback")`, the error
   handler
2. look up the action's table in the registry (`push_table`: registry
   `getfield`, then `rawgeti`)
3. `getfield(table, name)`. If it is not a function, return false
4. push the table, `me` and the arguments, and `pcall` with the traceback
   handler
5. if the call fails, call `ErrorNoHalt(msg .. "\n")` and treat the answer as
   undefined or Continue

The engine's frames do not expect a Lua error to pass through them, so every
hook is a `pcall` ([engine.rs L7-L8](../native/src/engine/binding.rs#L7-L8)). The
result goes through **`Outcome`**, a closed enum that makes
`ChangeTo`/`SuspendFor` without an action, and unknown kinds, impossible
([outcome.rs L44-L63](../native/api/src/nb_intention/outcome.rs#L44-L63)). It is decoded in
one place and written to the engine's struct in one place
([engine.rs L375-L399](../native/src/engine/binding.rs#L375-L399)).

**Events from Lua** (`engine.Event`) travel through the engine's own
`INextBot::OnCommandString`, using a private marker string. The event's
arguments stay on the Lua stack, and `on_command_string` pushes them for each
action that has the hook. As a result the engine's own priorities and
pending-result logic apply ([engine.rs L1165-L1181](../native/src/engine/binding.rs#L1165-L1181),
[L569-L593](../native/src/engine/binding.rs#L584-L608)).

### 3.4 Errors, panics, unwinding

- **Lua errors raised in Rust.** `foundation::lua::raise_where` raises them
  for bad arguments in C functions called from Lua (for example "the bot
  already runs an action"). They unwind through `extern "C-unwind"` frames.
  The crate sets `panic = "unwind"` in its release profile
  ([Cargo.toml L13-L15](../native/Cargo.toml#L13-L15)). *Inference:* these
  frames hold no `Drop` values when they raise, apart from formatted
  `String`s that are passed to the raise.
- **Panics in `extern "win64"` hooks.** Every hook the engine calls through
  a vtable of ours runs its body under `hook::guard`
  ([hook.rs L51-L66](../native/src/memory/hook.rs#L51-L66)), a `catch_unwind`: a
  panic answers as if the hook were undefined (`Continue`, no action, an
  undefined answer), Lua's stack is put back (`engine::guarded`,
  [engine.rs L188-L200](../native/src/engine/binding.rs#L188-L200)), and the message
  is kept for `engine.DrainPanicPool()` (each "hook: message", at most 32, then a
  count). Nothing unwinds into the engine's frames. Two limits: a panic
  midway leaves what it had changed changed (a destructor that panics after
  the engine's own has run still frees nothing more), and `catch_unwind` is
  safe here only because a hook enters Lua through `pcall` alone, so a Lua
  error never unwinds through a guarded frame. A destructor's own part (the
  soldier's, the legs') is guarded apart, so the engine's destructor still
  runs after a panic in ours.
- **Refusing to bind.** Any mismatch returns `Err(String)` from `bind`, and
  the result is published as `nextbot2.engine.refused`. Nothing is
  written to the engine ([engine.rs L1813-L1816](../native/src/engine/binding.rs#L1813-L1816)).

### 3.5 Unload and lifetime hazards

- **`changelevel` and module unload.** `gmod13_close` puts back every
  swapped player intention vtable. It then deletes the top-most live
  actions of ours (parent not ours, not covered), collected a round at a
  time, through the engine's destructor until none is left. Engine `Action`s therefore never point at
  unloaded code ([engine.rs L1842-L1901](../native/src/engine/binding.rs#L1842-L1901)).
- **An adopted root at unload.** A root has no parent, so the loop above
  never finds it, and a `CLuaBehaviour` cannot be built from Rust: the engine
  would free it with its own allocator. So `gmod13_close` first marks every
  action of an adopted bot as ended (no `OnEnd` calls Lua) and calls the
  intention's `Reset`, which deletes the `Behavior` through the destructors
  still loaded and builds a fresh `CLuaBehaviour`. `bind` trusts that slot
  only when its code loads `CLuaBehaviour`'s vtable, and checks
  `CLuaBehaviour` against `Action` slot by slot: it overrides exactly the
  twelve handlers, its name, `OnStart` and `Update`, with `Action`'s
  destructor (no fields of its own), or nothing is bound
  ([root.rs L41-L71](../native/src/nb_intention/root.rs#L41-L71);
  [engine.rs L1632-L1640](../native/src/engine/binding.rs#L1632-L1640)). Never adopt
  from inside the bot's `NEXTBOT` hooks or a `CLuaBehaviour`'s `BehaveStart` and `BehaveUpdate`:
  they run on the root `SetupNextBot2` deletes.
- **A player removed.** `EntityRemoved` ends the actions while the player is
  still whole. If `~INextBot` gets there first, `soldier_destructor` clears
  `Behavior.actor` (`+0x48`) so that `~Behavior` deletes without calling
  `OnEnd` on a half-destroyed player
  ([main_nextsoldier.rs L142-L159](../native/src/nb_intention/main_nextbotplayer.rs#L142-L159)).
- **Unchecked downcast.** `entity_at` calls Lua's `EntIndex`, then reads
  `gEntList` directly: `entity_list + 8 + index * 0x20`
  ([engine.rs L745-L755](../native/src/engine/binding.rs#L745-L755)). The pointer is
  then compared with known vtables before it is used.

---

## 4. Concurrency

**Single-threaded by construction.** Everything runs on srcds's game thread:
the engine calls `Upkeep` and `Update` from `NextBotManager::Update`
([SDK NextBotManager.cpp L308-L313](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotManager.cpp#L308-L313)),
and Lua's one state runs on the same thread. The crate has no `Mutex`,
`Arc`, atomics or threads (`grep` over `native/src`). Its state is a
`static mut` with raw pointers in it, which makes `Binding` neither `Send`
nor `Sync`. That is correct only because nothing crosses threads.

**No coroutines.** The base runs none, as TF2 runs none. DrGBase's
coroutine, `YieldCoroutine` and `PauseCoroutine` are replaced by locomotion
processes ticked in `ILocomotion::Update` and by behaviours that wait in
`IIntention::Update` ([shared.lua L3-L4](../lua/entities/base_nextbot2/shared.lua#L3-L4)). A climb
(ledge climb, vault, ladder) is a parametric motion `at(t)` advanced on every
`Think` ([sv_locomotion.lua L101-L129](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L101-L129)).

**Re-entrancy.** A hook calls Lua, and that Lua can call
`nextbot2.engine.*` (`Insert`, `Event`, `Query`), which reaches the
binding again. `binding()` is a shared `&'static Binding`; what changes in it
(the live actions, ids, interned reasons, adopted roots, the roster, the
soldiers, the legs, the event in flight) is behind a `Cell` or `RefCell`
([engine.rs L44-L87](../native/src/engine/binding.rs#L44-L87)), borrowed between calls
into Lua or the engine and never across one: `soldier_update` copies its
trees' pointers out, then runs them, and looks its group up again after its
main tree's Lua ([main_nextsoldier.rs](../native/src/nb_intention/main_nextbotplayer.rs));
a soldier's fields are changed through `with_soldier`, whose closure may not
call out. A borrow held across a nested call would now panic, which the
guard catches, rather than alias two `&mut`. `engine.Event` saves and
restores the outer event, and `OnCommandString` copies it out before calling
the hooks, so nested events are handled.

**Ordering inside a tick.** The engine updates a child action before its
container. On an NPC, the actions its behaviour holds therefore update
*before* the behaviour's own `Update` (on a NextBot still under
`CLuaBehaviour`, before it calls `BehaveUpdate`), and its legs after both
([JM … L242-L244](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L242-L244)).
On a NextSoldier player the main tree runs first and NextLegs second.
`NextContainedResponder` passes events from the first tree to the second
([main_nextsoldier.rs L75-L90](../native/src/nb_intention/main_nextbotplayer.rs#L75-L90)).

**Pacing.** `engine.SetManualUpdate` removes a soldier's main tree from the engine's
schedule. `engine.Update(soldier, dt)` then runs it when the hosting mode
chooses, for example the AI war while it has a field
([engine.rs L1259-L1274](../native/src/engine/binding.rs#L1259-L1274);
[action.lua L99-L108](../lua/nextbot2/behavior/action.lua#L99-L108)).

---

## 5. Comparison: NextSoldier, GMod NextBot, SDK 2013 CTFBot, L4D2

| | **NextSoldier** | **GMod NextBot (`base_nextbot`)** | **SDK 2013 `CTFBot`** | **L4D2 (survivors, Infected)** |
|---|---|---|---|---|
| Entity | `CLuaNextBot` (`base_nextsoldier`), or a `NextBotPlayer<CGMOD_Player>` with a swapped intention ([main_nextsoldier.rs L161-L208](../native/src/nb_intention/main_nextbotplayer.rs#L161-L208)) | `CLuaNextBot`. Player bots via `player.CreateNextBot` are driven only through `StartCommand` ([Wiki `player.CreateNextBot`](https://wiki.facepunch.com/gmod/player.CreateNextBot)) | `NextBotPlayer<CTFPlayer>` ([SDK tf_bot.h L53](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/tf_bot.h#L53)) | Survivor bots are `NextBotPlayer<CTerrorPlayer>` ([Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)); the horde, Specials and Bosses are NextBot actors on the same four components ([Booth p28, p38](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=28)) |
| Behaviour model | the engine's own `Behavior`/`Action` stack (on win64 with the binary), with Lua or native actions. Otherwise a Lua port of `NextBotBehavior.h` (`generator.state_chart`) | one placeholder action, `CLuaBehaviour`, calling `BehaveUpdate`, which by default resumes a `RunBehaviour` **coroutine** ([JM … L20-L25](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L20-L25); [Wiki NEXTBOT:RunBehaviour](https://wiki.facepunch.com/gmod/NEXTBOT:RunBehaviour), [NEXTBOT:BehaveUpdate](https://wiki.facepunch.com/gmod/NEXTBOT:BehaveUpdate)) | C++ `Action<CTFBot>` tree: `CTFBotTacticalMonitor` > `CTFBotScenarioMonitor` > the scenario's action ([SDK tf_bot_tactical_monitor.cpp](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_tactical_monitor.cpp), [tf_bot_scenario_monitor.cpp L92](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_scenario_monitor.cpp#L92)) | C++ Actions, the same engine as the SDK's: "Intention: Contains and manages a system of concurrent Behaviors (HFSM+Stack)" ([Booth p38](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=38)); `Continue`, `ChangeTo`, `SuspendFor`, `Done` with a reason string ([Booth p40](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=40)) |
| Coroutines | none ([shared.lua L3-L4](../lua/entities/base_nextbot2/shared.lua#L3-L4)) | yes, by default | none | none: an Action's `OnStart`, `Update`, `OnEnd`, `OnSuspend`, `OnResume` ([Booth p39](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=39)) |
| Tactical monitor | native port with retreat (from the `ShouldRetreat` walk), command suspension, and health and ammo through the host's `NearestHealth` and `NearestAmmo`. Sentries, teleporters and buffs are not ported (jaycemod #7) ([monitor_nextsoldier_tactical.rs L1-L11](../native/nextsoldier/src/nb_intention/monitor_nextsoldier_tactical.rs#L1-L11)) | — | full: seek-and-destroy, retreat, reload-in-cover, buff items, health/ammo, sentries, teleporters, squads, nav prerequisites ([SDK tf_bot_tactical_monitor.cpp L178-L418](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_tactical_monitor.cpp#L178)) | no TF2-style monitor; the survivors' Main tree does "Primary decision making, attention, target selection and attack" ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)) |
| Scenario selection | a plain chooser its config gives (`choose(me)` → a place, `monitors[place]` → a behaviour), once a second; the war's data-driven registry (`wartactics.scenarios`, Lua) answers as one. Interrupts are Lua predicates | — | hard-coded on the game mode in `DesiredScenarioAndClassAction` ([SDK tf_bot_scenario_monitor.cpp L92](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_scenario_monitor.cpp#L92)) | per bot, none; the **AI Director** decides what the map holds: population by the Active Area Set, flow distance, and adaptive pacing on the survivors' estimated intensity ([Booth p59, p58, p79](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=59)) |
| Events reaching actions | A native `Act` (`act.rs`) hears whichever of all nineteen engine events it lists, typed (entities as handles, the move failure's kind; no damage info, path or nav area, whose layouts no check holds), but not `engine.Event`'s, which carry Lua arguments. A Lua action, from the engine: `OnInjured` (without the `CTakeDamageInfo`), `OnStuck`, `OnCommandString`, `OnMoveToSuccess`, `OnMoveToFailure` (its reason), `OnPickUp`, `OnDrop` (the entities, by their handles: [engine.rs L707-L715](../native/src/engine/binding.rs#L707-L715)). The other GMod `NEXTBOT` events reach them through the mode, which forwards each with its damage and NextSoldier's meaning (sent natively too, they would arrive twice); `OnWeaponFired` and `OnSound` are left to the host's rate limit. Any name, from Lua, via `engine.Event` ([engine.rs L1382](../native/src/engine/binding.rs#L1382)) | `CLuaBehaviour` maps twelve engine events to Lua hooks ([JM … L20-L22](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L20-L22)) | every `INextBotEventResponder` event, typed ([SDK NextBotEventResponderInterface.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotEventResponderInterface.h)) | all, typed; e.g. `OnMoveToSuccess`, `OnStuck`, `OnContact`, `OnSight`, `OnSound`, `OnPickUp` ([Booth p43](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=43)), the innermost Action first, then buried, then parent ([Booth p42](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=42)) |
| Queries | `ShouldPickUp`, `ShouldHurry`, `ShouldRetreat`, `ShouldAttack` and `IsHindrance` wired, each slot held to the binary by Behavior's walk of it (`action_layout_binary.rs`); `ShouldAttack`'s hook is given the known entity's entity and last known position, never the `CKnownEntity`. Any name via `engine.Query` (innermost out) ([binding.rs](../native/src/engine/binding.rs)) | none exposed | the full `IContextualQuery` ([SDK NextBotContextualQueryInterface.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotContextualQueryInterface.h)) | `SelectMoreDangerousThreat`, `ShouldPickUp`, `ShouldHurry`, `IsHindrance` ([Booth p45](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=45)); "Allows concurrent Behaviors to coordinate" ([Booth p44](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=44)) |
| Parallel trees | yes: NextLegs beside the main tree, L4D2-style, with events forwarded ([JM … L182-L200](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L182-L200)) | no | no (one `Behavior` per intention) | **yes**, its origin: "Two concurrent Behavior systems: Main and Legs … Legs: Slaved to Main, responsible for staying near team" ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)); the legs a stack of Behaviors (§5.2) |
| Locomotion | GMod's `NextBotGroundLocomotion` (`self.loco`) for NPCs. Bot players get keys from `player_body` through `StartCommand`, because GMod has no `PlayerLocomotion` ([JM … L93-L97](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L93-L97)). Ladders, ledges, vaults and rappels are scripted motions | `NextBotGroundLocomotion` (`self.loco`), which has ladder climbing in the SDK ([NextBotGroundLocomotion.h L57-L60](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotGroundLocomotion.h#L57-L60)); NextSoldier climbs ladders itself rather than leave them to it ([ladder.lua L1-L5](../lua/nextbot2/locomotion/ladder.lua#L1-L5)) | `CTFBotLocomotion` on `PlayerLocomotion`, driven by player input ([SDK NextBotPlayerLocomotion.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Player/NextBotPlayerLocomotion.h)) | "Reactive Path Following" for all actors: a look-ahead point and local obstacle avoidance; algorithmic climbing by a series of hull traces, picking from dozens of motion-captured climbs ([Booth p14, p28, p29, p36](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)) |
| Path search | engine A* (`PathFollower:Compute`), synchronous, priced natively by a spec (`engine.ComputePath`), the hull's clearance measured and kept in the binary; a class with its own `GetLinkCost` has a **Lua cost callback per expanded edge** | the same API; the cost callback is optional ([Wiki](https://wiki.facepunch.com/gmod/PathFollower:Compute)) | the same `NavAreaBuildPath`, synchronous, with a **C++** `CTFBotPathCost` ([SDK tf_bot.h L905](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/tf_bot.h#L905)); path stored inline, at most 256 segments ([NextBotPath.h L591-L592](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotPath.h#L591-L592)) | A* through the nav mesh; no path optimization, since it has a "Nontrivial CPU cost at path build time" and "Paths are recomputed often" ([Booth p12, p13](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=12)) |
| Repath policy | three modes (chase 32 u or a third of the distance / 0.5 s, follow 64 u / 2 s, precise 8 u / never), each bot's age limit scaled 1 to 1.25; a chase's minimum interval of 0.5 s, a failure back-off of `0.005 × distance` (at most 2 s), a path retuned when only the mode changes (PERFORMANCE §1.3) | whatever the script does | `ChasePath`: 0.5 s minimum, tolerance `0.33 × distance`, failure back-off `0.005 × range` ([SDK NextBotChasePath.h L115-L250](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L115-L250)) | "(Re)pathing is cheap" under reactive following, at the price that it "Can avoid off path too much, requiring repath" ([Booth p14](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)); its intervals are not public |
| Group movement | boids separation in Rust (`GroupPush`), squad orders and rooms in NextLegs ([locomotion.rs](../native/src/nb_locomotion/group.rs#L13-L41)) | — | squads and formation waits in the tactical monitor ([SDK … L364](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_tactical_monitor.cpp#L364)) | local avoidance "Superposes well with mob flocking behavior" ([Booth p14](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)); the survivors' Legs keep them near the team ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)); a survivor far out of place "is teleported near the team when no human is looking at it" ([Booth p49](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=49)) |
| Vision | the binary's `CLuaNextBotVision` (`engine.SetupVision`), in Rust: it looks over the engine's roster of bodies with the engine's own traces and PVS, from every 1 s at ease to every 0.2 s at the most urgent, and its host sets the reaction and memory ([known.rs L25-L44](../native/src/nb_vision/known.rs#L25-L44); [sv_vision.lua L1-L21](../lua/entities/base_nextbot2/vision/sv_vision.lua#L1-L21)) | no Lua object. Four `NextBot` methods (`IsAbleToSee`, `Get`/`SetFOV`, `Get`/`SetMaxVisionRange`) and two hooks (`OnEntitySight`, `OnEntitySightLost`); the first vision call creates the vision interface, which the wiki warns is a significant performance hit (§5.1) | `IVision::Update` every `0.5 × MinRecognizeTime`; `CTFBotVision` rescans every 0.9 to 1.1 s and refreshes its NPC list every 3 to 4 s ([SDK NextBotVisionInterface.cpp L547-L561](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotVisionInterface.cpp#L547-L561), [tf_bot_vision.cpp L26-L31, L104-L108](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/tf_bot_vision.cpp#L26-L31)) | the Vision component "Maintains recognized set of entities" ([Booth p38](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=38)); the nav mesh answers "Is area X potentially visible by area Y?" ([Booth p57](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=57)), which the Director uses for the areas any survivor might see ([Booth p60](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=60)) |
| Head aim | bot players: `PlayerBody::AimHeadTowards` priority rules ported to Rust and run every tick from `Upkeep`, with no Lua involved. NPCs: attention picks the focus and clients turn the head ([look.rs L1-L4](../native/src/nb_body/look.rs#L1-L4); [sv_vision.lua L5-L9](../lua/entities/base_nextbot2/vision/sv_vision.lua#L5-L9)) | none: no Lua body object, so no `AimHeadTowards` (§5.1) | `PlayerBody::AimHeadTowards` with BORING…CRITICAL priorities and settle/steady convars ([SDK NextBotPlayerBody.cpp L18-L21, L375](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Player/NextBotPlayerBody.cpp#L375)) | part of Main's "attention" ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)); its mechanism is not public |
| Update scheduling | the engine's manager for engine trees, or Lua-paced (`engine.SetManualUpdate`). Lua `Think`/`BodyUpdate` every tick | the engine's manager calls `BehaveUpdate`; `Think` is up to the script | `NextBotManager`: `Upkeep` every tick, `Update` round-robin at `nb_update_frequency` within a frame budget ([SDK NextBotManager.cpp L308-L456](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotManager.cpp#L308-L456)) | a survivor bot from its own `PhysicsSimulate`, its intention running both trees (§5.2, [Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)); population bounded by area: "Allows for hundreds of enemies using a small set of reused entities" ([Booth p59](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=59)), wanderers kept as a count per area until it enters the active set ([Booth p66](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=66)) |
| Debugging | the engine's own stack (`engine.Stack`), `LOOK_AT` lines in the engine's format, path reports when watched | `nb_debug` on engine parts | `nb_debug` categories, `DevMsg` on repath and fail | reason strings "invaluable for realtime debug output" ([Booth p40](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=40)); `nb_debug` |
| Platforms | binding: win64 whole; linux64 its statechart, traces and PVS, vision, body, a bot player's locomotion, and the engine's path search and follower, with a hull's clearance (the rest refuses by name: README, known limits; §2.5). 32-bit Linux loads unbound, so the Lua chart is an entity's fallback and no bot player is made ([unbound.rs L1-L7](../native/src/engine/unbound.rs#L1-L7)) | all GMod servers | compiled in | compiled in (Windows and Linux servers; the trace above is `server_srv.so`, [Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)) |
| Robustness to engine updates | checks RTTI, slot counts and code bytes at bind; refuses rather than corrupts ([engine.rs L1595-L1669](../native/src/engine/binding.rs#L1595-L1669)) | n/a | n/a | n/a |
| Tests | Rust unit tests for each model and layout; the binary-reading tests are opt-in, and the LuaJIT harness lives in the host repo | — | — | "Automated stress testing with 4 SurvivorBots and accelerated game time" ([Booth p47](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=47)) |

### 5.1 GMod's Lua surface: `CLuaLocomotion`, and no body or vision object

A NextBot in the SDK is four components behind `INextBot`: `ILocomotion`,
`IBody`, `IVision` and `IIntention`
([SDK NextBotInterface.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotInterface.h)).
GMod's `server.dll` implements all four for `CLuaNextBot` (`CLuaLocomotion`,
`CLuaNextBotBody`, `CLuaNextBotVision`, `CLuaNextBotIntention`, all read
from its RTTI: [JM nextsoldier-engine-behaviors.md L268-L272](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L268-L272);
[layout.rs L12](../native/src/memory/layout.rs#L12)).
Lua sees them unevenly. The wiki pages cited here are not versioned, so they
are as read on 2026-11-17.

| Component | What Lua gets | Source |
|---|---|---|
| `ILocomotion` | **an object**, `CLuaLocomotion`, as `self.loco`: 40 methods | [Wiki CLuaLocomotion](https://wiki.facepunch.com/gmod/CLuaLocomotion) |
| `IBody` | **no object**. `NextBot:StartActivity`, `GetActivity`, `BodyMoveXY`, `Get`/`SetSolidMask`, and the `BodyUpdate` hook, all on the entity | [Wiki NextBot](https://wiki.facepunch.com/gmod/NextBot), [NEXTBOT:BodyUpdate](https://wiki.facepunch.com/gmod/NEXTBOT:BodyUpdate) |
| `IVision` | **no object**. `NextBot:IsAbleToSee`, `Get`/`SetFOV`, `Get`/`SetMaxVisionRange`, and the `OnEntitySight` / `OnEntitySightLost` hooks, all added in 2020.08.12. The interface is created on first use: "Using this function creates the nextbot vision interface which will cause a significant performance hit!" The hooks fire only after a vision function has been called | [Wiki NextBot:IsAbleToSee](https://wiki.facepunch.com/gmod/NextBot:IsAbleToSee), [NEXTBOT:OnEntitySight](https://wiki.facepunch.com/gmod/NEXTBOT:OnEntitySight) |
| `IIntention` | **no object**. One placeholder action, `CLuaBehaviour`, calls the `BehaveStart`/`BehaveUpdate` hooks and turns engine events into `NEXTBOT:On*` hooks | §1; [Wiki NEXTBOT:BehaveUpdate](https://wiki.facepunch.com/gmod/NEXTBOT:BehaveUpdate) |

So, yes: **GMod has no `CLuaBody` or `CLuaVision`**. The C++ classes are
in the binary, but only a handful of their methods reach Lua, flattened onto
the entity. What a Lua NextBot cannot reach at all:

- **From `IBody`** ([SDK NextBotBodyInterface.h L37-L130](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotBodyInterface.h#L37-L130)):
  head aim (`AimHeadTowards`, `IsHeadAimingOnTarget`, `IsHeadSteady`), eye
  position and view vector as the body defines them, posture (`SetDesiredPosture`,
  `IsPostureMobile`), arousal, and the hull queries (`GetHullWidth`,
  `GetCrouchHullHeight`, …).
- **From `IVision`** ([SDK NextBotVisionInterface.h L43-L109](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotVisionInterface.h#L43-L109)):
  the known-entity set (`CKnownEntity`, `GetPrimaryKnownThreat`, `GetKnown`,
  `GetClosestKnown`, `GetKnownCount`, `AddKnownEntity`, `ForgetEntity`), the
  recognize time, `IsLineOfSightClear`, `IsLookingAt`, `IsIgnored`, and
  `IsVisibleEntityNoticed`. `IsAbleToSee` answers yes or no for one entity,
  with no memory of what was seen before.

NextSoldier does not use any of GMod's vision surface (no calls to
`IsAbleToSee`, `SetFOV` or the sight hooks in `lua/`). It builds each
missing component itself:

| Missing in GMod | NextSoldier's own | Source |
|---|---|---|
| `IVision` with known entities | `CLuaNextBotVision` (Rust), `self.vision`: seen or heard, recognized after a reaction time, remembered, and ranked by danger; the contact pursued out of sight | [nextbot/known.rs](../native/src/nb_vision/known.rs), [nextbot/vision.rs](../native/src/nb_vision/nextbot_vision.rs) |
| `IVision::GetClosestKnown` | `vision::closest_known` (Rust) | [vision.rs L5-L20](../native/src/nb_vision/closest.rs#L5-L20) |
| `IBody::AimHeadTowards` | `body/look.rs` for bot players, run from `Upkeep`; `CLuaNextBotBody`'s attention (`self.body:Attend`, `Focus`) plus a client-side gaze for NPCs | [look.rs L1-L4](../native/src/nb_body/look.rs#L1-L4), [nextbot/body.rs](../native/src/nb_body/nextbot_body.rs) |
| `IBody` posture, aim and activity | base_nextbot2's `sv_body.lua`: hull, posture, animation; the soldier's `sv_aim.lua`: the upper body's aim and hold | [sv_body.lua L72-L92](../lua/entities/base_nextbot2/body/sv_body.lua#L72-L92), [sv_aim.lua L34-L78](../lua/entities/base_nextsoldier/sv_aim.lua#L34-L78) |
| `IIntention` statechart | the engine's own `Behavior`, through the binding (§1), or the Lua chart | [engine.rs L1-L8](../native/src/engine/binding.rs#L1-L8) |

Building vision in Lua avoids the lazily created interface, but the cost
moves to Lua traces instead (PERFORMANCE §1.2). The native alternative is now bound:
`actor.vision` is the engine's own `IVision`, its known-entity set scanned and
remembered in C++ at the bot's update rate (`GetPrimaryKnownThreat`,
`GetClosestKnown`, `GetKnown`, `GetKnownEntities`, `AddKnownEntity`,
`ForgetEntity`, the lines of sight), set on every bot by `base_nextbot2`'s
`Initialize` through `engine.Components`
([actor_bind.rs](../native/src/engine/actor_bind.rs)). As in the SDK, a heard entity
is a known one whose last known position has not been seen
(`HasLastKnownPositionBeenSeen`); `self.vision` does not yet feed its noises to
the engine's set (`AddKnownEntity`).

**`CLuaLocomotion` against `ILocomotion`.** Comparing the wiki's method list
with the SDK interface
([SDK NextBotLocomotionInterface.h L45-L215](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotLocomotionInterface.h#L45-L215)):

| | Methods |
|---|---|
| Exposed and used by NextSoldier | `SetStepHeight`, `SetJumpHeight`, `SetDeathDropHeight`, `SetGravity`, `SetDesiredSpeed`, `SetAcceleration`, `SetDeceleration`, `SetMaxYawRate` (all once, at spawn: [sv_locomotion.lua L51-L59](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L51-L59)); `Approach` ([L106](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L106)); `FaceTowards` ([L113](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L113)); `SetVelocity` (stopping its momentum during a climb, [L122](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L122)); `IsStuck` / `ClearStuck` ([L320-L324](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L320-L324)); `Jump`, `GetGravity` (a hop, [sv_jumps.lua L292-L295](../lua/entities/base_nextbot2/locomotion/sv_jumps.lua#L292-L295)); `IsOnGround`, `GetVelocity` ([sv_body.lua L57, L189](../lua/entities/base_nextbot2/body/sv_body.lua#L57); [sv_aim.lua L58](../lua/entities/base_nextsoldier/sv_aim.lua#L58)) |
| Exposed, not used | `JumpAcrossGap` (needs `ACT_JUMP` on the model: [Wiki](https://wiki.facepunch.com/gmod/CLuaLocomotion:JumpAcrossGap)); `IsUsingLadder`; `IsClimbingOrJumping`; `Set`/`GetClimbAllowed`, `Set`/`GetJumpGapsAllowed`, `Set`/`GetAvoidAllowed` (path-generation switches: [Wiki SetClimbAllowed](https://wiki.facepunch.com/gmod/CLuaLocomotion:SetClimbAllowed)); `IsAreaTraversable`; `GetGroundMotionVector`, `GetGroundNormal`, `GetCurrentAcceleration`, `IsAttemptingToMove`, `GetNextBot` |
| In `ILocomotion`, not exposed | `DriveTo`; `ClimbUpToLedge`, `IsClimbingUpToLedge`, `IsJumpingAcrossGap`, `IsScrambling`; `ClimbLadder`, `DescendLadder`, `IsAscendingOrDescendingLadder`; `Run`, `Walk`, `Stop`, `IsRunning`, `GetRunSpeed`, `GetWalkSpeed`, `SetSpeedLimit`; `GetGround`, `GetGroundSpeed`, `GetSpeed`, `GetMotionVector`, `GetFeet`; `SetDesiredLean`; `IsPotentiallyTraversable`, `HasPotentialGap`, `IsGap`, `IsEntityTraversable`, `GetTraversableSlopeLimit`; `GetStuckDuration`; `ShouldCollideWith`; the `OnLeaveGround` / `OnLandOnGround` callbacks as methods (GMod exposes them as `NEXTBOT` hooks) |

NextSoldier fills these gaps in Lua:

- **Ledges, gaps and ladders.** It runs them as **climbs**: parametric
  motions advanced on each `Think`, with velocity zeroed. They stand in for
  `ClimbUpToLedge` / `JumpAcrossGap`
  ([sv_locomotion.lua L388-L404](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L388-L404)).
  For ladders, GMod's locomotion "takes hold of a ladder a PathFollower
  reaches, and never moves up it", so NextSoldier climbs them itself
  ([ladder.lua L1-L5](../lua/nextbot2/locomotion/ladder.lua#L1-L5)).
- **Sprint jumps.** A gap wider than a seam, which a body makes only at a
  run (the last point of cp_steel), is a one-way nav link laid with its
  flight: `nav_gaps.SprintCandidates` finds the pairs a running jump
  crosses by `math.trajectory.Flight` (its run across, the least upward speed
  that lands it, refused above its jump), the mode sweeps the arc with its
  hull and links what is clear (sandcastle's `sv_nav.lua`
  `BridgeSprintJumps`), and `nav_gaps.Lay`/`SprintOf` keep each by its two
  areas ([nav_gaps.lua L191-L236](../lua/nextbot2/world/nav_gaps.lua#L191-L236),
  [leap.lua L93-L129](../lua/nextbot2/locomotion/leap.lua#L93-L129)). A bot
  whose run and jump make the flight flies it as a climb from its
  take-off, paying `SprintJumpCost`; spent, it holds and recharges rather
  than leap short; a class turns them off with `SprintJumps = false`
  ([sv_jumps.lua L31-L97](../lua/entities/base_nextbot2/locomotion/sv_jumps.lua#L31-L97)).
  Links are laid at a run of 300; a bot whose own run and jump fall short
  has the link priced impassable (`GetPathGenerator`), and the mode's other
  walkers (bot players, HL2 routes, its lanes) are refused it
  (`WS.NavLinkCrossable`), since only `base_nextbot2` flies the arc. Not
  yet tried on cp_steel itself: whether its last point's gap falls within
  `SPRINT_GAP_MAX` (320) and a 72-unit jump is unverified.
- **Traversability and gaps.** It answers these through the hull's clearance
  (`engine.HullClearance`) in the path cost, not through `IsPotentiallyTraversable`
  ([sv_locomotion.lua L486-L508](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L486-L508)).
- **Run and walk.** It sets the speed itself each update (`GetDesiredSpeed`,
  with the slowdown after a hard landing) rather than calling `Run` / `Walk`
  ([sv_main.lua L26-L38](../lua/entities/base_nextbot2/behavior/sv_main.lua#L26-L38)).
- **Bot players** get no `CLuaLocomotion` at all, because GMod has no
  `PlayerLocomotion`. Their feet are keys sent through `StartCommand` (§5
  table).

### 5.2 Two root behaviours: how L4D2's survivors do it

A L4D2 survivor bot runs two behaviour trees at once: what it is doing
(attack, heal, use an object) and where its legs take it (move on, stay
close, battle stations, regroup). NextLegs copies that idea (§1, §4). L4D2's
server source is not public. What follows comes from the NextBot SDK's own
design, from a crash trace Valve's tracker shows, and from the class layout
that the Improved Survivor Bots extension reconstructed and ran against the
game (§6.1).

![L4D2's SurvivorIntention holds m_behavior and a stack of legs Behaviors that primary actions push and pop; NextSoldier's intention holds a main Behavior and one legs tree; in both, events reach the primary then the legs, and queries take the first definitive answer in that order](img/two-roots.svg)

**1. The intention is built to hold several Behaviors.** The SDK says so in
`IIntention`'s own comment: "a container for one or more concurrent
Behaviors. The 'primary' Behavior is the FirstContainedResponder, and so
on"
([SDK NextBotIntentionInterface.h L63-L71](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotIntentionInterface.h#L63-L71)).
Nothing new is needed in the engine. Two mechanisms do the work:

- **Events fan out.** Every `INextBotEventResponder` event walks
  `FirstContainedResponder`, then `NextContainedResponder`, so each Behavior
  in turn gets every event
  ([SDK NextBotEventResponderInterface.h L120-L135](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotEventResponderInterface.h#L120-L135)).
- **Queries have an order.** `IIntention::ShouldHurry`, `ShouldRetreat`, and
  the rest ask each contained Behavior in the same order and return the first
  answer that is not `ANSWER_UNDEFINED`
  ([SDK NextBotIntentionInterface.h L95-L150](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotIntentionInterface.h#L95-L150)).
  The primary therefore wins any question both trees answer. Within one
  Behavior, the innermost action is asked first. The legs speak only where
  the primary has no opinion.

The stock macro `DECLARE_INTENTION_INTERFACE` gives a bot one Behavior and a
`NextContainedResponder` that returns `NULL`
([L19-L35](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotIntentionInterface.h#L19-L35)).
A second root is just a hand-written intention that answers that slot.

**2. `SurvivorIntention` answers it with a stack of legs.** As reconstructed,
it holds `m_behavior`, the primary (its root action is `SurvivorBehavior`),
and `m_behaviorLegsStack`: up to 16 legs Behaviors with a top index. It also
has a known-threats vector
([wrappers.h L611-L742](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/wrappers.h#L611-L742)).
The extension treats the stack's base as the next contained responder
([extension.cpp L405-L415](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/extension.cpp#L405-L415)).
The legs' own actions are `SurvivorLegsMoveOn`, `SurvivorLegsStayClose`,
`SurvivorLegsBattleStations` (and an `L4D1` variant), `SurvivorLegsRegroup`
and `SurvivorLegsWait`
([L1283-L1340](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/extension.cpp#L1283-L1340)).

**3. It updates both trees itself, on the player's schedule.** Valve's
tracker has a Linux crash trace that runs `SurvivorUseObject::Update`
← `Action<SurvivorBot>::InvokeUpdate` ← `SurvivorIntention::Update`
← `INextBot::Update` ← `SurvivorBot::Update`
← `NextBotPlayer<CTerrorPlayer>::PhysicsSimulate`
([Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)).
So the intention drives its Behaviors' actions directly. A player bot is
updated from its own `PhysicsSimulate`, and only when `BeginUpdate` gets
past the manager's budget. It is not updated at all once dead, if it is
dormant when dead
([SDK NextBotPlayer.h L577-L607](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Player/NextBotPlayer.h#L577-L607),
[NextBotInterface.cpp L97-L105](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotInterface.cpp#L97-L105)).
That is also why a NextSoldier player's actions are not updated while it is
dead (§6.1).

**4. Coordination is explicit, by pushing and popping legs.** The two trees
share one body, and the engine does not arbitrate between them: the legs
keep walking whatever the primary is doing. Improved Survivor Bots fixes
"bots would still move around while saving another survivor from Charger".
When the primary's `SurvivorDispatchEnemy` starts, it pushes a
`SurvivorLegsWait` onto the legs stack, and when it ends it pops that
Behavior off, which resumes the one beneath
([extension.cpp L1463-L1472, L2010-L2024](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/extension.cpp#L1463-L1472);
`PopLegsStack` calls `Resume` on the uncovered Behavior,
[wrappers.h L717-L741](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/wrappers.h#L717-L741)).
The legs also take commands: `SurvivorLegsWait` handles `OnCommandPause` and
`OnCommandResume`
([SurvivorLegsWait.h L61-L74](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/SurvivorLegsWait.h#L61-L74)).

**5. It is fragile from outside.** The extension's push indexes the stack
differently on Linux and Windows, and every push and pop is compiled out on
Windows because it "causes a server crash"
([wrappers.h L697-L715](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/wrappers.h#L697-L715);
[README](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/README.md)).
*Inference:* the reconstructed `[16][1]` layout is close to the real
container but not exact, and stack depth and ownership are where it
breaks.

**NextSoldier against it:**

| | L4D2 `SurvivorIntention` | NextSoldier |
|---|---|---|
| Where the second root lives | a hand-written intention answering `NextContainedResponder` | the same, by vtable swap: `soldier_next_contained` returns the legs tree after the main one ([main_nextsoldier.rs L81-L90](../native/src/nb_intention/main_nextbotplayer.rs#L81-L90)) |
| Legs | a **stack** of Behaviors, pushed and popped by primary actions | **one** tree (NextLegs). An order changes its actions, or suspends one for another inside it, so there is no stack of Behaviors to own |
| Who updates | `SurvivorIntention::Update`, both trees, on the player's schedule | a player's `soldier_update`, both shadows through `CLuaNextBotIntention::Update`, the main tree only unless paced ([L56-L79](../native/src/nb_intention/main_nextbotplayer.rs#L56-L79)); a `CLuaNextBot`'s `legs_update`, GMod's own `Update` then the legs, on the bot's schedule ([main_nextbot.rs L39-L52](../native/src/nb_intention/main_nextbot.rs#L39-L52)) |
| Events | primary, then legs | the same, on a player and on a `CLuaNextBot` alike: GMod's intention answers the next responder as the stock macro does, with `NULL` ([SDK L29](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotIntentionInterface.h#L29)), so a bot with legs gets a copy of its vtable whose `NextContainedResponder` answers them after the primary ([main_nextbot.rs L32-L37](../native/src/nb_intention/main_nextbot.rs#L32-L37)). Before it, the legs were updated from Lua and heard none of the engine's events |
| Queries | the intention asks primary, then legs | **the same**: `TacticalMonitor` asks the intention's `IContextualQuery` (`intention_answer`), which walks the primary then the legs, on a player and on a `CLuaNextBot` with legs alike; before, it asked only its own `Behavior`, so the legs never answered `ShouldRetreat`. *Unverified live:* the walk `dynamic_cast`s each Behavior, a player's allocated in Rust with the engine's vtables, so its RTTI |
| Arbitration of the body | explicit: push `LegsWait` | explicit through orders (`group_identity`), plus the separation push both trees read (`GroupPush`). A main-tree action that walks the body holds the legs for its duration (`Action.HoldsLegs`: `Taunt`, `TendBuildings`, `DeliverFlag`, `FetchFlag`): every legs action derives from `Legs`, whose family's responders (`action_registry.Responders`) are `OnLegsHold` and `OnLegsRelease`, so every legs action must answer both or is refused as it is made; `Legs` suspends for a `LegsWait` on `OnLegsHold`; the wait counts its holders, since an event reaches only the top of a stack, and is done when the last sends `OnLegsRelease`. L4D2's `DispatchEnemy` bug is why |

### What NextSoldier does that none of them does

- Runs scripted Lua actions **inside** the engine's real statechart rather
  than in a placeholder. As a result, engine query walks, suspend and resume,
  and event priorities apply to Lua code.
- Gives a GMod **bot player** a full NextBot behaviour tree. GMod gives it
  none ([JM … L50-L55](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L50-L55)).
- Runs two trees per soldier on GMod, which has no way to do it. This is
  L4D2's design, not a new one ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50); §5.2).
- Selects scenarios from data at run time rather than by `switch` on the
  game mode.
- Lets Lua author the actions themselves. L4D2's VScript can only command a
  bot from outside: `CommandABot` with `BOT_CMD_MOVE`, `ATTACK`, `RETREAT` or
  `RESET`, a command the Valve wiki says a bot may refuse even when it is
  valid ([VDC CommandABot](https://developer.valvesoftware.com/wiki/Left_4_Dead_2/Scripting/Script_Functions/CommandABot)).
  The largest script project on it, Left 4 Bots 2, drives survivors with
  per-bot think functions (`AddThinkToEnt`) and `CommandABot`, and notes
  that a frozen bot's command "will fail even though it still returns true"
  ([left4bots @ `4c5d803`, left4bots_ai.nut L1076](https://github.com/smilz0/left4bots/blob/4c5d803242fd142c77642631298e64d7e06c3473/root/scripts/vscripts/left4bots_ai.nut#L1076);
  [left4bots.nut L458](https://github.com/smilz0/left4bots/blob/4c5d803242fd142c77642631298e64d7e06c3473/root/scripts/vscripts/left4bots.nut#L458)).

### Where CTFBot is still ahead

- Every behaviour hook is native. A NextSoldier soldier's path cost and
  vision are the binary's too (`engine.ComputePath` prices a route by its
  spec, or by a pricer another binary registered, with no Lua for any link),
  but it still pays a Lua call for each Lua action per update, and for each
  scenario predicate per update. Only a class with its own `GetLinkCost`
  prices its links in Lua.
- Repath throttling and failure back-off, as covered in PERFORMANCE §1.3.
- Breadth of the tactical monitor. Of the queries, `SelectTargetPoint`,
  `IsPositionAllowed` and `SelectMoreDangerousThreat` are not wired.

## 6. Prior art: community work on NextBot

These are projects that patch, extend or reimplement NextBot. Most of them
use the same engine-side tricks as NextSoldier: detours, cloned vtables, and
offsets read from the binary. Each repository is pinned to the commit that
was read. Workshop and forum sources are cited as changelogs or comments, and
were read on 2026-11-18. A claim found only in a search summary, and not on
its page, is left out.

### 6.1 SourceMod extensions (TF2, L4D, L4D2, other Source games)

| Project | What it is | How it reaches NextBot | NextBot-relevant parts |
|---|---|---|---|
| **sigsegv-mvm** ([rafradek fork @ `3ec830c`](https://github.com/rafradek/sigsegv-mvm/tree/3ec830cdca755834a0fa69ff187cdde4a2591289); original [sigsegv-mvm](https://github.com/sigsegv-mvm/sigsegv-mvm)) | A large SourceMod extension of TF2 mods, mostly for MvM, each one switched by a `sig_*` convar | function detours (`DETOUR_DECL_MEMBER`) and direct vtable slot writes, found from symbols and RTTI | see the table below |
| **Actions** ([Vinillia/actions.ext @ `eb17018`](https://github.com/Vinillia/actions.ext/tree/eb170184c0db6f5e1e7c3a1548e55202ab28dd7c); [AlliedModders thread](https://forums.alliedmods.net/archive/index.php/t-336374.html)) | Lets SourcePawn hook any action's event handlers and create custom actions. Covers TF2, L4D and L4D2 (its `source/sdk/{tf2,l4d,l4d2}/nextbot/`) | **per-action vtable swap**: each hooked action gets copies of its two vtables (primary and `IContextualQuery`), sized from gamedata ([`processor/vtableswap.h`](https://github.com/Vinillia/actions.ext/blob/eb170184c0db6f5e1e7c3a1548e55202ab28dd7c/source/actions/processor/vtableswap.h)) | `OnActionCreated`, `OnActionDestroyed` and `OnActionTransition` forwards, every handler hookable, custom actions ([`actions.inc` L290-L315](https://github.com/Vinillia/actions.ext/blob/eb170184c0db6f5e1e7c3a1548e55202ab28dd7c/sourcemod/include/actions.inc#L290-L315)). **The closest relative of NextSoldier's binding (§3.2)**: same technique, but offsets come from gamedata instead of from RTTI read at load |
| **CBaseNPC** ([TF2-DMB/CBaseNPC @ `9b6b503`](https://github.com/TF2-DMB/CBaseNPC/tree/9b6b503bdd7ff3103bd9e7f519ad181e63f82d73); [AlliedModders thread](https://forums.alliedmods.net/showthread.php?p=2763133)) | A custom NPC entity (`base_npc`) on Valve's NextBot for TF2, with the brain written in SourcePawn | natives over the engine's own interfaces | `INextBot`, `ILocomotion`, `IBody`, `IVision` with `CKnownEntity`, `IIntention`, behaviours, `Path` and `ChasePath` ([`extension/natives/nextbot/`](https://github.com/TF2-DMB/CBaseNPC/tree/9b6b503bdd7ff3103bd9e7f519ad181e63f82d73/extension/natives/nextbot)). This is the body and vision surface GMod does not expose (§5.1). A closed report: crash on quit and on load ([issue #47](https://github.com/TF2-DMB/CBaseNPC/issues/47)) |
| **NavBot** ([caxanga334/NavBot @ `282356e`](https://github.com/caxanga334/NavBot/tree/282356ee1ffbf26425d7b8f3fbe3d2b8112978c3)) | A third-party player bot for TF2, Black Mesa, DoD:S, ZPS, Insurgency (MIC), HLDM:S and CS:S | **reimplements** NextBot's design (behaviour interface, decision queries, known entities) on a standalone port of Valve's nav mesh, so it does not depend on a game shipping NextBot ([`bot/interfaces/behavior.h`](https://github.com/caxanga334/NavBot/blob/282356ee1ffbf26425d7b8f3fbe3d2b8112978c3/extension/bot/interfaces/behavior.h)) | an A* search whose g and h costs are SourcePawn callbacks ([`nav_astar_search.inc`](https://github.com/caxanga334/NavBot/blob/282356ee1ffbf26425d7b8f3fbe3d2b8112978c3/scripting/include/navbot/nav_astar_search.inc)), the same shape as NextSoldier's Lua cost generator (PERFORMANCE §1.3) |
| **Improved Survivor Bots** ([justin-chellah @ `4331d6f`](https://github.com/justin-chellah/improved-survivor-bots/tree/4331d6ff589c608033f422a40623b02a41f2eb71)), L4D2, abandoned | Fixes and improves `SurvivorBot` behaviours | detours (`CDetour/`) over NextBot headers vendored from the SDK | It fixes bots that ignored nav attributes (`AVOID`, `STOP`, `JUMP`, `NO_JUMP`), and bots that "repeatedly move from left to right when they're unable to find a path". Its author warns that custom behaviours crash on Windows ([README](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/README.md)) |

**sigsegv-mvm's NextBot mods**, read from source:

| Mod (convar) | What it does | Mechanism | For NextSoldier |
|---|---|---|---|
| `AI:Prevent_Postmortem_Updates` (`sig_ai_prevent_postmortem_updates`) | "fix bugs caused by CTFBot AI Update functions being called after bots have died" | detours `Action<CTFBot>::OnKilled`: on the main action it answers `ChangeTo(CTFBotDead)` ([source](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/prevent_postmortem_updates.cpp)) | A near relative is open here. A NextSoldier player's actions are not updated while it is dead, but they pick up again after the respawn with nothing reset ([JM … L261-L262](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L261-L262)). Changing to a `Dead` action on `OnKilled`, as sigsegv-mvm does, would make the respawn start clean |
| `Perf:Squad_Escort_Optimize` (`sig_perf_squad_escort_optimize`) | "improve squad escort performance by reducing update frequency" | takes `CTFBotEscortSquadLeader::Update` off the manager's turn: it runs it from the bot's own think functions at +0.03, +0.06 and +0.09 s, with the movement buttons released, and puts back the manager's `m_bScheduledForNextTick` ([source](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/squad_escort_optimize.cpp#L42-L113)) | the same idea as `engine.SetManualUpdate` (§4): one tree run on a cadence the caller picks, instead of the manager's |
| `Etc:Nav_UpdateBlocked` (`sig_etc_nav_updateblocked`) | "make `CTFNavArea::UpdateBlocked` chain to `CNavArea::UpdateBlocked` instead of doing NOTHING" | writes one slot of `CTFNavArea`'s vtable, and restores it when disabled ([source](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/etc/nav_updateblocked.cpp#L41-L58)) | The war ran into stale blocked flags too: door areas stay `IsBlocked` after the door opens, so Lua clears them ([JM … L107-L109](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L107-L109)) |
| `AI:My_Nextbot` (`sig_ai_my_nextbot`) | A custom NPC NextBot on `CBotNPCArcher`, with its own body, locomotion and vision hooks | vtable hooks per component ([`npc_nextbot/`](https://github.com/rafradek/sigsegv-mvm/tree/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/npc_nextbot)) | It ports `PlayerBody`'s head aim (look-at priority, tracking timer, the `nb_head_aim_*` convars), much as `look.rs` does. It also adds **lag compensation** for NPC NextBots (`npc_nextbot_unlag`). NextSoldier's base has none (no lag-compensation code under `lua/`) |
| `nextboteventresponder_hooks` | a test record of which `INextBotEventResponder` events actually fire in TF2, and from where | comments, per event ([source L7-L39](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/nextboteventresponder_hooks.cpp#L7-L39)) | In TF2, `OnSound` and `OnSpokeConcept` never fire, and `OnLeaveGround`/`OnLandOnGround` do not reach actions. That fits NextSoldier routing `OnHeard` through `engine.Event` (§5). A checklist for wiring the rest |

### 6.2 Garry's Mod

| Project | What it is | Note on performance | Source |
|---|---|---|---|
| **DrGBase** | The NextBot base NextSoldier's base replaces; its names were kept as `nextsoldier.base` until `base_nextbot2` became the interface itself, and the catalogue was retired | changelog, 2025-06-15: "Optimized pathfinding." | [Workshop changelog](https://steamcommunity.com/sharedfiles/filedetails/changelog/1560118657?p=2) |
| **Terminator Nextbot** | A Lua NextBot on the coroutine model | its changelog adds coroutine yields inside nav searches ("More yields in findValidNavResult"), so a search spreads over ticks, and rewrites hearing for "Huge savings for hearing bots" | [Workshop changelog p5-p6](https://steamcommunity.com/sharedfiles/filedetails/changelog/2944078031?p=5) |
| **SB Advanced Nextbots** | A NextBot base with soldiers and an optional node-graph module | 2024-06-19: "Slightly optimized A* algorithm"; "Disabled visibility test in nearest node search because of big performance hit" | [Workshop changelog](https://steamcommunity.com/sharedfiles/filedetails/changelog/2148063174) |

### 6.3 What to take from them

1. **Death resets the tree** (sigsegv-mvm's postmortem fix). Done: a dead
   NextSoldier's trees are not updated (`main_nextsoldier`'s update returns
   while it is dead), and the mode ends both its trees at death and inserts
   them afresh at spawn (the war's `DischargeSoldier` and the bot class's
   `EndEnlistment` and `CreateEnlistment`, sandcastle's
   `sv_next_soldiers.lua` for `ns_soldier_add`); `engine.EndGroup` lets a
   bot player's group tree go as it does an NPC's legs.
2. **Check that a goal is on the mesh before searching**, and back off a
   failed repath. This is TF2's `ChasePath` fail timer, and it guards against the
   open-list drain of a goal it cannot reach (both PERFORMANCE §1.3). A `maxPathLength`
   would bound that drain too.
3. **Pace by cadence**: `engine.SetManualUpdate` already does this. sigsegv-mvm shows the
   same thing done for one costly action only.
4. **Event coverage**: the events nothing forwards are wired (above, "Events
   reaching actions"); the slots are held to CLuaBehaviour's overrides
   (`root.rs`), and an entity argument is pushed by its handle, the slot held
   to the binary too. Whether `OnMoveToSuccess`/`Failure` fire for GMod's
   PathFollower is unverified live.
5. **Lag compensation** for NPC soldiers that players shoot at, as
   `npc_nextbot_unlag` does.
6. **Binding robustness**: actions.ext reads its offsets from gamedata, and
   NextSoldier reads them from RTTI and refuses to bind if they don't match.
   Done for the offsets RTTI cannot check: every field of an `Action` the
   binding reads or writes goes through `ActionLayout` (`action_layout.rs`),
   the compiled offsets unless `data/nextsoldier/action_layout.json` moves
   them (a flat object: `query`, `behavior`, `parent`, `child`, `buried`,
   `covering`, `actor`, `event`, `started`, `suspended`, `size`), and the
   binding's own fields sit after `size`. A file that does not fit (unaligned,
   overlapping, past the size) refuses the binding with its reason. The entity
   fields are held to the binary statically: `IsAlive` read as
   `m_lifeState` (0x168) and `IsPlayer` as GMod's two player classes' vtables
   where both check out at bind (`reach.rs`), and every SendProp of
   `m_lifeState`/`m_iTeamNum` puts them there (`Image::send_prop_offsets`).
   `ILocomotion`'s 103 slots are named in `layout.rs` and held to the binary
   by the code of the recognisable ones; GMod has one virtual the SDK lacks,
   at 100. Linux's `server.so` is not checked: the binding is win64's.
