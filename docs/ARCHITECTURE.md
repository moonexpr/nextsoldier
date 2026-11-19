# NextSoldier architecture

This document describes the code as of commit `54282ac`: how NextSoldier sits
on Source's NextBot, how its memory is laid out, where Rust and Lua and C++
meet, what runs on which thread, and what runs every tick. The last part
compares it with GMod's own NextBot, the Source SDK 2013 `CTFBot`, and Left 4
Dead 2's bots.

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
  survivors' does (§6.2). The primary's root is the entity's own behaviour:
  as the bot initializes, an `Action` of ours, the one `ENT.Behavior` names
  in `action_registry`, replaces GMod's `CLuaBehaviour` (`engine.Adopt`,
  [engine.rs L981-L1034](../native/src/engine.rs#L981-L1034)). It keeps
  `CLuaBehaviour`'s handlers, so the `NEXTBOT` hooks (`OnInjured`,
  `OnKilled`, `OnContact`, ...) fire as on any GMod NextBot; everything else
  is the action's: its update (a NextBot's pace in `NextBot2`, the soldier's
  intention in `NextSoldier`) and the class's first behaviour, which it
  contains ([root.rs L1-L13](../native/src/root.rs#L1-L13);
  [sv_main.lua](../lua/entities/base_nextbot2/sv_main.lua#L1-L35)). No
  `BehaveStart` or `BehaveUpdate` runs. `CLuaNextBot::Spawn` resets the
  intention before it calls Lua's `Initialize`, so the root holds for the
  bot's life (read from `server.dll`: slot 22 calls the base `Spawn`, whose
  `INextBot::Reset` is `[rcx+0x2240]`'s slot 42, before `"Initialize"`). The
  legs, the second Behavior (`ENT.Legs`, `engine.InsertGroup`), give the
  intention a copy of its vtable whose `NextContainedResponder` answers them
  after the primary and whose `Update` runs GMod's own and then them: the
  engine's events reach both, its queries ask the primary first, and nothing
  in Lua updates them ([main_nextbot.rs](../native/src/behavior/main_nextbot.rs#L1-L83);
  [engine.rs L1261-L1298](../native/src/engine.rs#L1261-L1298)). A NextBot
  that adopts none keeps `CLuaBehaviour`, and the binding links our actions
  under it ([engine.rs L899-L955](../native/src/engine.rs#L899-L955)). The
  entity's Lua hooks keep running alongside: `Think` handles locomotion and
  senses, `BodyUpdate` the body
  ([base_nextbot2 init.lua L57-L107](../lua/entities/base_nextbot2/init.lua#L57-L107);
  [base_nextsoldier init.lua L61-L80](../lua/entities/base_nextsoldier/init.lua#L61-L80)).
- **A bot player** (`player.CreateNextSoldier`, a
  `NextBotPlayer<CGMOD_Player>`). Its plain `IIntention` gets a copied vtable.
  The copy owns an engine `Behavior` (the main tree), optionally a second one
  (NextLegs), and a head that turns in Rust
  ([main_nextsoldier.rs L1-L25](../native/src/behavior/main_nextsoldier.rs#L1-L25)).
- **A CLuaNextBotPlayer** (`nextsoldier.player`): that bot player run by a Lua
  class, as a `CLuaNextBot` is by its `ENT`. It is to
  `NextBotPlayer<CGMOD_Player>` what `CTFBot` is to `NextBotPlayer<CTFPlayer>`.
  It appears in the game as a regular player, and it is to replace the bot
  players the modes make and drive by hand. §1.1 says how far that has got.

The binary patches no engine code and writes no shared vtable. It changes one
child link on a NextBot, one vtable pointer on a player's intention, and one
vtable pointer on each component of a bot player that Lua puppets
([engine.rs L1-L9](../native/src/engine.rs#L1-L9);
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
with one mechanism: a class registered with `nextsoldier.player`, made by
`nextsoldier.player.Create`, whose user command the class builds.

**What is in place.**

| Part | What it does | Where |
|---|---|---|
| Classes | `Register(name, class)`, `Get(name)`: a class reads through to its `Base`, profile tables included. `Attach` copies the class into the player's entity table, where a player's own reads find it, then runs `Initialize` | [player.lua L50-L116](../lua/nextsoldier/player.lua#L50-L116) |
| Making one | `Create(class, botName)` asks the installed services' `CreateBot`: `player.CreateNextSoldier` where the binary is bound, else `player.CreateNextBot`, as the modes did | [player.lua L121-L127](../lua/nextsoldier/player.lua#L121-L127), [sh_init.lua L100-L110](../lua/nextsoldier/sh_init.lua#L100-L110) |
| A regular player | Its team, spawns, health, model, loadout and death stay the gamemode's. The module's hooks only tell the class (`OnSpawn`, `OnInjured`, `OnKilled`, `OnRemove`) and return nothing, so the gamemode's own run as for any player | [player.lua L136-L181](../lua/nextsoldier/player.lua#L136-L181) |
| `base_nextbot2`'s interface | As `base_nextbot2` now has it: its behaviour is the action `PLAYER.Behavior` names in `action_registry` (`NextBotPlayer`, which sets its pace each update and contains `InitialAction`, or a class's deriving from it), its legs `PLAYER.Legs`, a battery (`BatteryDefaults`, `IsExhausted`, `SpendBattery`, `RewardBattery`: exhausted, it walks and would rather retreat), the profile, its life, `Think`/`BodyUpdate`, `DebugStack`. Bound, its behaviour is the main tree's top; unbound, `Think` starts and updates it (`UpdateUnbound`), and `state.unbound` says why | [base_nextbot_player.lua L99-L193, L248-L264](../lua/nextsoldier/player/base_nextbot_player.lua#L99-L193) |
| Console commands | `RunCommand(text)`: the class's `OnCommand`, then `+`/`-` keys held, a player's own (`say`, `say_team`, `kill`, `use`, `impulse`), then `concommand.Run`. `nb_command` reaches it through its root | [base_nextbot_player.lua L317-L350](../lua/nextsoldier/player/base_nextbot_player.lua#L317-L350), [commands.lua](../lua/nextsoldier/player/commands.lua) |
| User commands | `SetUserCmd(fields)` parses a `usercmd` (refused whole when any field is not one) for the next tick. Otherwise `ComposeUserCmd` builds one from what its components were asked, at its root's pace. Held keys are added and `OnUserCmd` has the last word | [base_nextbot_player.lua L355-L427](../lua/nextsoldier/player/base_nextbot_player.lua#L355-L427), [usercmd.lua](../lua/nextsoldier/player/usercmd.lua) |
| Puppets | `engine.Puppet(ply, kind, table)` gives the bot player's `IBody` or `IVision` a copy of its vtable. Each slot the table defines gets a hook that calls it, under `hook::guard`; nil, a Lua error or a panic leaves the call to the component's own slot. The default puppets keep what the engine asks on `state.{loco, body, vision}`, which `ComposeUserCmd` reads. `actor.body` and `actor.vision` call through the same vtables, so they reach a puppet too | [puppet.rs L165-L264](../native/src/puppet.rs#L165-L264), [puppet_bind.rs L116-L165, L609-L668](../native/src/puppet_bind.rs#L116-L165), [puppets.lua](../lua/nextsoldier/player/puppets.lua) |

**What is verified, and what is not.** `IBody`'s and `IVision`'s puppet slots
are the SDK's as MSVC lays them out. A test holds them to `layout.rs`'s, which
`actor.rs` reads from the binary: `AimHeadTowards` (the entity overload at 49,
the vector one at 50), the head, activity, hull and mask slots, and vision's
range, field of view and line-of-sight slots. `IsIgnored` and
`IsVisibleEntityNoticed` are the two slots between `IsAbleToSee` and
`IsInFieldOfView`. `bind` also holds each class to its slot count.

`ILocomotion` is refused. The binary's has 103 slots and the SDK's 102, so
its order is not the SDK's, and
[gmod-player-bot.md](gmod-player-bot.md#what-is-not-known-yet-and-how-to-settle-it)
asks for it to be read and held by a test first. Until it is,
`engine.Puppet(ply, "locomotion", …)` refuses with that reason, and
`engine.puppet_refused.locomotion` carries it
([puppet.rs L72-L80](../native/src/puppet.rs#L72-L80),
[puppet_bind.rs L58-L87](../native/src/puppet_bind.rs#L58-L87)). The bot's
locomotion is then Lua's alone: its class's `Locomotion` puppet, called from
Lua, feeds its user command, but GMod's `PathFollower` cannot drive it through
the engine.

`Get{Locomotion,Body,Vision}Interface` are `layout.rs`'s `GET_BODY` and
`GET_VISION`; locomotion's, the slot before them, is inferred. No
CLuaNextBotPlayer has run on a live server. The Lua is tested over fakes
([JM tests/nextsoldier_player_test.lua](https://github.com/moonexpr/jaycemod/blob/main/tests/nextsoldier_player_test.lua)).

**What still drives bot players by hand.**

| Consumer | How it makes and drives them | What adopting it takes |
|---|---|---|
| The AI war's bots ([sandcastle `features/aiwar/sv_bots.lua` L155-L176, L520-L578](https://github.com/moonexpr/sandcastle/blob/dbd4664ac111ada864fc1dc7500f1e200c6e34dc/gamemodes/wetsands/gamemode/features/aiwar/sv_bots.lua#L155-L176); its soldier port, `sv_bot_soldier.lua`) | `player.CreateNextSoldier or player.CreateNextBot`, `group_identity.Give`, a paced engine tree (`EngineBehaviorFor(..., true)`), keys pressed by `Controller:Drive` from its own `StartCommand` | A class whose `InitialAction` (or `Behavior`) is the war's tree, whose `Legs` are `group_identity`'s, whose `OnUserCmd` or `ComposeUserCmd` is `Drive`, and whose `OnSpawn`/`OnKilled`/`OnInjured` take over its `PlayerSpawn`/`PlayerDeath`/`PlayerHurt` hooks. `bot_mimic` has to keep bypassing it |
| The ctfbot soldiers ([sandcastle `sv_next_soldiers.lua` L261-L287, L304-L319](https://github.com/moonexpr/sandcastle/blob/dbd4664ac111ada864fc1dc7500f1e200c6e34dc/gamemodes/wetsands/gamemode/sv_next_soldiers.lua#L261-L287)) | `player.CreateNextSoldier`, `engine.Insert` of `CTFBot.InitialAction`, `engine.Look` for the head, keys from `Soldier:Drive`, the wrench given on `PlayerSpawn` | A class whose `InitialAction` is the ctfbot tree, whose user command is `Drive`'s, and whose `OnSpawn` gives the wrench |
| Dev tools (jaycemod's `.devtools/bin/nextsoldier_engine_check.lua`, `nextsoldier_components_check.lua`; `sandcastle_dev`'s easylua) | Call `player.CreateNextSoldier` directly to probe the engine | Can stay as they are: they check the engine below the class |

Three constraints apply to every consumer that adopts it:
- **Its tree goes in under the class's root.** The root is the main tree's
  top, and a second `engine.Insert` on a NextSoldier is refused ("the bot
  already runs an action"). So the consumer's tree is its `InitialAction`, or
  a root of its own deriving from `NextBotPlayer` and named in `Behavior`.
- **One driver for the head.** `engine.Look` turns the head in `Upkeep`, while
  `ComposeUserCmd` sets the view angles from the body puppet's aim. A class
  that keeps `engine.Look` must leave the angles out of its user command.
- **Unbound, its tree does not run.** Without the binary only its root runs,
  from Lua; an `InitialAction` (an engine Action) does not. NextSoldier now
  requires the binary for the war, so this matters only to modes that fall
  back to plain bots.

**Where the host monorepo stands.** jaycemod's `addons/nextsoldier` pins
`97f94c6`. Its harness does not yet put `lua/includes/modules/` on the path,
so it cannot load a NextSoldier whose `sh_init.lua` requires `action_registry`;
the CLuaNextBotPlayer's tests pass with that path given (`LUA_PATH`). Many of
its other NextSoldier tests still name modules `main` has retired.

---

## 2. Memory layout

### 2.1 Engine objects we read and build

All offsets apply to GMod's **win64** `server.dll`. They were read from the
binary, not from headers ([layout.rs L1-L5](../native/src/layout.rs#L1-L5)).

| Object | Size | Fields we use | Source |
|---|---|---|---|
| `CLuaNextBot` | — | `INextBot` subobject at `+0x2240` | [layout.rs L49-L51](../native/src/layout.rs#L49-L51) |
| `NextBotPlayer<CGMOD_Player>` | — | `INextBot` at `+0x32C0` | [layout.rs L78](../native/src/layout.rs#L78) |
| `CLuaNextBotIntention` | — | its `Behavior*` at `+0x28`; `IContextualQuery` vtable at `+0x20` | [layout.rs L53-L57, L85](../native/src/layout.rs#L53-L57) |
| `INextBotComponent` (and our shadow of it) | 6 words (`0x30`) | vtable `+0`, update interval `f32 +0x0C`, bot `+0x10`, query vtable `+0x20`, behavior `+0x28` | [layout.rs L72-L87](../native/src/layout.rs#L72-L87) |
| `Behavior<CLuaNextBot>` | 14 words (`0x70`) | two vtables (`+0`, `+8`), root action `+0x10`, last actor `+0x48` | [layout.rs L66-L70](../native/src/layout.rs#L66-L70) |
| `Action<CLuaNextBot>` | `0x68` | see below | [layout.rs L123-L137](../native/src/layout.rs#L123-L137) |
| `CGlobalEntityList` | — | `CEntInfo[]` at `+8`, `0x20` per entry, entity pointer first | [layout.rs L89-L93](../native/src/layout.rs#L89-L93) |
| `CBaseEntity` | — | `m_iTeamNum` at `+0x2A4`; virtual slots 66 (`IsAlive`), 81 (`IsPlayer`), 132 (`EyePosition`), 133 (`EyeAngles`) | [layout.rs L42-L47](../native/src/layout.rs#L42-L47) |

`Action<CLuaNextBot>` as `#[repr(C)]`
([layout.rs L123-L137](../native/src/layout.rs#L123-L137)), with offsets
asserted in tests ([L155-L185](../native/src/layout.rs#L155-L185)), and our
`LuaAction` extending it
([layout.rs L139-L148](../native/src/layout.rs#L139-L148)):

![LuaAction in memory: the engine's Action<CLuaNextBot> is 0x68 bytes, its two vtables our clones, its links, pending event result and flags the engine's; LuaAction appends id (the slot of its Lua table), state (a native kind's own) and ended, 0x80 bytes in all](img/action-layout.svg)

`docs/img/action-layout.svg` is drawn from the offsets by
`.devtools/bin/draw_action_layout.py`; run it again when `layout.rs` changes.

The engine treats a `LuaAction*` as an `Action*` and never reads past
`0x68`. The hooks cast back to `LuaAction` only after checking, through
`ours()`, that the vtable is one of ours
([engine.rs L177-L186](../native/src/engine.rs#L177-L186)).

`ActionResult` (`0x18`) and `EventResult` (`0x20`) are returned through a
hidden pointer that the hook writes and returns
([layout.rs L104-L121](../native/src/layout.rs#L104-L121); e.g.
[engine.rs L471-L482](../native/src/engine.rs#L471-L482)).

**At run time.** `bind` checks the classes (by RTTI), the slot counts
(91 + 9 for `Action`, 46 for `IIntention`), both `INextBot` offsets, the
`+0x20` query offset, and the machine code of two getters
(`mov rax,[rcx+0x28]; ret` and `mov rax,[rcx+0x10]; ret`)
([engine.rs L1569-L1643](../native/src/engine.rs#L1569-L1643)). It **does not**
check `Action`'s own field offsets. Those are checked only against the one
build they were read from
([JM nextsoldier-engine-behaviors.md L232-L235](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L232-L235)).
`reach.rs` reads the virtual slots and the team field from the Lua glue's own
machine code, and refuses to bind if they have moved
([reach.rs L52-L82](../native/src/body/reach.rs#L52-L82)).

**What `actor.rs` checks in the code.** The components' slots (`actor.body`,
`actor.vision`, `actor.intention`) were read from `server.dll`'s code, not
from the SDK's headers, because MSVC reorders overloads (below). `actor::read`
checks the slot counts, then holds each slot whose meaning a GMod update could
move to what its machine code does
([actor.rs L18-L29, L64-L131](../native/src/actor.rs#L18-L29)). A check that
fails refuses only `Components` (`engine.componentsRefused`), not the
binding. Each slot's first 400 bytes are searched (`CODE_BYTES`).

| Check | Bytes (win64) | Where | What it proves |
|---|---|---|---|
| `COMPARES_TEAM_ANY` | `41 83 FE FE`, `cmp r14d, -2` | `IVision` slot 51 | 51 is the `GetClosestKnown` that takes a team (it compares with `TEAM_ANY`); the offline test also checks that 50, the filter overload, does not |
| entity overload calls its point twin | `call [reg+slot*8]` to the twin (`reach::calls_slot`) | `IVision` 61 → 64, 60 → 65, 64 → 65, 71 → 72 | which of each pair takes an entity: `IsAbleToSee`, `IsInFieldOfView` and `IsLookingAt` each build a point and call the other overload, never the reverse |
| `HANDLE_MASK`, `HANDLE_SERIAL` | `81 E1 FF 3F 00 00` (`and ecx, 0x3fff`), `C1 EA 0E` (`shr edx, 14`) | `CKnownEntity` slot 3, `GetEntity` | a known entity's handle keeps its index in its low 14 bits and its serial above them, as `actor::handle_index` decodes it |
| `RETURNS_POSITION` | `48 8D 41 0C C3`, `lea rax, [rcx + 0xc]; ret` | `CKnownEntity` slot 4 | the last known position is a field at `+0xC`, returned by address |
| `GETS_RANGE`, `SETS_RANGE` | `F3 0F 10 81 60 02 00 00 C3`, `F3 0F 11 89 60 02 00 00 C3` | `CLuaNextBotVision` slots 58 and 73 | a `CLuaNextBot`'s vision range is a float at `+0x260`, and 73 is the one slot `CLuaNextBotVision` adds: `SetMaxVisionRange` |
| `ALWAYS_YES` | `B0 01 C3`, `mov al, 1; ret` | `IBody` slot 52, `IsHeadSteady` | GMod's body never turns its head, so head aim is ours (`body::look`), not the engine's |

**Offline: the layout records.** Every slot and field above is also saved
per platform, with the binary it was read from (size and SHA-256), in
[`native/layout/linux64.json`](../native/layout/linux64.json) and
[`native/layout/win64.json`](../native/layout/win64.json). jaycemod's
`.devtools/bin/nextbot_layout.py` writes them and checks a new build against
them without running it:

    uv run --with capstone .devtools/bin/nextbot_layout.py read  SERVER_SO TF2_SERVER_SO SERVER_DLL --write DIR
    uv run --with capstone .devtools/bin/nextbot_layout.py check DIR SERVER_SO TF2_SERVER_SO SERVER_DLL

GMod's linux64 `server.so` has no C++ symbols, but it keeps its Itanium
RTTI, so each class's vtables are found the way `image.rs` finds them in
`server.dll`: name string, then typeinfo, then the tables that point at it
(`.devtools/bin/elf_vtables.py`). Its slots are named from TF2's linux64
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
another. jaycemod's `.devtools/bin/sdk_layout.py` compiles a probe of the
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

    uv run .devtools/bin/sdk_layout.py [--write addons/nextsoldier/native/layout]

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
| An adopted root (a `LuaAction` with `root_primary`'s vtable) in place of `CLuaBehaviour` | Rust `Box::into_raw`; the `CLuaBehaviour` it replaces is deleted at once through its own destructor (an unstarted one, or started with nothing under it) | the engine, as any `LuaAction`, when the bot's `Behavior` goes; at unload, the intention's own `Reset` (slot 42), which deletes the `Behavior` through our destructors and builds a `CLuaBehaviour` with the engine's allocator, the only one one may come from | [engine.rs L981-L1034](../native/src/engine.rs#L981-L1034), [L1799-L1851](../native/src/engine.rs#L1799-L1851) |
| `LuaAction` | Rust `Box::into_raw` | the engine, through our `destructor` hook in slot 0, which calls the engine's original destructor with `flags=0` and then drops the `Box` when `flags & 1` | [engine.rs L298-L321](../native/src/engine.rs#L298-L321), [L426-L446](../native/src/engine.rs#L426-L446) |
| A soldier's `Behavior` (`0x70`) and shadow intention (`0x30`) | Rust `Box<[u64]>` leaked to a raw pointer | `release_tree`: the engine's `~Behavior` (which ends and deletes its actions), then the `Box` is rebuilt and dropped | [engine.rs L98-L112](../native/src/engine.rs#L98-L112), [L858-L867](../native/src/engine.rs#L858-L867) |
| Cloned vtables (`primary`, `query`, one pair per native kind, the player intention) | `Box<[usize]>` in the `Binding` | never; they live as long as the module. `gmod13_close` first deletes every live action and restores every swapped intention | [engine.rs L1659-L1712](../native/src/engine.rs#L1659-L1712), [L1805-L1851](../native/src/engine.rs#L1805-L1851) |
| Reason and name strings the engine keeps by pointer | `Box::leak(CString)` in an intern map | **never** (by design). A reason built from a changing value grows without bound | [engine.rs L146-L164](../native/src/engine.rs#L146-L164); [JM … L256](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L256) |
| An action's Lua table and its `me` | the Lua registry table `nextsoldier.engine.actions`, at `[id*2]` and `[id*2+1]` | set to nil by the destructor hook; `id` goes back on a free list | [engine.rs L274-L297](../native/src/engine.rs#L274-L297), [L431-L441](../native/src/engine.rs#L431-L441) |
| A puppet's vtable (a copy of `ILocomotion`'s, `IBody`'s or `IVision`'s, hooks in the slots its table defines) | `Box<[usize]>` in its entry, keyed by the component's address | `release`: the component's own vtable pointer is put back first, on `engine.Unpuppet`, `EntityRemoved`, its destructor (slot 0, hooked) or unload | [puppet_bind.rs L456-L509](../native/src/puppet_bind.rs#L456-L509) |
| A puppet's Lua table and its player | the Lua registry table `nextsoldier.engine.puppets`, at `[id*2]` and `[id*2+1]` | set to nil by `release` | [puppet_bind.rs L22, L471-L487](../native/src/puppet_bind.rs#L471-L487) |
| `nextsoldier.body.attention`, compiled scenarios | foundation userdata (`userdata::push`) | Lua's GC | [attention_bind.rs L46-L54](../native/src/body/attention_bind.rs#L46-L54) |

Every action table also gets `_engine_action`, the address stored as a Lua
number, plus three C closures (`QueryBelow`, `GetActionBuriedUnderMe`,
`IsSuspended`). Before any of those uses the address, it is checked against
`Binding.live` (a `HashSet<*mut LuaAction>`), so a stale table reads nil
instead of freed memory
([engine.rs L208-L242](../native/src/engine.rs#L208-L242)).

### 2.3 The binding's state

There is one global, `static mut BINDING: Option<Binding>`, and
`binding()` hands out `&'static mut` to it
([engine.rs L138-L144](../native/src/engine.rs#L138-L144)). It holds:

- `live: HashSet<*mut LuaAction>`, plus `next_id` and the `free_ids` free list
- `soldiers: HashMap<usize, Soldier>`, keyed by the **address of the player's
  intention** ([main_nextsoldier.rs L29-L39](../native/src/behavior/main_nextsoldier.rs#L29-L39))
- `bot_groups: HashMap<usize, Tree>`, keyed by the **address of the
  `CLuaNextBot`**. It is cleared on `EntityRemoved`, so a new bot allocated at
  the same address starts without the old tree
  ([engine.rs L869-L896](../native/src/engine.rs#L869-L896))
- `puppets`: the components' own vtables as read at bind time (or why there are
  none to puppet with), and the puppeted components by address
  ([puppet_bind.rs L24-L64](../native/src/puppet_bind.rs#L24-L64))
- the vtable addresses read at bind time and `reasons: HashMap<Vec<u8>, &'static CStr>`

A `Soldier` holds `head: Option<Head>`. A `Head` is a `Look` (its sources as
a `Vec`, a log `VecDeque` capped at 32 that fills only while watched) plus
the head's own clock ([look.rs L96, L127-L138](../native/src/body/look.rs#L127-L138)).
`Attention` keeps its requests in a `Vec` and scans it linearly
([attention.rs L39-L120](../native/src/body/attention.rs#L39-L120)).

### 2.4 Lua side

Each soldier's state is one table, `self.state` (`self.NS` is the same
table), with one subtable per component (`body`, `intention`, `life`,
`loco`, `senses`, `net`, `cache`, and `debug`, the engine stack's view),
built in base_nextbot2's
[init.lua L57-L97](../lua/entities/base_nextbot2/init.lua#L57-L97), the
soldier's `intention` and its body's weapons and aim in base_nextsoldier's
([init.lua L23-L57](../lua/entities/base_nextsoldier/init.lua#L23-L57)).
`Reset` rebuilds `life`, `loco` and `senses` for each life
([L116-L122](../lua/entities/base_nextbot2/init.lua#L116-L122)). Every repath
allocates a new GMod `PathFollower`
([sv_locomotion.lua L211](../lua/entities/base_nextbot2/sv_locomotion.lua#L211)).
Vision builds a new `seen` table on every look
([sv_vision.lua L276](../lua/entities/base_nextbot2/sv_vision.lua#L276)).
One process-wide combatant list is rebuilt at most once a second
([sv_vision.lua L70-L80](../lua/entities/base_nextbot2/sv_vision.lua#L70-L80)).

---

## 3. FFI

### 3.1 Three boundaries

| Boundary | ABI | Direction | Where |
|---|---|---|---|
| GMod module entry | `extern "C-unwind"` `gmod13_open` / `gmod13_close` | GMod → Rust | [engine.rs L1752-L1851](../native/src/engine.rs#L1752-L1851); [unbound.rs](../native/src/unbound.rs#L22-L45) |
| Lua C functions (`nextsoldier.engine.*`, chart methods, the native kinds' constructors) | `extern "C-unwind" fn(L) -> c_int` | Lua → Rust | e.g. [engine.rs L918](../native/src/engine.rs#L918) |
| Engine virtual calls into our cloned vtables | `extern "win64"` | C++ → Rust | [engine.rs L424-L610](../native/src/engine.rs#L424-L610), [main_nextsoldier.rs L49-L159](../native/src/behavior/main_nextsoldier.rs#L49-L159) |
| Rust → engine virtuals (`GetIntention`, `EyePosition`, `IsAlive`, `OnCommandString`, the `Behavior`'s query, `CLuaNextBotIntention::Update`, the destructors, `SetEyeAngles`) | `transmute` of a slot or a function address to `extern "win64" fn` | Rust → C++ | [engine.rs L742-L748](../native/src/engine.rs#L742-L748), [L796-L832](../native/src/engine.rs#L796-L832), [L1127-L1140](../native/src/engine.rs#L1127-L1140) |
| Stock Lua (tests) | `luaopen_nextsoldier`, which installs nothing in the engine | Lua → Rust | [lib.rs L28-L47](../native/src/lib.rs#L28-L47) |

The Lua C API comes from foundation (`foundation::lua::api()`, a table of
function pointers). Its resolution fails loudly at open
([lib.rs L35](../native/src/lib.rs#L35); commit `cba9203`).

### 3.2 Finding the engine without symbols

`server.dll` exports no symbols. `bind` does this instead:

1. It maps the loaded module (`GetModuleHandleA("server.dll")`) and takes
   `SizeOfImage` from the PE header
   ([engine.rs L1558-L1566](../native/src/engine.rs#L1558-L1566)).
2. It scans the non-executable sections in one pass per layer: type
   descriptors named `.?AV…`, then complete object locators that point back
   at themselves, then the pointers to those locators. Each vtable starts 8
   bytes after such a pointer
   ([image.rs L116-L170](../native/src/image.rs#L116-L170)).
3. It reads slots until the first entry that does not point into code
   ([image.rs L208-L218](../native/src/image.rs#L208-L218)).
4. It finds functions that no vtable holds, such as `SetEyeAngles`, by
   searching Lua's method tables for the name string, following the entry to
   the C glue, and decoding its `call rel32`s and `call [reg+slot*8]`s
   ([image.rs L191-L205](../native/src/image.rs#L191-L205);
   [reach.rs L16-L82](../native/src/body/reach.rs#L16-L82)).

`bind` then builds absolute copies of the engine's `Action` vtable and
overrides 11 slots with Lua-calling hooks
([engine.rs L1682-L1709](../native/src/engine.rs#L1682-L1709)). Each native
kind (`TacticalMonitor`, `ScenarioMonitor`, `NextLegs`) gets its own copy that
overrides only what it answers
([engine.rs L1664-L1681](../native/src/engine.rs#L1664-L1681)). The player
intention copy overrides 5 slots
([main_nextsoldier.rs L19-L25](../native/src/behavior/main_nextsoldier.rs#L19-L25)).

### 3.3 Calling Lua from the engine: `hook`

Every Lua-backed hook goes through `hook()`
([engine.rs L334-L358](../native/src/engine.rs#L334-L358)):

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
hook is a `pcall` ([engine.rs L7-L8](../native/src/engine.rs#L7-L8)). The
result goes through **`Outcome`**, a closed enum that makes
`ChangeTo`/`SuspendFor` without an action, and unknown kinds, impossible
([outcome.rs L39-L58](../native/src/outcome.rs#L39-L58)). It is decoded in
one place and written to the engine's struct in one place
([engine.rs L360-L384](../native/src/engine.rs#L360-L384)).

**Events from Lua** (`engine.Event`) travel through the engine's own
`INextBot::OnCommandString`, using a private marker string. The event's
arguments stay on the Lua stack, and `on_command_string` pushes them for each
action that has the hook. As a result the engine's own priorities and
pending-result logic apply ([engine.rs L1150-L1166](../native/src/engine.rs#L1150-L1166),
[L569-L593](../native/src/engine.rs#L569-L593)).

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
  ([hook.rs L50-L65](../native/src/hook.rs#L50-L65)), a `catch_unwind`: a
  panic answers as if the hook were undefined (`Continue`, no action, an
  undefined answer), Lua's stack is put back (`engine::guarded`,
  [engine.rs L186-L198](../native/src/engine.rs#L186-L198)), and the message
  is kept for `engine.Panics()` (each "hook: message", at most 32, then a
  count). Nothing unwinds into the engine's frames. Two limits: a panic
  midway leaves what it had changed changed (a destructor that panics after
  the engine's own has run still frees nothing more), and `catch_unwind` is
  safe here only because a hook enters Lua through `pcall` alone, so a Lua
  error never unwinds through a guarded frame. A destructor's own part (the
  soldier's, the legs') is guarded apart, so the engine's destructor still
  runs after a panic in ours.
- **Refusing to bind.** Any mismatch returns `Err(String)` from `bind`, and
  the result is published as `nextsoldier.engine.refused`. Nothing is
  written to the engine ([engine.rs L1787-L1790](../native/src/engine.rs#L1787-L1790)).

### 3.5 Unload and lifetime hazards

- **`changelevel` and module unload.** `gmod13_close` puts back every
  swapped player intention vtable. It then deletes the top-most live
  actions of ours (parent not ours, not covered), collected a round at a
  time, through the engine's destructor until none is left. Engine `Action`s therefore never point at
  unloaded code ([engine.rs L1816-L1875](../native/src/engine.rs#L1816-L1875)).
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
  ([root.rs L41-L71](../native/src/root.rs#L41-L71);
  [engine.rs L1606-L1614](../native/src/engine.rs#L1606-L1614)). Never adopt
  from inside the bot's `NEXTBOT` hooks or a `CLuaBehaviour`'s `BehaveStart` and `BehaveUpdate`:
  they run on the root `Adopt` deletes.
- **A player removed.** `EntityRemoved` ends the actions while the player is
  still whole. If `~INextBot` gets there first, `soldier_destructor` clears
  `Behavior.actor` (`+0x48`) so that `~Behavior` deletes without calling
  `OnEnd` on a half-destroyed player
  ([main_nextsoldier.rs L142-L159](../native/src/behavior/main_nextsoldier.rs#L142-L159)).
- **Unchecked downcast.** `entity_at` calls Lua's `EntIndex`, then reads
  `gEntList` directly: `entity_list + 8 + index * 0x20`
  ([engine.rs L730-L740](../native/src/engine.rs#L730-L740)). The pointer is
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
`IIntention::Update` ([shared.lua L3-L4](../lua/entities/base_nextbot2/shared.lua#L3-L4)). A scramble
(ledge climb, vault, ladder) is a parametric motion `at(t)` advanced on every
`Think` ([sv_locomotion.lua L110-L123](../lua/entities/base_nextbot2/sv_locomotion.lua#L110-L123)).

**Re-entrancy.** A hook calls Lua, and that Lua can call
`nextsoldier.engine.*` (`Insert`, `Event`, `Query`), which reaches the
binding again. `binding()` is a shared `&'static Binding`; what changes in it
(the live actions, ids, interned reasons, adopted roots, the roster, the
soldiers, the legs, the event in flight) is behind a `Cell` or `RefCell`
([engine.rs L45-L88](../native/src/engine.rs#L45-L88)), borrowed between calls
into Lua or the engine and never across one: `soldier_update` copies its
trees' pointers out, then runs them, and looks its group up again after its
main tree's Lua ([main_nextsoldier.rs](../native/src/behavior/main_nextsoldier.rs));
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
([main_nextsoldier.rs L75-L90](../native/src/behavior/main_nextsoldier.rs#L75-L90)).

**Pacing.** `engine.Pace` removes a soldier's main tree from the engine's
schedule. `engine.Update(soldier, dt)` then runs it when the hosting mode
chooses, for example the AI war while it has a field
([engine.rs L1244-L1259](../native/src/engine.rs#L1244-L1259);
[action.lua L99-L108](../lua/nextsoldier/behavior/action.lua#L99-L108)).

---

## 5. Hot surfaces

"Tick" means a server tick: 66 per second, a 15 ms budget on the dev server
([JM ns-performance-baseline.md L9](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L9)).
"Update" means the NextBot manager's scheduled update. It runs at
`nb_update_frequency` (0.1 s by default) and is spread across ticks under a
`nb_update_framelimit` budget
([SDK NextBotManager.cpp L24-L26, L331-L384, L416-L456](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotManager.cpp#L24-L26)).
About 9 updates per second per tree were observed on GMod
([JM nextsoldier-engine-behaviors.md L149-L151](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L149-L151)).

### 5.1 Every tick, per soldier

| Surface | Language | Work | Source |
|---|---|---|---|
| `soldier_upkeep` (bot players with a head) | Rust | `IsAlive` (virtual), `EyePosition` (virtual), `Look::upkeep`, `EyeAngles`, and `SetEyeAngles` if the angles changed. When a friend look is due, `teammates()` too (below) | [main_nextsoldier.rs L92-L129](../native/src/behavior/main_nextsoldier.rs#L92-L129) |
| `ENT:Think` → `Loco:Update` | Lua | a scramble step, *or* `path:Update(bot)` (GMod's `PathFollower`), within 0.5 s of the intention's last request; `ClimbPathLadder`'s look-ahead; `FaceTowards` the visible enemy. `NextThink(CurTime())` makes it every tick | [init.lua L198-L211](../lua/entities/base_nextbot2/init.lua#L198-L211), [sv_locomotion.lua L93-L108](../lua/entities/base_nextbot2/sv_locomotion.lua#L93-L108) |
| `ENT:Think` → `Senses:Update` | Lua | a timer check every tick; the work runs every 0.2 s (`attention:Focus`, a linear scan in Rust) | [sv_vision.lua L136-L151](../lua/entities/base_nextbot2/sv_vision.lua#L136-L151) |
| `ENT:BodyUpdate` → `Body:Update` | Lua | `RefreshCache` (compares the model string), `Aim` (vision estimate, the hand's pan), activity selection, `BodyMoveXY` / `FrameAdvance` | [sv_body.lua L72-L92](../lua/entities/base_nextbot2/sv_body.lua#L72-L92), [shared.lua L183-L185](../lua/entities/base_nextbot2/shared.lua#L183-L185) |

### 5.2 Every update, per soldier

| Surface | Language | Cost shape | Source |
|---|---|---|---|
| `soldier_update`: separation | Rust → C++ | `teammates()` reads this tick's roster: the live players of `gEntList`'s 128 slots, with up to 3 virtual calls each (`IsPlayer`, `IsAlive`, `EyePosition`), walked **once a tick for every soldier**, the first time a tick asks, then filtered by team per soldier. A tick is told by the bots' upkeep, which the engine runs once a tick for every bot: the first soldier seen again begins the next. Before, the walk ran once per soldier per call, O(N·128) per manager cycle | [main_nextsoldier.rs L61-L68](../native/src/behavior/main_nextsoldier.rs#L61-L68), [engine.rs L842-L860](../native/src/engine.rs#L842-L860), [roster.rs](../native/src/roster.rs#L1-L60) |
| Each running Lua action's `Update` | Rust → Lua | one `hook()` per action in the active chain: about 4 Lua API calls (its error handler one registry lookup, cached at load), then a `pcall`. `decode` reads 4 fields from the result table and interns a reason if it has one | [engine.rs L334-L384](../native/src/engine.rs#L334-L384) |
| `TacticalMonitor::Update` | Rust | the engine's `ShouldRetreat` query walk, which calls **every** action's `ShouldRetreat` hook from the inside out (one `hook()` each) | [monitor_nextsoldier_tactical.rs L91-L115](../native/src/behavior/monitor_nextsoldier_tactical.rs#L91-L115), [engine.rs L608-L610](../native/src/engine.rs#L608-L610) |
| `ScenarioMonitor::Update` | Rust → Lua | runs its config's `choose(me)` (Lua: a place, or nil), then each interrupt's `when(me)` (Lua) in order. The choice is made again only every `rechoose` seconds (1 s by default; the first wait phased by action id, so a wave does not choose on one tick); the interrupts are asked every update, a flag picked up being heard at once. So O(interrupts) Lua calls per update, and one chooser call a second. It was O(scenarios + interrupts) on every update. The chooser is plain: no scenario registry is NextSoldier's (CTFBot's `Choose`; the war's `wartactics.scenarios`, Lua) | [monitor_nextsoldier_scenario.rs](../native/src/behavior/monitor_nextsoldier_scenario.rs) |
| `NextSoldier:Update` (its root) → `Intention:Update` (Lua-run NPCs) | Lua | `Senses:Scan` (below), choose a stage, then `ChasePath` / `FollowPath` / `FaceTowards`, then an attack (`LineOfFire`: one `TraceHull`) | [sv_intention.lua L48-L82](../lua/entities/base_nextsoldier/sv_intention.lua#L48-L82), [sv_weapons.lua L126-L132](../lua/entities/base_nextsoldier/sv_weapons.lua#L126-L132) |
| `Senses:Scan` → `VisionUpdate` (every 0.2 to 1 s, by urgency) | Lua | for every combatant on the map: a distance check, `Disposition`, `TestPVS`, and then **up to 2 `util.TraceLine`s** for what its PVS holds (each bot's scan and look-round phased by entity index over eighths of their interval, so a wave does not scan on one tick). That is O(N·M) traces per 0.2 s, where M counts every player, NPC and NextBot. The combatant list itself is an `ents.Iterator()` sweep over all entities, at most once a second | [sv_vision.lua L53-L74, L153-L162, L180-L224](../lua/entities/base_nextbot2/sv_vision.lua#L53-L74) |

### 5.3 Repathing: what can recompute often

Every path is computed **synchronously** with GMod's `PathFollower:Compute`,
which is A* on the calling thread ([Wiki `PathFollower:Compute`](https://wiki.facepunch.com/gmod/PathFollower:Compute)).
In the engine that is `NavAreaBuildPath`
([SDK NextBotPath.h L321](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotPath.h#L321)).
For **every area-to-area edge it expands**, it calls the Lua cost
generator, and that generator:

1. asks the host's clearance whether the body fits `area`, and then the link
   (`clearance:Area`, `clearance:Link`). Those checks are hull traces in the
   gamemode, cached across repaths since jaycemod `59af16ac`
   ([JM combat-repath-optimization.md L5-L20](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/combat-repath-optimization.md#L5-L20))
2. calls `ComputeAdjacentConnectionHeightChange` and `OnComputePath`, the
   class hook
3. returns `costSoFar + length + extra`

([sv_locomotion.lua L405-L433](../lua/entities/base_nextbot2/sv_locomotion.lua#L405-L433)).
`GetPathGenerator` builds two new closures and asks the host for a clearance
object **on every repath**
([sv_locomotion.lua L135-L138](../lua/entities/base_nextbot2/sv_locomotion.lua#L135-L138)).
A one-second stall on combat repaths was reported in the AI war's bot-player
navigator, which uses the same shape. It has not been profiled since the
cache was added
([JM combat-repath-optimization.md L3-L20](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/combat-repath-optimization.md#L3-L20)).
Measured before the native binding, the Lua route search cost 0.2 to 4.3 ms
per tick and was the largest demand-driven cost. With LuaJIT's default
limits, each expansion cost about 100 µs live against 4 µs offline
([JM ns-performance-baseline.md L24-L31, L545-L547](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L24-L31)).

`Loco:Plan` decides when to repath, by `Pursuit.Decide`, which answers
keep, retune or plan
([sv_locomotion.lua L182-L218](../lua/entities/base_nextbot2/sv_locomotion.lua#L182-L218);
[pursuit.lua L99-L125](../lua/nextsoldier/locomotion/pursuit.lua#L99-L125)). The checks run in this order, and
the first that holds decides:

| Trigger | Condition | How often it can fire | Notes |
|---|---|---|---|
| Failed lately | the last `Compute` found no way, its wait not out, and the goal not moved away | holds: **no compute** | the wait is `0.005 × distance` seconds, TF2's `ChasePath` back-off ([SDK NextBotChasePath.h L250](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L250)), capped at 2 s (`FAIL_WAIT_MAX`, ours: a follow goal across the map would else be held for many seconds) ([pursuit.lua L19-L24, L87-L91](../lua/nextsoldier/locomotion/pursuit.lua#L19-L24)). A goal moved away (below) is computed at once, so a new order is not held. A scramble or `Move`'s stuck branch clears the wait through `Loco:Repath()` ([L125-L131, L244-L251](../lua/entities/base_nextbot2/sv_locomotion.lua#L125-L131)) |
| No valid path | `not path:IsValid()` | once per reached goal, finished scramble ([sv_jumps.lua L107](../lua/entities/base_nextbot2/sv_jumps.lua#L107)), stuck, or wait out | an unreachable goal now costs one compute per wait, not one per call; `Move` answers "unreachable" while the held path is invalid |
| Mode changed | `mode ~= self.mode` | only for a goal moved away | the same goal by another tool is **retuned**, not computed: the path's lookahead and goal tolerance are set to the new mode's, since the follower reads both in `Update`, not in `Compute`. *Verified* in the SDK (`m_goalTolerance` only in `IsAtGoal`, `m_minLookAheadRange` only in `CheckProgress`, both from `PathFollower::Update`: [SDK NextBotPathFollow.cpp L253, L469-L475](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotPathFollow.cpp#L253)) and in GMod's x64 `server.dll` (Steam build 25375525, file version 2026.09.16): the Lua setters write `+0x56e8` (tolerance) and, through the SDK virtual, `+0x5678` (lookahead), whose constructor defaults are the SDK's 25 and -1; every instruction in `.text` addressing either offset is in the constructor, the Lua getters and setter, or the two readers `CheckProgress` and `IsAtGoal`, none of them in `PathFollower:Compute` (`0x1801af760`) or the path build it calls (`0x1801ae0c0`). Alternating `ChasePath` and `FollowPath`/`PrecisePath` on one goal (two actions, or the base intention's CHASE and AVOID stages, which `Ranges.Stage` separates with no hysteresis: [intention.lua L29-L33](../lua/nextsoldier/behavior/intention.lua#L29-L33)) no longer recomputes on each call |
| Too young | `path:GetAge() < mode.repathInterval` | holds: **no compute** | chase 0.5 s, TF2's `ChasePath` minimum interval ([SDK NextBotChasePath.h L185, L232-L234](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L185)); follow and precise 0 |
| Goal moved away | `moved > max(repathDistance, repathShare × distance)` | chase at most every 0.5 s | the chase threshold is 32 u or a third of the distance, TF2's tolerance ([SDK L115-L127](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L115-L127)); follow 64 u, precise 8 u. The chase goal is the **led** point `at + velocity × min(d/speed, 0.5)` ([pursuit.lua L79-L86](../lua/nextsoldier/locomotion/pursuit.lua#L79-L86)), which moves more than 32 u between 0.1 s updates on a running target: before the interval it recomputed **on every update** |
| Aged | `path:GetAge() > mode.repathAge × ageScale` | chase every 0.5 to 0.61 s, follow every 2 to 2.44 s, precise never | `ageScale` is the bot's own, 1 to 1.25 by entity index (`Pursuit.AgeScale`), so a wave does not repath on one update; matches TF2's cadence for the war's bots: a route is planned again every 1 to 2 s ([JM … L132-L134](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L132-L134)) |

Repaths are also bounded by the **update** rate, not the tick rate, because
`Plan` runs from the intention or from an engine action, while `Think` only
follows the existing path. A valid partial path from a failed `Compute` is
followed while the wait holds. Ages are not yet jittered (§7.4 #10), so
soldiers that began a chase together still repath together. **Hidden
per-tick work:** the chase/approach decision in `Loco:Chase` runs a
`TraceHull` (`Clear`) on every call made inside 150 u
([sv_locomotion.lua L257-L287](../lua/entities/base_nextbot2/sv_locomotion.lua#L257-L287)),
and an out-of-range lead point costs a `navmesh.GetNearestNavArea`
([L285](../lua/entities/base_nextbot2/sv_locomotion.lua#L285)).

### 5.4 Spikes, not steady cost

- **Binding**: one linear scan of `server.dll`'s data sections per layer
  (3 passes), plus a scan of the method tables for each Lua method name, once
  per map load ([image.rs L116-L170](../native/src/image.rs#L116-L170)).
- **Respawn waves** in the AI war cost 80 to 200 ms in one tick, measured
  when soldiers were DrGBase entities
  ([JM ns-performance-baseline.md L29, L101-L104](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L101-L104)).
  That has not been measured again on `base_nextsoldier`.
- **`gmod13_close`** collects every tree's top action in one pass over
  `live` and deletes them, rounding until none is left (one round in
  practice): O(n) in live actions at unload. It was a linear search of `live`
  for each top, O(n²)
  ([engine.rs L1852-L1872](../native/src/engine.rs#L1852-L1872)).

### 5.5 Not yet measured

The cost per update of engine-run trees against the Lua chart, real soldiers
at scale, and many bots at once
([JM … L265](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L265)).
The baseline above predates the native binding and the DrGBase replacement.
Its JIT-capacity finding (LuaJIT defaults made the server's Lua 2 to 5 times
slower) applies to every Lua surface listed here
([JM ns-performance-baseline.md L89-L92](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L89-L92)).

---

## 6. Comparison: NextSoldier, GMod NextBot, SDK 2013 CTFBot, L4D2

| | **NextSoldier** | **GMod NextBot (`base_nextbot`)** | **SDK 2013 `CTFBot`** | **L4D2 (survivors, Infected)** |
|---|---|---|---|---|
| Entity | `CLuaNextBot` (`base_nextsoldier`), or a `NextBotPlayer<CGMOD_Player>` with a swapped intention ([main_nextsoldier.rs L161-L208](../native/src/behavior/main_nextsoldier.rs#L161-L208)) | `CLuaNextBot`. Player bots via `player.CreateNextBot` are driven only through `StartCommand` ([Wiki `player.CreateNextBot`](https://wiki.facepunch.com/gmod/player.CreateNextBot)) | `NextBotPlayer<CTFPlayer>` ([SDK tf_bot.h L53](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/tf_bot.h#L53)) | Survivor bots are `NextBotPlayer<CTerrorPlayer>` ([Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)); the horde, Specials and Bosses are NextBot actors on the same four components ([Booth p28, p38](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=28)) |
| Behaviour model | the engine's own `Behavior`/`Action` stack (on win64 with the binary), with Lua or native actions. Otherwise a Lua port of `NextBotBehavior.h` (`generator.state_chart`) | one placeholder action, `CLuaBehaviour`, calling `BehaveUpdate`, which by default resumes a `RunBehaviour` **coroutine** ([JM … L20-L25](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L20-L25); [Wiki NEXTBOT:RunBehaviour](https://wiki.facepunch.com/gmod/NEXTBOT:RunBehaviour), [NEXTBOT:BehaveUpdate](https://wiki.facepunch.com/gmod/NEXTBOT:BehaveUpdate)) | C++ `Action<CTFBot>` tree: `CTFBotTacticalMonitor` > `CTFBotScenarioMonitor` > the scenario's action ([SDK tf_bot_tactical_monitor.cpp](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_tactical_monitor.cpp), [tf_bot_scenario_monitor.cpp L92](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_scenario_monitor.cpp#L92)) | C++ Actions, the same engine as the SDK's: "Intention: Contains and manages a system of concurrent Behaviors (HFSM+Stack)" ([Booth p38](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=38)); `Continue`, `ChangeTo`, `SuspendFor`, `Done` with a reason string ([Booth p40](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=40)) |
| Coroutines | none ([shared.lua L3-L4](../lua/entities/base_nextbot2/shared.lua#L3-L4)) | yes, by default | none | none: an Action's `OnStart`, `Update`, `OnEnd`, `OnSuspend`, `OnResume` ([Booth p39](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=39)) |
| Tactical monitor | native port with retreat (from the `ShouldRetreat` walk) and command suspension. Health, ammo, sentries, teleporters and buffs are not ported ([monitor_nextsoldier_tactical.rs L1-L5](../native/src/behavior/monitor_nextsoldier_tactical.rs#L1-L5)) | — | full: seek-and-destroy, retreat, reload-in-cover, buff items, health/ammo, sentries, teleporters, squads, nav prerequisites ([SDK tf_bot_tactical_monitor.cpp L178-L418](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_tactical_monitor.cpp#L178)) | no TF2-style monitor; the survivors' Main tree does "Primary decision making, attention, target selection and attack" ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)) |
| Scenario selection | a plain chooser its config gives (`choose(me)` → a place, `monitors[place]` → a behaviour), once a second; the war's data-driven registry (`wartactics.scenarios`, Lua) answers as one. Interrupts are Lua predicates | — | hard-coded on the game mode in `DesiredScenarioAndClassAction` ([SDK tf_bot_scenario_monitor.cpp L92](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_scenario_monitor.cpp#L92)) | per bot, none; the **AI Director** decides what the map holds: population by the Active Area Set, flow distance, and adaptive pacing on the survivors' estimated intensity ([Booth p59, p58, p79](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=59)) |
| Events reaching actions | from the engine: `OnInjured` (without the `CTakeDamageInfo`), `OnStuck`, `OnCommandString`, `OnMoveToSuccess`, `OnMoveToFailure` (its reason), `OnPickUp`, `OnDrop` (the entities, by their handles: [engine.rs L692-L700](../native/src/engine.rs#L692-L700)). The other GMod `NEXTBOT` events reach them through the mode, which forwards each with its damage and NextSoldier's meaning (sent natively too, they would arrive twice); `OnWeaponFired` and `OnSound` are left to the host's rate limit. Any name, from Lua, via `engine.Event` ([engine.rs L1367](../native/src/engine.rs#L1367)) | `CLuaBehaviour` maps twelve engine events to Lua hooks ([JM … L20-L22](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L20-L22)) | every `INextBotEventResponder` event, typed ([SDK NextBotEventResponderInterface.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotEventResponderInterface.h)) | all, typed; e.g. `OnMoveToSuccess`, `OnStuck`, `OnContact`, `OnSight`, `OnSound`, `OnPickUp` ([Booth p43](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=43)), the innermost Action first, then buried, then parent ([Booth p42](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=42)) |
| Queries | `ShouldHurry`, `ShouldRetreat` wired. Any name via `engine.Query` (innermost out) ([engine.rs L1231-L1242](../native/src/engine.rs#L1231-L1242)) | none exposed | the full `IContextualQuery` ([SDK NextBotContextualQueryInterface.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotContextualQueryInterface.h)) | `SelectMoreDangerousThreat`, `ShouldPickUp`, `ShouldHurry`, `IsHindrance` ([Booth p45](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=45)); "Allows concurrent Behaviors to coordinate" ([Booth p44](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=44)) |
| Parallel trees | yes: NextLegs beside the main tree, L4D2-style, with events forwarded ([JM … L182-L200](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L182-L200)) | no | no (one `Behavior` per intention) | **yes**, its origin: "Two concurrent Behavior systems: Main and Legs … Legs: Slaved to Main, responsible for staying near team" ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)); the legs a stack of Behaviors (§6.2) |
| Locomotion | GMod's `NextBotGroundLocomotion` (`self.loco`) for NPCs. Bot players get keys from `player_body` through `StartCommand`, because GMod has no `PlayerLocomotion` ([JM … L93-L97](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L93-L97)). Ladders, ledges, vaults and rappels are scripted motions | `NextBotGroundLocomotion` (`self.loco`), which has ladder climbing in the SDK ([NextBotGroundLocomotion.h L57-L60](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotGroundLocomotion.h#L57-L60)); NextSoldier climbs ladders itself rather than leave them to it ([ladder.lua L1-L5](../lua/nextsoldier/locomotion/ladder.lua#L1-L5)) | `CTFBotLocomotion` on `PlayerLocomotion`, driven by player input ([SDK NextBotPlayerLocomotion.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Player/NextBotPlayerLocomotion.h)) | "Reactive Path Following" for all actors: a look-ahead point and local obstacle avoidance; algorithmic climbing by a series of hull traces, picking from dozens of motion-captured climbs ([Booth p14, p28, p29, p36](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)) |
| Path search | engine A* (`PathFollower:Compute`), synchronous, with a **Lua cost callback per expanded edge** plus host hull clearance | the same API; the cost callback is optional ([Wiki](https://wiki.facepunch.com/gmod/PathFollower:Compute)) | the same `NavAreaBuildPath`, synchronous, with a **C++** `CTFBotPathCost` ([SDK tf_bot.h L905](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/tf_bot.h#L905)); path stored inline, at most 256 segments ([NextBotPath.h L591-L592](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotPath.h#L591-L592)) | A* through the nav mesh; no path optimization, since it has a "Nontrivial CPU cost at path build time" and "Paths are recomputed often" ([Booth p12, p13](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=12)) |
| Repath policy | three modes (chase 32 u or a third of the distance / 0.5 s, follow 64 u / 2 s, precise 8 u / never), each bot's age limit scaled 1 to 1.25; a chase's minimum interval of 0.5 s, a failure back-off of `0.005 × distance` (at most 2 s), a path retuned when only the mode changes (§5.3) | whatever the script does | `ChasePath`: 0.5 s minimum, tolerance `0.33 × distance`, failure back-off `0.005 × range` ([SDK NextBotChasePath.h L115-L250](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L115-L250)) | "(Re)pathing is cheap" under reactive following, at the price that it "Can avoid off path too much, requiring repath" ([Booth p14](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)); its intervals are not public |
| Group movement | boids separation in Rust (`GroupPush`), squad orders and rooms in NextLegs ([locomotion.rs](../native/src/locomotion.rs#L13-L41)) | — | squads and formation waits in the tactical monitor ([SDK … L364](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/behavior/tf_bot_tactical_monitor.cpp#L364)) | local avoidance "Superposes well with mob flocking behavior" ([Booth p14](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)); the survivors' Legs keep them near the team ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)); a survivor far out of place "is teleported near the team when no human is looking at it" ([Booth p49](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=49)) |
| Vision | Lua, every 0.2 s, over all combatants with up to 2 traces each. Recognition 0.1 s, memory 30 s ([sv_vision.lua L53-L66](../lua/entities/base_nextbot2/sv_vision.lua#L53-L66)) | no Lua object. Four `NextBot` methods (`IsAbleToSee`, `Get`/`SetFOV`, `Get`/`SetMaxVisionRange`) and two hooks (`OnEntitySight`, `OnEntitySightLost`); the first vision call creates the vision interface, which the wiki warns is a significant performance hit (§6.1) | `IVision::Update` every `0.5 × MinRecognizeTime`; `CTFBotVision` rescans every 0.9 to 1.1 s and refreshes its NPC list every 3 to 4 s ([SDK NextBotVisionInterface.cpp L547-L561](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotVisionInterface.cpp#L547-L561), [tf_bot_vision.cpp L26-L31, L104-L108](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/tf/bot/tf_bot_vision.cpp#L26-L31)) | the Vision component "Maintains recognized set of entities" ([Booth p38](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=38)); the nav mesh answers "Is area X potentially visible by area Y?" ([Booth p57](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=57)), which the Director uses for the areas any survivor might see ([Booth p60](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=60)) |
| Head aim | bot players: `PlayerBody::AimHeadTowards` priority rules ported to Rust and run every tick from `Upkeep`, with no Lua involved. NPCs: attention picks the focus and clients turn the head ([look.rs L1-L4](../native/src/body/look.rs#L1-L4); [sv_vision.lua L5-L9](../lua/entities/base_nextbot2/sv_vision.lua#L5-L9)) | none: no Lua body object, so no `AimHeadTowards` (§6.1) | `PlayerBody::AimHeadTowards` with BORING…CRITICAL priorities and settle/steady convars ([SDK NextBotPlayerBody.cpp L18-L21, L375](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Player/NextBotPlayerBody.cpp#L375)) | part of Main's "attention" ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50)); its mechanism is not public |
| Update scheduling | the engine's manager for engine trees, or Lua-paced (`engine.Pace`). Lua `Think`/`BodyUpdate` every tick | the engine's manager calls `BehaveUpdate`; `Think` is up to the script | `NextBotManager`: `Upkeep` every tick, `Update` round-robin at `nb_update_frequency` within a frame budget ([SDK NextBotManager.cpp L308-L456](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotManager.cpp#L308-L456)) | a survivor bot from its own `PhysicsSimulate`, its intention running both trees (§6.2, [Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)); population bounded by area: "Allows for hundreds of enemies using a small set of reused entities" ([Booth p59](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=59)), wanderers kept as a count per area until it enters the active set ([Booth p66](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=66)) |
| Debugging | the engine's own stack (`engine.Stack`), `LOOK_AT` lines in the engine's format, path reports when watched | `nb_debug` on engine parts | `nb_debug` categories, `DevMsg` on repath and fail | reason strings "invaluable for realtime debug output" ([Booth p40](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=40)); `nb_debug` |
| Platforms | binding: win64 only. Linux loads unbound, so the Lua chart is the fallback ([unbound.rs L1-L7](../native/src/unbound.rs#L1-L7)) | all GMod servers | compiled in | compiled in (Windows and Linux servers; the trace above is `server_srv.so`, [Source-1-Games #8331](https://github.com/ValveSoftware/Source-1-Games/issues/8331)) |
| Robustness to engine updates | checks RTTI, slot counts and code bytes at bind; refuses rather than corrupts ([engine.rs L1569-L1643](../native/src/engine.rs#L1569-L1643)) | n/a | n/a | n/a |
| Tests | Rust unit tests for each model and layout; the binary-reading tests are opt-in, and the LuaJIT harness lives in the host repo | — | — | "Automated stress testing with 4 SurvivorBots and accelerated game time" ([Booth p47](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=47)) |

### 6.1 GMod's Lua surface: `CLuaLocomotion`, and no body or vision object

A NextBot in the SDK is four components behind `INextBot`: `ILocomotion`,
`IBody`, `IVision` and `IIntention`
([SDK NextBotInterface.h](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotInterface.h)).
GMod's `server.dll` implements all four for `CLuaNextBot` (`CLuaLocomotion`,
`CLuaNextBotBody`, `CLuaNextBotVision`, `CLuaNextBotIntention`, all read
from its RTTI: [JM nextsoldier-engine-behaviors.md L268-L272](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L268-L272);
[layout.rs L12](../native/src/layout.rs#L12)).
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
| `IVision` with known entities | `nextsoldier.senses.vision`: seen or heard, recognized after a reaction time, remembered, and ranked by danger; the contact pursued out of sight. `ENT:VisionUpdate` traces for it | [sv_vision.lua L1-L3, L302-L346](../lua/entities/base_nextbot2/sv_vision.lua#L302-L346) |
| `IVision::GetClosestKnown` | `vision::closest_known` (Rust) | [vision.rs L5-L20](../native/src/vision.rs#L5-L20) |
| `IBody::AimHeadTowards` | `body/look.rs` for bot players, run from `Upkeep`; `nextsoldier.body.attention` plus a client-side gaze for NPCs | [look.rs L1-L4](../native/src/body/look.rs#L1-L4), [sv_vision.lua L5-L17](../lua/entities/base_nextbot2/sv_vision.lua#L5-L17) |
| `IBody` posture, aim and activity | base_nextbot2's `sv_body.lua`: hull, posture, animation; the soldier's `sv_aim.lua`: the upper body's aim and hold | [sv_body.lua L72-L92](../lua/entities/base_nextbot2/sv_body.lua#L72-L92), [sv_aim.lua L34-L78](../lua/entities/base_nextsoldier/sv_aim.lua#L34-L78) |
| `IIntention` statechart | the engine's own `Behavior`, through the binding (§1), or the Lua chart | [engine.rs L1-L8](../native/src/engine.rs#L1-L8) |

Building vision in Lua avoids the lazily created interface, but the cost
moves to Lua traces instead (§5.2). The native alternative is now bound:
`actor.vision` is the engine's own `IVision`, its known-entity set scanned and
remembered in C++ at the bot's update rate (`GetPrimaryKnownThreat`,
`GetClosestKnown`, `GetKnown`, `GetKnownEntities`, `AddKnownEntity`,
`ForgetEntity`, the lines of sight), set on every bot by `base_nextbot2`'s
`Initialize` through `engine.Components`
([actor_bind.rs](../native/src/actor_bind.rs)). As in the SDK, a heard entity
is a known one whose last known position has not been seen
(`HasLastKnownPositionBeenSeen`); `senses` does not yet feed its noises to
the engine's set (`AddKnownEntity`).

**`CLuaLocomotion` against `ILocomotion`.** Comparing the wiki's method list
with the SDK interface
([SDK NextBotLocomotionInterface.h L45-L215](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotLocomotionInterface.h#L45-L215)):

| | Methods |
|---|---|
| Exposed and used by NextSoldier | `SetStepHeight`, `SetJumpHeight`, `SetDeathDropHeight`, `SetGravity`, `SetDesiredSpeed`, `SetAcceleration`, `SetDeceleration`, `SetMaxYawRate` (all once, at spawn: [sv_locomotion.lua L47-L59](../lua/entities/base_nextbot2/sv_locomotion.lua#L47-L59)); `Approach` ([L102](../lua/entities/base_nextbot2/sv_locomotion.lua#L102)); `FaceTowards` ([L107](../lua/entities/base_nextbot2/sv_locomotion.lua#L107)); `SetVelocity` (stopping its momentum during a scramble, [L116](../lua/entities/base_nextbot2/sv_locomotion.lua#L116)); `IsStuck` / `ClearStuck` ([L244-L248](../lua/entities/base_nextbot2/sv_locomotion.lua#L244-L248)); `Jump`, `GetGravity` (a hop, [sv_jumps.lua L281-L283](../lua/entities/base_nextbot2/sv_jumps.lua#L281-L283)); `IsOnGround`, `GetVelocity` ([sv_body.lua L57, L189](../lua/entities/base_nextbot2/sv_body.lua#L57); [sv_aim.lua L58](../lua/entities/base_nextsoldier/sv_aim.lua#L58)) |
| Exposed, not used | `JumpAcrossGap` (needs `ACT_JUMP` on the model: [Wiki](https://wiki.facepunch.com/gmod/CLuaLocomotion:JumpAcrossGap)); `IsUsingLadder`; `IsClimbingOrJumping`; `Set`/`GetClimbAllowed`, `Set`/`GetJumpGapsAllowed`, `Set`/`GetAvoidAllowed` (path-generation switches: [Wiki SetClimbAllowed](https://wiki.facepunch.com/gmod/CLuaLocomotion:SetClimbAllowed)); `IsAreaTraversable`; `GetGroundMotionVector`, `GetGroundNormal`, `GetCurrentAcceleration`, `IsAttemptingToMove`, `GetNextBot` |
| In `ILocomotion`, not exposed | `DriveTo`; `ClimbUpToLedge`, `IsClimbingUpToLedge`, `IsJumpingAcrossGap`, `IsScrambling`; `ClimbLadder`, `DescendLadder`, `IsAscendingOrDescendingLadder`; `Run`, `Walk`, `Stop`, `IsRunning`, `GetRunSpeed`, `GetWalkSpeed`, `SetSpeedLimit`; `GetGround`, `GetGroundSpeed`, `GetSpeed`, `GetMotionVector`, `GetFeet`; `SetDesiredLean`; `IsPotentiallyTraversable`, `HasPotentialGap`, `IsGap`, `IsEntityTraversable`, `GetTraversableSlopeLimit`; `GetStuckDuration`; `ShouldCollideWith`; the `OnLeaveGround` / `OnLandOnGround` callbacks as methods (GMod exposes them as `NEXTBOT` hooks) |

NextSoldier fills these gaps in Lua:

- **Ledges, gaps and ladders.** It runs them as **scrambles**: parametric
  motions advanced on each `Think`, with velocity zeroed. They stand in for
  `ClimbUpToLedge` / `JumpAcrossGap`
  ([sv_locomotion.lua L307-L322](../lua/entities/base_nextbot2/sv_locomotion.lua#L307-L322)).
  For ladders, GMod's locomotion "takes hold of a ladder a PathFollower
  reaches, and never moves up it", so NextSoldier climbs them itself
  ([ladder.lua L1-L5](../lua/nextsoldier/locomotion/ladder.lua#L1-L5)).
- **Sprint jumps.** A gap wider than a seam, which a body makes only at a
  run (the last point of cp_steel), is a one-way nav link laid with its
  flight: `nav_gaps.SprintCandidates` finds the pairs a running jump
  crosses by `leap.SprintFlight` (its run across, the least upward speed
  that lands it, refused above its jump), the mode sweeps the arc with its
  hull and links what is clear (sandcastle's `sv_nav.lua`
  `BridgeSprintJumps`), and `nav_gaps.Lay`/`SprintOf` keep each by its two
  areas ([nav_gaps.lua L191-L236](../lua/nextsoldier/world/nav_gaps.lua#L191-L236),
  [leap.lua L93-L129](../lua/nextsoldier/locomotion/leap.lua#L93-L129)). A bot
  whose run and jump make the flight flies it as a scramble from its
  take-off, paying `SprintJumpCost`; spent, it holds and recharges rather
  than leap short; a class turns them off with `SprintJumps = false`
  ([sv_jumps.lua L33-L86](../lua/entities/base_nextbot2/sv_jumps.lua#L33-L86)).
  Links are laid at a run of 300; a bot whose own run and jump fall short
  has the link priced impassable (`GetPathGenerator`), and the mode's other
  walkers (bot players, HL2 routes, its lanes) are refused it
  (`WS.NavLinkCrossable`), since only `base_nextbot2` flies the arc. Not
  yet tried on cp_steel itself: whether its last point's gap falls within
  `SPRINT_GAP_MAX` (320) and a 72-unit jump is unverified.
- **Traversability and gaps.** It answers these through the host's clearance
  traces in the path cost, not through `IsPotentiallyTraversable`
  ([sv_locomotion.lua L398-L433](../lua/entities/base_nextbot2/sv_locomotion.lua#L398-L433)).
- **Run and walk.** It sets the speed itself each update (`CalcDesiredSpeed`,
  with the slowdown after a hard landing) rather than calling `Run` / `Walk`
  ([sv_main.lua L27-L33](../lua/entities/base_nextbot2/sv_main.lua#L27-L33)).
- **Bot players** get no `CLuaLocomotion` at all, because GMod has no
  `PlayerLocomotion`. Their feet are keys sent through `StartCommand` (§6
  table).

### 6.2 Two root behaviours: how L4D2's survivors do it

A L4D2 survivor bot runs two behaviour trees at once: what it is doing
(attack, heal, use an object) and where its legs take it (move on, stay
close, battle stations, regroup). NextLegs copies that idea (§1, §4). L4D2's
server source is not public. What follows comes from the NextBot SDK's own
design, from a crash trace Valve's tracker shows, and from the class layout
that the Improved Survivor Bots extension reconstructed and ran against the
game (§7.1).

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
dead (§7.1).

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
| Where the second root lives | a hand-written intention answering `NextContainedResponder` | the same, by vtable swap: `soldier_next_contained` returns the legs tree after the main one ([main_nextsoldier.rs L81-L90](../native/src/behavior/main_nextsoldier.rs#L81-L90)) |
| Legs | a **stack** of Behaviors, pushed and popped by primary actions | **one** tree (NextLegs). An order changes its actions, or suspends one for another inside it, so there is no stack of Behaviors to own |
| Who updates | `SurvivorIntention::Update`, both trees, on the player's schedule | a player's `soldier_update`, both shadows through `CLuaNextBotIntention::Update`, the main tree only unless paced ([L56-L79](../native/src/behavior/main_nextsoldier.rs#L56-L79)); a `CLuaNextBot`'s `legs_update`, GMod's own `Update` then the legs, on the bot's schedule ([main_nextbot.rs L39-L52](../native/src/behavior/main_nextbot.rs#L39-L52)) |
| Events | primary, then legs | the same, on a player and on a `CLuaNextBot` alike: GMod's intention answers the next responder as the stock macro does, with `NULL` ([SDK L29](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotIntentionInterface.h#L29)), so a bot with legs gets a copy of its vtable whose `NextContainedResponder` answers them after the primary ([main_nextbot.rs L32-L37](../native/src/behavior/main_nextbot.rs#L32-L37)). Before it, the legs were updated from Lua and heard none of the engine's events |
| Queries | the intention asks primary, then legs | **the same**: `TacticalMonitor` asks the intention's `IContextualQuery` (`intention_answer`), which walks the primary then the legs, on a player and on a `CLuaNextBot` with legs alike; before, it asked only its own `Behavior`, so the legs never answered `ShouldRetreat`. *Unverified live:* the walk `dynamic_cast`s each Behavior, a player's allocated in Rust with the engine's vtables, so its RTTI |
| Arbitration of the body | explicit: push `LegsWait` | explicit through orders (`group_identity`), plus the separation push both trees read (`GroupPush`). A main-tree action that walks the body holds the legs for its duration (`Action.HoldsLegs`: `Taunt`, `TendBuildings`, `DeliverFlag`, `FetchFlag`): every legs action derives from `Legs`, which suspends for a `LegsWait` on `OnLegsHold`; the wait counts its holders, since an event reaches only the top of a stack, and is done when the last sends `OnLegsRelease`. L4D2's `DispatchEnemy` bug is why |

### What NextSoldier does that none of them does

- Runs scripted Lua actions **inside** the engine's real statechart rather
  than in a placeholder. As a result, engine query walks, suspend and resume,
  and event priorities apply to Lua code.
- Gives a GMod **bot player** a full NextBot behaviour tree. GMod gives it
  none ([JM … L50-L55](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L50-L55)).
- Runs two trees per soldier on GMod, which has no way to do it. This is
  L4D2's design, not a new one ([Booth p50](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=50); §6.2).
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

- Everything is native: path cost, vision and every behaviour hook. A
  NextSoldier soldier pays a Lua call per expanded edge, per action per
  update, and per scenario predicate per update.
- Repath throttling and failure back-off, as covered in §5.3.
- Vision cadence: about 1 s with jitter in CTFBot, against 0.2 s with up to
  2 traces per combatant here.
- Breadth of the tactical monitor, and the typed `CKnownEntity` that the two
  remaining queries need.

### What L4D2 does that matters for many agents

- **Population by area, not by entity.** The Director keeps an Active Area
  Set around the survivors and "creates/destroys population as the AAS moves
  through the environment", which "Allows for hundreds of enemies using a
  small set of reused entities" ([Booth p59](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=59)). Wanderers are
  only "a simple count (N) in each area" until their area enters the set, and
  are deleted back into the count when it leaves ([p66](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=66)). An agent
  nobody can reach costs nothing. NextSoldier's war keeps every soldier live;
  despawning out of the set, or freezing soldiers whose area no player or
  enemy can potentially see, is the same trade.
- **Cheap repaths by design.** Reactive following makes "(Re)pathing
  cheap" and leaves smoothing to a look-ahead point and local avoidance
  ([p14](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=14)), and the talk skips path optimization because paths
  "are recomputed often" ([p13](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=13)). NextSoldier's repath is costly
  for another reason, the Lua cost callback per expanded link (§5.3), so
  L4D2's rule holds only once the cost model is native.
- **Visibility from the nav mesh.** "Is area X potentially visible by area
  Y?" ([p57](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=57)) is the question §7.4's techniques #2 and #3 put
  before a trace.
- **Two trees that coordinate through queries.** The contextual queries
  exist to let "concurrent Behaviors … coordinate" ([p44](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=44)).
  NextSoldier's `TacticalMonitor` asks only its own tree (§6.2).

---

## 7. Prior art: community work on NextBot

These are projects that patch, extend or reimplement NextBot. Most of them
use the same engine-side tricks as NextSoldier: detours, cloned vtables, and
offsets read from the binary. Each repository is pinned to the commit that
was read. Workshop and forum sources are cited as changelogs or comments, and
were read on 2026-11-18. A claim found only in a search summary, and not on
its page, is left out.

### 7.1 SourceMod extensions (TF2, L4D, L4D2, other Source games)

| Project | What it is | How it reaches NextBot | NextBot-relevant parts |
|---|---|---|---|
| **sigsegv-mvm** ([rafradek fork @ `3ec830c`](https://github.com/rafradek/sigsegv-mvm/tree/3ec830cdca755834a0fa69ff187cdde4a2591289); original [sigsegv-mvm](https://github.com/sigsegv-mvm/sigsegv-mvm)) | A large SourceMod extension of TF2 mods, mostly for MvM, each one switched by a `sig_*` convar | function detours (`DETOUR_DECL_MEMBER`) and direct vtable slot writes, found from symbols and RTTI | see the table below |
| **Actions** ([Vinillia/actions.ext @ `eb17018`](https://github.com/Vinillia/actions.ext/tree/eb170184c0db6f5e1e7c3a1548e55202ab28dd7c); [AlliedModders thread](https://forums.alliedmods.net/archive/index.php/t-336374.html)) | Lets SourcePawn hook any action's event handlers and create custom actions. Covers TF2, L4D and L4D2 (its `source/sdk/{tf2,l4d,l4d2}/nextbot/`) | **per-action vtable swap**: each hooked action gets copies of its two vtables (primary and `IContextualQuery`), sized from gamedata ([`processor/vtableswap.h`](https://github.com/Vinillia/actions.ext/blob/eb170184c0db6f5e1e7c3a1548e55202ab28dd7c/source/actions/processor/vtableswap.h)) | `OnActionCreated`, `OnActionDestroyed` and `OnActionTransition` forwards, every handler hookable, custom actions ([`actions.inc` L290-L315](https://github.com/Vinillia/actions.ext/blob/eb170184c0db6f5e1e7c3a1548e55202ab28dd7c/sourcemod/include/actions.inc#L290-L315)). **The closest relative of NextSoldier's binding (§3.2)**: same technique, but offsets come from gamedata instead of from RTTI read at load |
| **CBaseNPC** ([TF2-DMB/CBaseNPC @ `9b6b503`](https://github.com/TF2-DMB/CBaseNPC/tree/9b6b503bdd7ff3103bd9e7f519ad181e63f82d73); [AlliedModders thread](https://forums.alliedmods.net/showthread.php?p=2763133)) | A custom NPC entity (`base_npc`) on Valve's NextBot for TF2, with the brain written in SourcePawn | natives over the engine's own interfaces | `INextBot`, `ILocomotion`, `IBody`, `IVision` with `CKnownEntity`, `IIntention`, behaviours, `Path` and `ChasePath` ([`extension/natives/nextbot/`](https://github.com/TF2-DMB/CBaseNPC/tree/9b6b503bdd7ff3103bd9e7f519ad181e63f82d73/extension/natives/nextbot)). This is the body and vision surface GMod does not expose (§6.1). A closed report: crash on quit and on load ([issue #47](https://github.com/TF2-DMB/CBaseNPC/issues/47)) |
| **NavBot** ([caxanga334/NavBot @ `282356e`](https://github.com/caxanga334/NavBot/tree/282356ee1ffbf26425d7b8f3fbe3d2b8112978c3)) | A third-party player bot for TF2, Black Mesa, DoD:S, ZPS, Insurgency (MIC), HLDM:S and CS:S | **reimplements** NextBot's design (behaviour interface, decision queries, known entities) on a standalone port of Valve's nav mesh, so it does not depend on a game shipping NextBot ([`bot/interfaces/behavior.h`](https://github.com/caxanga334/NavBot/blob/282356ee1ffbf26425d7b8f3fbe3d2b8112978c3/extension/bot/interfaces/behavior.h)) | an A* search whose g and h costs are SourcePawn callbacks ([`nav_astar_search.inc`](https://github.com/caxanga334/NavBot/blob/282356ee1ffbf26425d7b8f3fbe3d2b8112978c3/scripting/include/navbot/nav_astar_search.inc)), the same shape as NextSoldier's Lua cost generator (§5.3) |
| **Improved Survivor Bots** ([justin-chellah @ `4331d6f`](https://github.com/justin-chellah/improved-survivor-bots/tree/4331d6ff589c608033f422a40623b02a41f2eb71)), L4D2, abandoned | Fixes and improves `SurvivorBot` behaviours | detours (`CDetour/`) over NextBot headers vendored from the SDK | It fixes bots that ignored nav attributes (`AVOID`, `STOP`, `JUMP`, `NO_JUMP`), and bots that "repeatedly move from left to right when they're unable to find a path". Its author warns that custom behaviours crash on Windows ([README](https://github.com/justin-chellah/improved-survivor-bots/blob/4331d6ff589c608033f422a40623b02a41f2eb71/README.md)) |

**sigsegv-mvm's NextBot mods**, read from source:

| Mod (convar) | What it does | Mechanism | For NextSoldier |
|---|---|---|---|
| `AI:Prevent_Postmortem_Updates` (`sig_ai_prevent_postmortem_updates`) | "fix bugs caused by CTFBot AI Update functions being called after bots have died" | detours `Action<CTFBot>::OnKilled`: on the main action it answers `ChangeTo(CTFBotDead)` ([source](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/prevent_postmortem_updates.cpp)) | A near relative is open here. A NextSoldier player's actions are not updated while it is dead, but they pick up again after the respawn with nothing reset ([JM … L261-L262](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L261-L262)). Changing to a `Dead` action on `OnKilled`, as sigsegv-mvm does, would make the respawn start clean |
| `Perf:Squad_Escort_Optimize` (`sig_perf_squad_escort_optimize`) | "improve squad escort performance by reducing update frequency" | takes `CTFBotEscortSquadLeader::Update` off the manager's turn: it runs it from the bot's own think functions at +0.03, +0.06 and +0.09 s, with the movement buttons released, and puts back the manager's `m_bScheduledForNextTick` ([source](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/squad_escort_optimize.cpp#L42-L113)) | the same idea as `engine.Pace` (§4): one tree run on a cadence the caller picks, instead of the manager's |
| `Etc:Nav_UpdateBlocked` (`sig_etc_nav_updateblocked`) | "make `CTFNavArea::UpdateBlocked` chain to `CNavArea::UpdateBlocked` instead of doing NOTHING" | writes one slot of `CTFNavArea`'s vtable, and restores it when disabled ([source](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/etc/nav_updateblocked.cpp#L41-L58)) | The war ran into stale blocked flags too: door areas stay `IsBlocked` after the door opens, so Lua clears them ([JM … L107-L109](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L107-L109)) |
| `AI:My_Nextbot` (`sig_ai_my_nextbot`) | A custom NPC NextBot on `CBotNPCArcher`, with its own body, locomotion and vision hooks | vtable hooks per component ([`npc_nextbot/`](https://github.com/rafradek/sigsegv-mvm/tree/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/npc_nextbot)) | It ports `PlayerBody`'s head aim (look-at priority, tracking timer, the `nb_head_aim_*` convars), much as `look.rs` does. It also adds **lag compensation** for NPC NextBots (`npc_nextbot_unlag`). NextSoldier's base has none (no lag-compensation code under `lua/`) |
| `nextboteventresponder_hooks` | a test record of which `INextBotEventResponder` events actually fire in TF2, and from where | comments, per event ([source L7-L39](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/nextboteventresponder_hooks.cpp#L7-L39)) | In TF2, `OnSound` and `OnSpokeConcept` never fire, and `OnLeaveGround`/`OnLandOnGround` do not reach actions. That fits NextSoldier routing `OnHeard` through `engine.Event` (§6). A checklist for wiring the rest |

### 7.2 Garry's Mod

| Project | What it is | Note on performance | Source |
|---|---|---|---|
| **DrGBase** | The NextBot base NextSoldier's base replaces; its names were kept as `nextsoldier.base` until `base_nextbot2` became the interface itself, and the catalogue was retired | changelog, 2025-06-15: "Optimized pathfinding." | [Workshop changelog](https://steamcommunity.com/sharedfiles/filedetails/changelog/1560118657?p=2) |
| **Terminator Nextbot** | A Lua NextBot on the coroutine model | its changelog adds coroutine yields inside nav searches ("More yields in findValidNavResult"), so a search spreads over ticks, and rewrites hearing for "Huge savings for hearing bots" | [Workshop changelog p5-p6](https://steamcommunity.com/sharedfiles/filedetails/changelog/2944078031?p=5) |
| **SB Advanced Nextbots** | A NextBot base with soldiers and an optional node-graph module | 2024-06-19: "Slightly optimized A* algorithm"; "Disabled visibility test in nearest node search because of big performance hit" | [Workshop changelog](https://steamcommunity.com/sharedfiles/filedetails/changelog/2148063174) |

**An unreachable goal is the worst case for §5.3.** `NavAreaBuildPath` with
no `maxPathLength` (0, the default) keeps going until its open list is empty
([SDK nav_pathfind.h L96, L150, L414](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/nav_pathfind.h#L150)).
A goal it cannot reach therefore expands every area reachable from the start,
and in GMod each expanded link is a Lua cost call. `Loco:Plan` passes no length
limit ([sv_locomotion.lua L138](../lua/entities/base_nextbot2/sv_locomotion.lua#L138)),
so each failed search could be a whole-region search. Before the fail wait
(§5.3) it ran on every update; now once a wait (`0.005 × distance`, at most
2 s) per goal. The search is bounded too: a goal farther than `GOAL_SNAP`
(128) from any nav area is not searched at all, and the cost generator refuses
a route already dearer than `Pursuit.SearchBound` (four times the straight
distance, at least 4096), TF2's `maxPathLength` made relative
([sv_locomotion.lua L135-L141, L225](../lua/entities/base_nextbot2/sv_locomotion.lua#L135-L141)).
*Inference:* a goal reachable only by a detour over four times its straight
distance is now refused; the span is a tuning call.

### 7.3 What to take from them

1. **Death resets the tree** (sigsegv-mvm's postmortem fix). Done: a dead
   NextSoldier's trees are not updated (`main_nextsoldier`'s update returns
   while it is dead), and the mode ends both its trees at death and inserts
   them afresh at spawn (the war's `Discharge` and `ReadyBot`, sandcastle's
   `sv_next_soldiers.lua` for `ns_soldier_add`); `engine.EndGroup` lets a
   bot player's group tree go as it does an NPC's legs.
2. **Check that a goal is on the mesh before searching**, and back off a
   failed repath. This is TF2's `ChasePath` fail timer (§5.3), and it guards
   against the open-list drain above. A `maxPathLength` would bound that
   drain too.
3. **Pace by cadence**: `engine.Pace` already does this. sigsegv-mvm shows the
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

### 7.4 sigsegv-mvm, deeper: techniques for many agents at once

MvM runs a server full of robots, and sigsegv-mvm's `Perf:` mods are mostly
about what that costs. Below is every technique in its source that bears on
NPC count, read at
[`3ec830c`](https://github.com/rafradek/sigsegv-mvm/tree/3ec830cdca755834a0fa69ff187cdde4a2591289),
with the NextSoldier surface (§5) each one would cut. "Port" says whether
NextSoldier can use the technique from Lua or Rust without detouring GMod.

| # | Technique | In sigsegv-mvm | NextSoldier surface it fits | Port |
|---|---|---|---|---|
| 1 | **Stagger, then reuse the last answer.** An expensive per-bot step runs on one tick in 8, phased by entity index. In between, the bot replays its last result | `CTFBot::AvoidPlayers` runs when `(entindex + tickcount) % 8 == 0`; on other ticks it adds the stored forward/side deltas to the command ([func_optimize.cpp L474-L491](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/func_optimize.cpp#L474-L491)) | `soldier_update`'s separation push and its 128-slot `teammates()` walk (§5.2); the friend look in `soldier_upkeep`. Vision's 0.2 s timer starts from each bot's spawn, so a **respawn wave** puts a whole wave's scans on the same tick ([sv_vision.lua L160-L169](../lua/entities/base_nextbot2/sv_vision.lua#L160-L169)). Phase by entity index instead | Rust and Lua, directly |
| 2 | **Incremental visibility sets.** Each nav area keeps the actors that could see into it. Moving to a new area updates only the difference between the old area's potentially visible set and the new one's | `CTFPlayer::OnNavAreaChanged` rewritten: collect the entered area's PVS, drop those shared with the left area, remove the player from the rest, add it to the new ones ([func_optimize.cpp L493-L556](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/func_optimize.cpp#L493-L556)) | `VisionUpdate`'s loop over **every** combatant with up to two traces each (§5.2). With per-area actor lists, a scan considers only actors in areas its own area can potentially see. GMod has `CNavArea:IsPotentiallyVisible` ([Wiki](https://wiki.facepunch.com/gmod/CNavArea:IsPotentiallyVisible)). *Inference:* it needs the mesh's visibility data, which `nav_analyze` computes, so check a generated mesh has it before relying on it | Lua; the set kept in Rust when it pays |
| 3 | **A PVS test before any trace**, and approximate body points | CS:S bots: the eye's PVS is built once per threat search (`ResetPVS`, `AddOriginToPVS`). Each candidate is refused by `CheckBoxInPVS` before a ray is cast, and the gut/head/side/feet points come from origin and angles, not bones ([css_bot_vision_optimize.cpp L82-L111](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/css_bot_vision_optimize.cpp#L82-L111)). Its convar admits it makes vision "slighty less accurate" | the same loop: test `Entity:TestPVS` ([Wiki](https://wiki.facepunch.com/gmod/Entity:TestPVS)) before `Clear`'s `TraceLine`s ([sv_vision.lua L80-L91, L302-L323](../lua/entities/base_nextbot2/sv_vision.lua#L302-L323)). It is cheaper than #2 and needs no nav data | Lua, directly |
| 4 | **Rate-limit an O(N) fan-out per source** | `NextBotManager::OnWeaponFired` (which tells every bot of every shot) passed at most once per shooter per 0.6 s ([func_optimize.cpp L672-L683](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/func_optimize.cpp#L672-L683)). *As written, the test returns early when **0.6 s or more** have passed, the opposite of its comment, so read it for the idea, not the code* | hearing: `OnSound` runs per bot per noise ([sv_vision.lua L321-L332](../lua/entities/base_nextbot2/sv_vision.lua#L321-L332)). In a firefight, N soldiers each hearing N guns is O(N²) per volley. The dispatch is the host's, so rate-limit it there per source entity, and let `noticed`'s 2 s hold cover the gap | the host's Lua |
| 5 | **The dead and the idle go dormant** | Spectator-team NextBot players dead for over 1 s are simulated once in 64 ticks ([hltv_optimize.cpp L169-L176](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/hltv_optimize.cpp#L169-L176)). The SDK already skips a dormant-when-dead bot's update (§6.2) | Per-tick Lua on bot players that are dead or spectating (their `StartCommand` keys, `player_body`). Rust's `soldier_upkeep` already returns early when dead ([main_nextsoldier.rs L105-L107](../native/src/behavior/main_nextsoldier.rs#L105-L107)); the Lua hooks should too | Lua, directly |
| 6 | **Pace one costly action, not the whole tree** | `Perf:Squad_Escort_Optimize` runs `CTFBotEscortSquadLeader::Update` from its own think functions and leaves the manager's flag as it was (§7.1) | `engine.Pace` paces a whole main tree. `ScenarioMonitor`'s unthrottled Lua calls (§5.2) are the one costly action: give it its own period inside `update` and return `Continue` between | Rust (the native kind's `state`) |
| 7 | **Budget classes, not one budget** | `NextBotManager::ShouldUpdate` answers yes for every non-player NextBot when a popfile asks for fast NPC updates ([popmgr_extensions.cpp L4375-L4385](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/pop/popmgr_extensions.cpp#L4375-L4385)): one class of bot is taken out of the shared frame budget | Paced trees leave the engine's budget entirely (§4). The host's `list.calendar` already runs "recurring jobs … a budget at a time", weighted by system ([jaycemod CLAUDE.md](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/CLAUDE.md)). Put each soldier's paced `engine.Update`, and the vision scans, on it as weighted systems, so many agents degrade by running later rather than by overrunning the tick | Lua, on foundation |
| 8 | **Devirtualize hot getters** | `Perf::Virtual_Call_Optimize_Inline_Virtuals` patches trivial virtual getters (`GetBaseEntity`, `GetNetworkable`, `GetCollideable`, `GetModelIndex`, …) to inline code ([virtual_call_optimize.cpp L895-L930](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/virtual_call_optimize.cpp#L895-L930)) | `teammates()` makes up to three virtual calls per slot (`IsPlayer`, `IsAlive`, `EyePosition`, [engine.rs L842-L860](../native/src/engine.rs#L842-L860)). A slot ≤ `MAX_PLAYERS` holding a known player vtable *is* a player, and `IsAlive` is a read of `m_lifeState`. Read those fields as `team_of` already reads `m_iTeamNum`, each offset checked at bind from the Lua glue's code as `reach.rs` checks `Team`'s | Rust, at bind |
| 9 | **Threads only where the engine is already parallel** | `Perf:SendProp_Optimize` packs entity snapshots on a thread pool (`sig_network_threads`, default 3) ([sendprop_optimize.cpp L1270-L1320, L2058](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/sendprop_optimize.cpp#L1270-L1320)). The AI itself stays on the game thread | The same split for NextSoldier, in Rust: **gather** on the game thread (positions, teams, a snapshot), **compute** the pure parts in parallel (`locomotion::separation`, `vision::closest_known`, `Look::upkeep` are already plain functions over values), then **apply** on the game thread. `std::thread::scope` needs no new crate. *Inference:* worth it only past the point where #1 and #8 stop being enough, since a thread hop costs more than a separation of a few dozen points | Rust, later |
| 10 | **Jitter every recompute timer** | its own actions repath on `RandomFloat(1.0, 2.0)` s timers (engineer dispensers; its older MvM defender actions used `0.4` to `0.6` s) ([engiebot_dispensers.cpp L102-L105](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/engiebot_dispensers.cpp#L102-L105)), so bots spawned together do not search together Done: each bot's age limit is scaled by its entity index (`Pursuit.AgeScale`, 1 to 1.25). Before, | `pursuit.lua`'s fixed `repathAge` (0.5 s, 2 s) lets a wave spawned on one tick repath on one tick ([pursuit.lua L40-L70](../lua/nextsoldier/locomotion/pursuit.lua#L40-L70)). Draw each path's age limit from a range, as TF2's own bots replan "every 1 to 2 seconds" ([JM … L132-L134](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L132-L134)) | Lua, directly |

**What sigsegv-mvm does not have.** Its pathfinding changes are gameplay
(what is traversable for whom) and the jittered timers above, not search
cost. A search of its source for async, a path cache or
`NavAreaBuildPath` changes found none. NextSoldier's biggest every-update surface, the unthrottled
repath (§5.3, §7.2), has to be fixed with TF2's own rules, not with
sigsegv-mvm's.

---

## 8. Where to start if it gets slow

The order follows §5:

1. ~~**Repath guards**~~ (done, §5.3): a fail wait, a minimum chase
   interval, and a path retuned when only the mode changed. Not yet measured
   live: confirm with `DebugPathWatch`, which reports every compute with
   its microseconds
   ([sv_locomotion.lua L133-L180](../lua/entities/base_nextbot2/sv_locomotion.lua#L133-L180)).
2. ~~**`teammates()`**~~ (done, §5.2): one walk of the 128 slots a tick for
   every soldier (`roster.rs`), in place of one per soldier per call.
3. ~~**`ScenarioMonitor`**~~ (done, §5.2): the choice made again every
   `rechoose` seconds, phased; its interrupts still every update.
4. **Vision** (done, §5.2): staggered by entity index, culled by `TestPVS`
   before tracing, and its interval variable, 1 s at ease (CTFBot rescans every
   0.9 to 1.1 s) to 0.2 s at the most urgent (`Vision.ScanInterval`): its
   behaviour's hurry, the violence about it (being hurt, a hostile heard, an
   enemy fought, or its mode's `ScenarioViolence`), and its squad's adherence to
   its director (`Director.Adherence`: a commander failing the director's
   commands has its whole squad look the harder).
5. ~~**`hook()`**~~ (done): `debug.traceback` cached in the registry at load
   (`TRACEBACK`), one lookup on every call into Lua instead of two.
6. **Desynchronize and cull** (§7.4): phase every periodic step by entity
   index (#1: vision's scan and look-round, and in Rust a soldier's separation,
   one tick in `SEPARATION_PHASES` (4), and its first friend look, an eighth of
   its interval by address), jitter repath ages (#10), `TestPVS` before vision
   traces (#3), rate-limit the hearing fan-out per source (#4: gunfire once a
   shooter per 0.5 s, `HearShot`; body noises once a source per 0.6 s unless
   louder, `NoticeNoise`), skip the dead (#5: the `StartCommand` hooks and the
   war's look job return for a dead bot, Rust's upkeep and update too), and put
   paced trees and scans on `list.calendar` budgets (#7: the war's bots' looks
   were the "looks" system already; each soldier's tree is now a job of a
   "trees" system of its own, sandcastle's `TreeJob`, not run inside the
   field's 13 to 18 ms think). Then devirtualize
   `teammates()` (#8), and only after that consider threads (#9).

### 8.1 The reference: 32 active agents

The target is 32 agents active at once (`nextsoldier.bots.ACTIVE_TARGET`), a reference to measure
against, not a gate: nothing refuses the 33rd. What is held to it is the frame, not the mean:
a tick (15 ms at 66 Hz) a player feels is one that runs over, so a single search or scan that
takes a tick whole matters more than the steady cost.

The workload is a horde's, the case the reference is for: 32 plain `base_nextbot2` agents, no
class cost (`OnComputePath` the default, so `engine.ComputePath` prices every search with no Lua
a link), each chasing one of four targets that move every 2 s (`ChasePath`), on gm_construct
(2271 areas), measured on win64 srcds under Wine over 20 s windows. Wine inflates every
engine call; read the numbers relative to each other and to the idle server.

| Step | CPU (idle 7.5%) | Frame p99 | Frame max | Path search mean | Search time |
|---|---|---|---|---|---|
| Before | 25.5% | 19.8 ms | 199 ms | 807 µs | 41.9 ms/s |
| A search prices at most `SEARCH_LINKS` (3000) links | 22.8% | 17.9 ms | 28.7 ms | 327 µs | 16.7 ms/s |
| A path's ladders, climbs and sprint jumps found once a path (`Loco:Traits`); a path followed once a tick | 20.6% | 17.3 ms | 33.6 ms | 383 µs | 19.2 ms/s |

The idle server's own p99 under Wine is about 17.5 ms, so the frame is at its floor; the
remaining long ticks (7 in 40 s past 19 ms) are the engine's and the collector's, with 2 ms or
less of ours in each, but for an odd one.

1. **The search's links** (`Pursuit.SEARCH_LINKS`, `nextbot2_path_links`): the floods were
   searches for a goal across a wall or a detour of four times the distance, 7 to 11 ms each
   inside the cost bound (§5.3), and one of 75 ms on a hull clearance not yet traced. Past its
   links a search refuses every link, and the engine builds the path to the area nearest the
   goal it reached, as for a goal it cannot reach: a chase made again within a second walks on
   from nearer. About 1 µs a link under Wine, so 3000 is a search of 3 ms at most.
2. **The tick's searches** (`Pursuit.PATH_BUDGET`, `nextbot2_path_budget_ms`, 2 ms): a search
   starts while the tick has spent less, the tick's first always; the rest wait a tick.
3. **What follows a path**: `GetCurrentGoal`/`NextSegment` build a table a segment, and the
   ladder, ledge and sprint checks asked them every tick for every walker; now a path's
   segments are read once, when first followed.

What is left is the engine's: `PathFollower::Update` (a third of what remains, its feelers'
traces) and the cost of the engine calling into Lua for each `Think` and `BodyUpdate`. The next
lever is L4D2's: a walker far from every player followed less often.
