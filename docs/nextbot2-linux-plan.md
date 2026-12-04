# NextBot2 on Linux: the engine binding for `server.so` (plan, for approval)

Status: **approved** (J1–J8 as written). **Slice 0 done**: the seam, held by its tests and live on the Linux server. **Slice 1
done**: a registered behaviour's root runs on a CLuaNextBot on Linux, live. Found against
the plan: `Pace` and `Update` need bot players and stay refused until slice 5; `engine.Event`
does not reach native acts (`lift.rs` keeps them from its marker), so the slot proof used
`engine.Command`; `engine.Query` asks Lua hooks only; native acts also hear
`InitialContainedAction` and `OnContact`; gmsv_nextsoldier refuses off Windows until slice 2
pins NextBot2's binary; GMod's Linux root names itself `LuaBotBehaviour`, not `CLuaBehaviour`. **Slice 2 done**:
gmsv_nextsoldier binds on Linux and a CLuaNextBot's legs run beside its main tree, live; the
pin drops `RTLD_NODELETE` (a reference `dlclose` gives back, as the Windows pin holds one), and
`GroupPush` is bound in the core (0, 0 on Linux until bot players). **Slice 3 done**: the
entity's fields, `SetFactions` and the roster in the core, live (a probe build's
`engine._ReadEntity` equal to GMod's getters on bot players and NextBots, moving, airborne and
dead). Found against the plan: the datamaps give exactly `0x2D4`, `0x198`, `0x1C4`, `0x1C0`,
`0x304`, but "one offset across all entries naming it" refuses `m_fFlags` (another class's entry
names it at 0), so `memory::datamap` reads `CBaseEntity`'s own entries, found by the code of its
`DataMapInit` (`typedescription_t` is `0x68`); `CBaseEntity`'s slots are win64's + 1 (`IsAlive` 67,
`IsPlayer` 82, `EyePosition` 133, `EyeAngles` 134), held offline to their bodies and at bind to the
Lua methods' calls (their impls past the argument-checking wrappers); `Team`, `Alive` are not
`Entity` methods for a NextBot (`m_iTeamNum` by `GetInternalVariable`). **Slice 4 done**:
components, `NextBotVision`/`NextBotBody`, sight and the engine's world on Linux, live
(`npc_pathfollower` spawns; a `base_nextbot2` vision knows a bot player in view at +0.225 s and
loses sight of it behind a wall; the vision range's float round-trips through `xmm0`). Found
against the plan: engine.so's `Ray_t` keeps `m_IsRay`/`m_IsSwept` at 72/73, after the transform
pointer (win64 64/65); every Linux trace filter answers no to GMod's third virtual, and yes
leaves the entities untraced; the Itanium names of the engine classes are
`18CEngineTraceServer`, `14CVEngineServer`. **Traces on NextBots, settled before slice 5**:
GMod's own `util.TraceLine` (server.so) ORs `CONTENTS_HITBOX` into whatever mask it is given,
then, unless the trace began solid, calls `UTIL_ClipTraceToPlayers` (each live, solid player
within 60 units of the line clipped by its hitboxes, which catches one reaching out of its
box); its filter, `CTraceFilterLua`, answers no to the third virtual as the binding's does. So
`engine.TraceLine` (`trace::line_mask`, and GMod's own clip, found where util.TraceLine calls it)
now equals `util.TraceLine` live, `MASK_SOLID` and `MASK_SHOT`, on NextBots, bot players, props,
the world and with an ignored entity, and over 7,840 rays grazing them; sight keeps its
`MASK_SHOT` TraceRay, unclipped; where server.so's util.TraceLine or its clip is not found,
`engine.TraceLine` alone is refused (`TraceLineRefused`) and sight and `InPVS` bind as before
(`.workbench/experiments/nextbot-trace-hitboxes`). win64's
binding is unchanged: its `util.TraceLine` in server.dll is unread, and would need the same
two (the mask, and its own UTIL_ClipTraceToPlayers) if it does the same. **Slice 5 done**:
bot players on Linux, live (`.workbench/experiments/nextbot-linux-players`). Working live:
- `player.CreateNextBot2`, its stacks, `Pace`, `Update`, `Actor`, `Look`, `Drive` and `Undrive`.
- The buttons.
- `InsertGroup` and native `NextLegs` in a bot player's legs, with real `GroupPush` values.
- Kicks and `changelevel`.

`PlayerRefused` and `ActorRefused` are gone. Only `ComputePathRefused` (slice 6) is still
published: path_cost's `Direct` is refused until then, and `TraceLineRefused` only where its
clip is not found. The player half of the binding moved out of `win64.rs` into a shared
`engine/binding/players.rs`; `TraceLine` stays in each ABI's parts.

Found against the plan:
- **The input subobject.** INextBotPlayerInput sits at `0x33A0` (win64 `0x3348`). Its 25 slots
  are non-virtual thunks to bodies on the player. `AltFire` passes on through primary slot 588
  to the melee press, so `nb_player::input::read_itanium` checks it by its thunks.
- **The eye setter.** CBasePlayer's eye setter has no name or slot. It is found live as the third
  call of the Lua method `SetEyeAngles`, after the player getter (whose body calls `IsPlayer`,
  slot 82), and checked by its shape (`reach_itanium::setter_of`, `snaps_eye_angles`).
- **ILocomotion.** It has 104 slots on Itanium (103 on MSVC). Its kinds' slots are the MSVC ones
  + 1, as Vision's are; Body's are not.
- **Destructors.** `main_nextbotplayer` hooks Itanium's two primary destructors (D1, D0), where it
  hooks MSVC's one.
- **The button hold.** It changes only on NextBot update ticks (about every 7 ticks):
  `NextBotPlayer::PhysicsSimulate` checks its timers only then and holds the last buttons
  between. body.Update still runs every tick; locomotion and vision run at the NextBot rate.
- **Interference from the mode.** Wetsands' `ws_weapon_balance` `StartCommand` hook strips
  `IN_ATTACK` between shots, so the fire check ran with the weapons stripped. The base IBody
  answers `IsActualPosture` true, so `IN_DUCK` always reads down; the press check used `IN_USE`
  instead.

win64 builds, checks and lints clean, but no `server.dll` was at hand to run it against.

**Slice 6 done** (`.workbench/experiments/nextbot-linux-paths`, its results in `results/`). Both
the direct path cost and `engine.ComputePath` bind on Linux, live on gm_construct (2031 areas):
no `<Part>Refused` key is published, `TraceLineRefused` included.

The direct path cost: `area_layout::read_itanium` reads GMod's NavArea Lua methods.
- The getter is `mov edi, index; call`, `CNavArea* (int)` at `0xC56110`.
- The fields are id `0xC0`, cost so far `0x48` and centre `0x30`, the same as win64.
- ComputeAdjacentConnectionHeightChange's callee is `0x110C370`, called with the first area in
  `rdi`.

The offline tests count (J6 kept for the running binding): `elf::parse_file_initialized`
replays `.init_array`'s straight-line stores into `.bss`, and the tests read the rebuilt Lua
method tables from the file. `GetCostSoFar` at `0xC5BE50` and `Compute` at `0x10D82F0` match
what `bss.py` (capstone) finds.

Found against the plan:
- **Path::Compute is inlined**, so it is ported. GCC inlined `Path::Compute` into the Lua method
  `Path:Compute` (`0x10D82F0`), so linux64 has no Path::Compute to hand our `IPathCost`. On the
  operator's decision `path_compute::compute` is the SDK's `Path::Compute` (NextBotPath.h) in
  its order, over a `PathEngine` trait, held by a fake engine's tests. On Linux
  (`path_compute_itanium::read`, `ItaniumPath`) each step is the engine's own part, read from
  where the inlined body uses it:
  - functions: `NavAreaBuildPath<IPathCost>` `0x10DB1B0`, `GetNearestNavArea` `0x11487F0`
    (reach 200), `GetZ` `0x110B270`, `GetGroundHeight` `0x11482F0`, `GetTeamNumber`
    `0x910B70`, `BuildTrivialPath` `0x10FB120`, `ComputePathDetails` `0x10F95C0`, `Optimize`
    `0x10FB460`, `PostProcess` `0x10FB470`;
  - virtuals: Path's `Invalidate` `0x88`, `OnPathChanged` `0xC0` and the method after `0xE0`;
    INextBot's `GetEntity` `0x178` and `GetPosition` `0x1B0`; the entity's `GetLastKnownArea`
    `0xBD8`;
  - fields: `TheNavMesh` `0x1C87310`, `m_parent` `0xA8`, `m_parentHow` `0xB0`, `m_path` `8`
    (stride `0x50`), `m_segmentCount` `0x5008`, 256 segments, a ladder's length `0x18`.

  Nothing else the port needs is inlined: the parent chain and the segment writes are the
  SDK's own lines. GMod's build passes no `requireGoalArea` (the SDK's default, false). The
  deleting destructor is Itanium's D0 (slot 1, `this` alone). win64's path is unchanged.
- **Live, on 42 pairs**: 32 random, 3 drops, 3 jumps, a ladder up and a ladder down, an area out
  of the main component, and a goal off the mesh.
  - `engine.ComputePath` gives GMod's `Path:Compute` with Lua's cost the same areas in order on
    42/42, with no ties needed. The whole segments (type and position) are also equal on 42/42,
    and so is the found flag (39 found, 3 partial).
  - `Path:Compute` with the native cost (`path_cost.New`, direct reads) gives the same areas on
    42/42.
  - Link by link over the mesh, the native cost equals Lua's on 24,269 steps (98 refused by
    both). The largest difference is 0.00049, f32 rounding of costs in the thousands.
  - An `npc_pathfollower` given the longest route as a task (46 segments, 7,783 units
    straight) arrived: from (-4962.5, 6075, -96) to (1212.5, 1337.5, -87), it ended 47.99 units
    from the goal (the task's 48) after 40.65 s. Its paths came from `engine.ComputePath`: 19
    calls, 17 found. `engine.Panics()` was empty and there were no Lua errors.
- **Steam.** The `x86-64` branch's update of 2026-12-03 is refused to anonymous logins, so the
  server runs the installed build (`server.so` b64e4239, `dt gmod/srcds start --no-update`),
  the one these addresses were read from.

**Slice 7 done**: jaycemod's `.workbench/bin/nextbot_layout.py check DIR SERVER_SO` reads
`server.so` alone (no TF2 or win64 binary) and names each difference from `linux64.json`, exiting 1
on any: each class's tables (where each sits, by RTTI offset-to-top, and its slot count), the
counts and subobjects they give (the `INextBot` offsets), each getter's field at its recorded slot,
`CBaseEntity`'s datamap fields from its own `DataMapInit`'s entries, and that its `IsAlive` reads
`m_lifeState`. `--write` rewrites those parts and keeps the slots' names, refusing once a named
table's slot count moved. Its tests (`.workbench/tests/test_nextbot_layout.py`) build a small ELF
as a record says; one reads the real server.so when `NEXTSOLDIER_SERVER_SO` names it.
`linux64.json` was rewritten by it for the live build (server.so b64e4239, GMod x86-64 build
27102227). What changed:
- every secondary table of the entity classes is 8 bytes further in: CLuaNextBot's INextBot
  `0x2250` → `0x2258`, NextBotPlayer<CGMOD_Player>'s at 11616 → 11624, 13072 → 13080 (its INextBot)
  and 13208 → 13216 (its input);
- slot counts, the getters' fields and every named slot are unchanged;
- newly held: `CGMOD_Player`, `ILocomotion` (`LOCOMOTION_SLOTS` 104) and `INextBotPlayerInput`'s
  tables, `PLAYER_INPUT_OFFSET` (`0x33A0`), CBaseEntity's datamap fields (`0x2D4`, `0x198`,
  `0x1C4`, `0x1C0`, `0x304`), and `GetRefEHandle` (slot 3, `+0x42C`) and `IsAlive` (slot 67,
  `m_lifeState`) by the field each reads. The Rust test holds `ENTITY_REF_EHANDLE`, `IS_ALIVE`
  and `LOCOMOTION_SLOTS` to the record.

The old record against the live server.so exits 1, naming the four moved tables, both `INextBot`
offsets and what it did not hold. `ARCHITECTURE.md` §2.1, `nextsoldier-engine-behaviors.md`
"Platforms", `unbound.rs`, the binding's part docs, the README and the `dedicated-server` skill
say what runs on Linux now. `ctfbot_demo` leaves either root's name out of the stack it says.

**All slices are done.** What remains unverified:
- win64's binding at run time: it builds, checks and lints clean, but no `server.dll` was at hand
  in the cloud to run it or its opt-in tests against.
- GMod's x86-64 build 27129486 (the update of 2026-12-03): Steam refuses it to anonymous logins,
  so every live check ran on 27102227. `nextbot_layout.py check` is the first thing to run on it.

The programmer implements slice by slice; each slice ends with its acceptance check passing on the
live Linux dev server, and the next does not start before that.

Scope: `gmsv_nextbot2` (the root crate `nextbot2`), `nextbot2_api` (`api/`) and
`gmsv_nextsoldier` (`nextsoldier/`) bind GMod's Linux x86-64 dedicated server
(`garrysmod/bin/linux64/server.so`) as they bind win64's `server.dll` today, with the win64
binding unchanged in behaviour. Every other target (macOS, 32-bit) keeps `engine::unbound`.

History: `dt rag/history search` timed out twice in this session (over 120 s), so the history
was read by `git log` instead. The repository's history is 90 commits deep and no commit
message names Linux, Itanium or `server.so` beyond the Docker build tooling (`f5d52b0`,
`63e053b`) and the split's live check (`ffc4eda`). What constrains this plan is in the docs
and the layout records:

- `docs/ARCHITECTURE.md` §2.1 "Offline: the layout records": `native/layout/linux64.json`
  (every slot `layout.rs` names, read from GMod's `server.so` by its RTTI and named from
  TF2's symbolled `server_srv.so`), `native/layout/sdk2013.json` (clang's MSVC and Itanium
  record and vtable dumps of the SDK's NextBot headers), and the three rules that predict
  win64's slots from linux64's. This plan builds on those records; it does not re-derive them.
- `docs/nextsoldier-engine-behaviors.md` "Platforms and updates": where the binding refuses,
  the Lua chart is the fallback. Every slice keeps that: what is not bound is refused by name.
- `engine/unbound.rs` and `tests/nextbot2_native_open_test.lua`: the Linux build loads,
  publishes `nextbot2.engine` refused, and publishes attention and path cost natively.

## 0. What was verified in this server.so, and what is inferred

The binary: `server.so`, 26,227,722 bytes, SHA-256 `b64e4239…e274`, GNU build id
`b6c71c11…9428`. It is **not** the build `linux64.json` was read from (26,199,242 bytes,
`c21f5e44…`, Steam build 26623757). Checked with claude-config2's
`app/sourcetools/elf_vtables.py` (`rtti_vtable`) and capstone, run from a shell, no file
written:

| Claim | How it was checked | Result |
|---|---|---|
| Every class the binding reads is found by its Itanium type-name string → typeinfo → vtables | `rtti_vtable` for all 18 classes in `linux64.json` | All 18 found, one typeinfo each; table counts and slot counts equal `linux64.json`'s for 16 |
| The `INextBot` subobject has moved since `linux64.json` | same | `CLuaNextBot`'s second table is at **8792** (`0x2258`), not 8784; `NextBotPlayer<CGMOD_Player>`'s at **13080**, not 13072 (and its other secondary tables +8 too) |
| The offset can be read twice | `CLuaNextBot`'s `INextBot` table slots 0, 1, 50, 51, 52 | Each is a non-virtual thunk `sub rdi, 0x2258; jmp …`: the thunk's displacement equals offset-to-top |
| Vtable words in the file already hold their RVAs | every `R_X86_64_RELATIVE` in `.data.rel.ro` (296,955) against the word in the file | All equal their addend: reading the file with base 0 gives RVAs, as `Image::parse(bytes, None)` does for a PE |
| No bound table has an imported or null slot | the slots of the 18 classes | None is bound by symbol (`__cxa_pure_virtual`) or zero |
| `CLuaNextBotIntention` slots shift by one past the destructor | disassembly of slots 2, 43, 44, 45, 46 | 2 = `mov rax, [rdi+0x28]` (FirstContained), 43 = Reset (allocates `0x68` and `0x70`, loads `CLuaBehaviour`'s and `Behavior`'s vtables by `lea rax, [rip+…]`), 46 = `mov rax, [rdi+0x10]` (GetBot) |
| `Action` and `Behavior` sizes match win64's | Reset's `mov edi, 0x68` / `mov edi, 0x70` | `0x68` and `0x70`, as `layout.rs` and `sdk2013.json`'s Itanium records say |
| Itanium destructors | `Action<CLuaNextBot>`, `CLuaBehaviour`, `Behavior`, `IIntention` slots 0 and 1 | slot 0 = complete (D1), slot 1 = deleting (D0: calls D1, then `jmp operator delete`); each query table's slots 0, 1 are `sub rdi, 8; jmp` thunks |
| `CLuaBehaviour` adds no state to destroy | its slot 0 | re-sets its two vptrs and tail-jumps to `Action`'s D1 |
| `CLuaBehaviour` overrides the same events as on win64 | its 92 slots against `Action<CLuaNextBot>`'s, compared **by code** | Addresses differ at 32 slots; code differs at exactly 0, 1, 43, 46, 47 and 52, 53, 54, 57, 58, 63–68, 72 = win64's `LUA_HANDLERS`/`LUA_LIFECYCLE` + 1. The other 15 are byte-identical copies of `Action`'s `TryContinue` body (no identical-code folding on GCC) |
| GCC code shape | the getters above, `CBaseEntity` slot 3 | Frame pointers kept: `push rbp; mov rbp, rsp; … pop rbp; ret`, sometimes interleaved (`push rbp; lea rax, [rdi+0x42c]; mov rbp, rsp; pop rbp; ret`); `this` in `rdi` |
| `GetRefEHandle` | `CBaseEntity` slot 3 (win64: 2) | `lea rax, [rdi+0x42c]` (win64 `0x3FC`) |
| Entity fields from the datamaps | `typedescription_t` entries pointing at each field's name: `{ fieldType i32 @-8, fieldName @0, fieldOffset i32 @+8 }` | `m_iTeamNum` `0x2D4` (win64 `0x2A4`), `m_lifeState` `0x198` (`0x168`), `m_fFlags` `0x1C4` (`0x194`), `m_iEFlags` `0x1C0` (`0x190`), `m_vecAbsVelocity` `0x304` (`0x2D4`): each win64's + `0x30`, types FIELD_INTEGER/CHARACTER/VECTOR as expected |
| GMod's Lua method tables | the string `GetCostSoFar` | No static pointer to it: on Linux the `{ name, "", function }` entries are written into `.bss` by static-init code (`lea rax, [rip+name]; mov [rip+entry], rax; …`), so they exist only in the running process; the Lua functions are wrappers that call through `ILuaBase`'s vtable, nothing like MSVC's |
| Dynamic symbols | `nm -D` | `CreateInterface` exported; no `gEntList`; imports `g_pMemAlloc`, `malloc` |
| Segments | `readelf -l` | Two `PT_LOAD`s with a gap between them (`R E` from 0 to `0x158ba24`, which holds `.rodata` too; `RW` from `0x178c018`, `.bss` included in its memsz); `GNU_RELRO` over `.data.rel.ro` |

**Inferred, not checked here** (each is proven by the slice that first needs it, live):

- `gEntList` is found at run time as on win64, by the first pointer to `CGlobalEntityList`'s
  vtable in the writable segment (it is `.bss`, zero in the file).
- The Lua method tables can be scanned in the mapped `.bss` once static init has run.
- `engine.so`'s `IEngineTrace`/`IVEngineServer` slots (`world.rs`): no `engine.so` of the
  live build was at hand (the only copies were test fixtures).
- `CBaseEntity`'s Linux slots for `IsAlive`, `IsPlayer`, `EyePosition`, `EyeAngles`
  (`linux64.json` "not_derived").
- That the live server runs this same `server.so` (the copy in the session scratchpad was
  taken from it; the dev server was down when this plan was written).

## 1. Existing facilities (reuse first)

| Need | Covered by | Use |
|---|---|---|
| Find a class's vtables in a stripped Itanium binary | `claude-config2/app/sourcetools/elf_vtables.py` `rtti_vtable` (Python, offline) | **Port its algorithm** to Rust (`memory::rtti::Itanium`); keep the Python as the offline oracle the Rust test is checked against |
| Name every Linux slot | `native/layout/linux64.json` (`slots`, `counts`, `fields`, `subobjects`) from `.workbench/bin/nextbot_layout.py` | **Use**: the Itanium slot constants are written from it, and a check holds them to it (slice 0) |
| Field offsets and vtable shapes from the compiler | `native/layout/sdk2013.json` (`abis.itanium`), `.workbench/bin/sdk_layout.py` | **Use**: `Action`/`Behavior`/`IIntention`/`CKnownEntity` records are ABI-identical; extend the probe for `IEngineTrace`/`IVEngineServer` in slice 4 |
| A PE reader, RTTI scan, `lea` scanner, slot walk | `src/memory/image.rs` | **Split**: its format-neutral half becomes the shared `Image`; its PE/MSVC half becomes `pe.rs`/`rtti::Msvc` |
| Panic guard, vtable-pointer swap | `src/memory/hook.rs` (`guard`, `Swap`) | **Use unchanged**: both are ABI-neutral |
| Action field offsets a GMod update could move | `src/memory/action_layout.rs` (gamedata `data/nextsoldier/action_layout.json`) | **Use unchanged**: the offsets are the same on both ABIs |
| Partial refusal | `engine.componentsRefused`, `ComputePathRefused`, `DirectRefused` | **Extend** the same convention to every part bound apart |
| The probe that proves each hook's slot live | `debug::probe` (`probe` feature, `EventProbe`) | **Use** for slice 1's slot proof |
| Linux build | `.workbench/bin/native_linux.py` (Docker, Ubuntu 22.04), `gmod.toml` `[native.linux64]` | **Use unchanged** |
| Live checks | gmod MCP `lua_run`, `lua_errors`, `rcon`; `dev.reload` | **Use** |
| ELF parsing crate (`object`, `goblin`) | not a dependency | **Refused**: the PE reader is hand-written over byte slices, and what the ELF side needs (program headers from `dl_iterate_phdr`; section headers and `.rela.dyn` for the offline file) is small; a crate would be the only one doing this in the workspace |
| Error derive | `thiserror`, not a dependency yet | **Add** (`=2` pinned for the cdylibs) for the new error types, as nextsoldier's CLAUDE.md requires; existing `String` errors are not converted in this work |

No GMod Lua facility is involved: the binding is Rust under `nextbot2.engine`, and the Lua side
(`base_nextbot2`, `nextbot2.behavior.action`) already falls back when a function is absent.

## 2. memory/: what is MSVC/PE-specific, what is neutral, and the seam

| File | Neutral | MSVC/PE-specific |
|---|---|---|
| `image.rs` | `slots`, `code`, `is_code`, `pointer_to`, `strings`, `loads_address`, `lea_targets` (x86-64 encodings are the ABI's alike) | `parse` (PE headers), `classes`/`vtables` (`.?AV` descriptors, complete object locators), `lua_method(s)` (scans static tables in the file: on Linux they are built at run time), `send_prop_offsets` (`lea rdx` + `mov r8d`: MSVC's argument registers), `server_dll` |
| `x86.rs` | the ModRM/disp helpers | every builder: `this` in `rcx`, MSVC's bare bodies with no frame, float arguments by position (`xmm1` for the first float after `this`) |
| `hook.rs` | all of it | its doc names `extern "win64"` only |
| `layout.rs` | field offsets of SDK classes (`INTENTION_BEHAVIOR`, `COMPONENT_BOT`, `BEHAVIOR_*`, `KNOWN_*` fields, `VISION_RANGE`, entity list entry shape) | every class name string, every slot number and slot count, `INEXTBOT_OFFSET`, `PLAYER_INEXTBOT_OFFSET`, the `CBaseEntity` fields (`ENTITY_*`), `ENTITY_REF_EHANDLE`, `RETURNS_*` byte patterns |
| `action_layout.rs` | all of it | none |
| `actor_layout.rs`, `area_layout.rs` | the field roles | the code patterns they read (MSVC registers and shapes) |
| `api/src/memory/action.rs` | `Action`, `LuaAction`, `Tail`, `ActionResult`, `EventResult` (layouts identical, `sdk2013.json`), result constants | `ACTION_SLOTS`, `QUERY_SLOTS` and every slot constant |

### The seam

Chosen **at compile time per target** for everything that runs in the server (one build binds
one server), with **both readers compiled on every host** so the tests read both binaries.

```rust
// src/memory/image.rs: format-neutral, over loaded bytes only
pub struct Segment { pub rva: usize, pub size: usize, pub executable: bool, pub writable: bool }
pub struct Image<'a> { pub base: u64, parts: Vec<(Segment, &'a [u8])> }
impl<'a> Image<'a> {
    pub fn new(base: u64, parts: Vec<(Segment, &'a [u8])>) -> Image<'a>;
    pub fn word(&self, rva: usize) -> Option<u64>;          // little-endian u64 at rva
    pub fn slots(&self, rva: usize) -> Vec<usize>;          // as today
    pub fn code(&self, rva: usize, len: usize) -> Option<&[u8]>;
    pub fn is_code(&self, rva: usize) -> bool;
    pub fn pointers_to(&self, rva: usize, writable_only: bool) -> Vec<usize>;
    pub fn pointer_to(&self, rva: usize) -> Option<usize>;  // first of pointers_to
    pub fn strings(&self, text: &str) -> Vec<usize>;        // whole, NUL before
    pub fn suffixes(&self, text: &str) -> Vec<usize>;       // also tail-merged: NUL after only
    pub fn loads_address(&self, rva: usize, len: usize, target: usize) -> bool;
}
pub fn lea_targets(code: &[u8], rva: usize) -> Vec<usize>;   // unchanged

// src/memory/pe.rs: today's Image::parse, returning the neutral Image
pub fn parse(bytes: &[u8], mapped: Option<u64>) -> Result<Image<'_>, ImageError>;

// src/memory/elf.rs
pub fn parse_file(bytes: &[u8]) -> Result<Image<'_>, ImageError>; // tests: section headers,
                                                                   // .text executable, RELATIVE applied
pub fn from_segments(base: u64, parts: Vec<(Segment, &'static [u8])>) -> Image<'static>;

// src/memory/rtti.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class { Action, LuaBehaviour, Behavior, LuaNextBot, LuaNextBotIntention, Intention,
                 GlobalEntityList, NextBotPlayer, Vision, LuaNextBotVision, Body, LuaNextBotBody,
                 KnownEntity, Locomotion, BaseEntity, GmodPlayer /* , what later slices add */ }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table { pub rva: usize, pub offset: usize }   // vtable address point, object offset
pub trait Rtti {
    fn name(&self, class: Class) -> &'static str;          // ".?AVCLuaNextBot@@" / "11CLuaNextBot"
    fn classes(&self, image: &Image, wanted: &[Class]) -> HashMap<Class, Vec<Table>>;
}
pub struct Msvc;     // today's three-layer scan
pub struct Itanium;  // §3

// src/memory/error.rs (thiserror)
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ImageError { #[error("not a PE32+ image")] NotPe, #[error("not win64")] NotWin64,
                      #[error("not a 64-bit ELF")] NotElf, #[error("{0} is not in the binary")] NoClass(&'static str),
                      #[error("{0} is named by {1} typeinfo objects")] AmbiguousClass(&'static str, usize) }
```

The host's choice, made once (the composition root, `engine::binding::bind`):

```rust
// src/memory/abi.rs
#[cfg(windows)]                  pub type HostRtti = rtti::Msvc;
#[cfg(target_os = "linux")]      pub type HostRtti = rtti::Itanium;
```

Slot numbers, counts and ABI-shaped patterns move to **`api/src/memory/abi/{msvc,itanium}.rs`**,
both always compiled (their tests run on any host), with `pub use … as host` chosen by
`cfg(windows)` / `cfg(target_os = "linux")`. `api::memory::action` and `memory::layout`
re-export `host::*`, so every existing `use …layout::UPDATE` keeps compiling and means the
host's slot. `nextsoldier` gets the right slots through the same re-export (both binaries are
built for one target, so their numbering cannot disagree; the interface's `VERSION` stays 1).

Unsafe platform calls move out of the binding files into **`src/sys/{windows,linux}.rs`**
(nextsoldier's CLAUDE.md: unsafe isolated), each `// SAFETY:`-commented:

```rust
pub struct Module { pub base: u64, pub parts: Vec<(Segment, &'static [u8])> }
pub unsafe fn loaded(file_name: &str) -> Result<Module, ModuleError>; // win: GetModuleHandleA +
    // SizeOfImage (today's module_bytes); linux: dl_iterate_phdr, the one object whose path
    // ends "/server.so" (more than one, or none, is refused naming them), its PT_LOADs
pub unsafe fn symbol(file_name: &str, name: &CStr) -> Result<usize, ModuleError>; // GetProcAddress / dlopen(RTLD_NOLOAD)+dlsym
pub unsafe fn pin(address: usize) -> Result<PinnedModule, ModuleError>;          // GetModuleHandleExW / dladdr+dlopen(RTLD_NOW|RTLD_NOLOAD)
```

`dl_iterate_phdr`, `dladdr`, `dlopen`, `dlsym` are declared by hand (`extern "C"`, a
`#[repr(C)] struct dl_phdr_info`): under 20 lines, no `libc` crate.

Why segments and not one slice: the two `PT_LOAD`s have an unmapped gap between them, so a slice
from `base` to the end would cover memory that is not there. `Image` only ever reads inside a
part.

## 3. Finding classes and vtables on Linux

Itanium lays a class's vtables out as one **group**: for each table, `offset-to-top` (a signed
word, `-offset` of that subobject), the `typeinfo` pointer (the complete class's, in every table
of the group), then the slots. An object's vptr holds the **address point**, the address of
slot 0, which is what `Table::rva` is, as on win64 (`tables[i].0` today). The typeinfo object
is `{ vptr into libstdc++'s __class_type_info / __si_… / __vmi_… vtable, name pointer, … }`,
the name being the mangled type without `_ZTS`: `11CLuaNextBot`,
`N11CLuaNextBot20CLuaNextBotIntentionE`, `6ActionI11CLuaNextBotE`, `8BehaviorI11CLuaNextBotE`,
`13CLuaBehaviour`, `13NextBotPlayerI12CGMOD_PlayerE`, `10IIntention`, `17CGlobalEntityList`
(`linux64.json`'s `rtti` fields hold all of them).

`rtti::Itanium::classes`, one pass per layer as `Msvc` does:

1. **Names**: every occurrence of `name\0` in a non-executable part, including ones the linker
   merged into the tail of a longer string (`Image::suffixes`: no NUL required before).
2. **Typeinfos**: every 8-aligned word in the data parts equal to `base + name`; the typeinfo is
   the word before it. Exactly one per class, else `AmbiguousClass`.
3. **Tables**: every 8-aligned word equal to `base + typeinfo` whose previous word is an
   offset-to-top in `(-0x100000, 0]` and whose next word is in code. That filter rejects the
   typeinfo's own base-class lists (`__si`'s base pointer follows the name pointer, a large
   positive word; `__vmi`'s follow flag words, positive). Sorted by offset; `offset = -top`.

Relocations: **in the running process nothing has to be resolved**: the loader has applied
`.rela.dyn` (316,172 `R_X86_64_RELATIVE`, 2,242 `R_X86_64_64`) and the words are absolute, as in
a mapped PE. The typeinfo's own vptr is an `R_X86_64_64` to libstdc++, outside the module, and
is never read. **Offline**, the file's `.data.rel.ro` words already hold their addends in this
build (verified for all 296,955), so a reader with base 0 sees RVAs; `elf::parse_file` still
applies `R_X86_64_RELATIVE` from `.rela.dyn` (cheap, and correct for a linker that writes zeros,
as lld does by default for RELA), and leaves symbol-bound words zero.

`is_code` in the process is "in the executable `PT_LOAD`", which also holds `.rodata`. That is
enough to end a slot run (the next word is an offset-to-top, a typeinfo object's libstdc++
vptr, or data far from code), and the offline test holds it to the stricter `.text`-only reading:
the counts must be equal.

The `INextBot` offset is read, never compiled: Itanium's `-offset-to-top` of the class's second
table, held against the thunk displacement in that table's slot 0 (`sub rdi, imm32; jmp`), both
on `CLuaNextBot` and `NextBotPlayer<CGMOD_Player>`. The two must agree or the binding refuses.
`INEXTBOT_OFFSET`/`PLAYER_INEXTBOT_OFFSET` become `Binding` fields on Linux (20 and 23 uses,
reached through `binding()`); win64 keeps its compiled constants and its refusal on mismatch
(judgment call J3).

## 4. Vtable slots per ABI

### The differences, for the classes the binding calls

| Difference | MSVC | GCC/Itanium | Where it bites |
|---|---|---|---|
| Virtual destructor | one slot, `(this, flags)`: `flags & 1` frees | two: slot 0 complete (`D1(this)`, no free), slot 1 deleting (`D0(this)`: D1 then `operator delete`) | every class with one: every slot after it is +1 |
| Overloads of one name | grouped where the first is declared, last declared first | declaration order | `IVision` (`GetClosestKnown`, `IsAbleToSee`, `IsInFieldOfView`, `IsLookingAt`), `IBody::AimHeadTowards`: not a uniform +1 (`linux64.json`: `VISION_CLOSEST_KNOWN_FILTER` 53 vs 50, `VISION_CLOSEST_KNOWN` 51 vs 51) |
| Overriders of a secondary base's virtuals | reached only through the secondary table | also get primary-table entries | `IIntention`: 55 primary slots, not 47 (the 8 `IContextualQuery` answers at 47–54) |
| Secondary tables | `this`-adjusting thunks | same, plus two destructor thunks (`sub rdi, 8; jmp D1/D0`) | `IContextualQuery` at `+8` in an `Action`: 10 slots, `SHOULD_HURRY` 3, `SHOULD_RETREAT` 4 |
| Identical bodies | folded (`/OPT:ICF`): one address | not folded: distinct addresses | `root::check` must compare code, not addresses (§0) |

Every slot the binding names is in `linux64.json` with its function's name; the Itanium module
is written from it. Slice 0's own check (below) holds the module to the record, so a slot
cannot be typed by hand wrong.

### What changes where

- `api/src/memory/abi/itanium.rs`: `ACTION_SLOTS = 92`, `QUERY_SLOTS = 10`,
  `COMPLETE_DESTRUCTOR = 0`, `DELETING_DESTRUCTOR = 1`, `GET_NAME = 43`, `ON_START = 46`,
  `UPDATE = 47`, `ON_END = 48`, `ON_SUSPEND = 49`, `ON_RESUME = 50`, `INITIAL_CONTAINED = 51`,
  the events (+1 on win64's: `ON_LEAVE_GROUND = 52` … `ON_COMMAND_STRING = 83`),
  `SHOULD_HURRY = 3`, `SHOULD_RETREAT = 4`, `RESPONDER_COMMAND_STRING = 35`,
  `LUA_HANDLERS = [52, 53, 54, 57, 58, 63, 64, 65, 66, 67, 68, 72]`,
  `LUA_LIFECYCLE = [43, 46, 47]`. `msvc.rs`: today's numbers, `DESTRUCTOR = 0`, and its
  `LUA_HANDLERS` moved from `root.rs`.
- `memory/layout.rs`'s slot constants move the same way into `src/memory/abi/{msvc,itanium}.rs`
  (the engine-only ones: `INTENTION_*`, `GET_*`, `VISION_*`, `BODY_*`, `KNOWN_*`, `IS_*`,
  `EYE_*`, `ENTITY_REF_EHANDLE`, `LOCOMOTION_*`). Itanium: `FIRST_CONTAINED = 2`,
  `NEXT_CONTAINED = 3`, `INTENTION_RESET = 43`, `INTENTION_UPDATE = 44`,
  `INTENTION_UPKEEP = 45`, `COMPONENT_GET_BOT = 46`, `INTENTION_SLOTS = 55`, `GET_BODY = 50`,
  `GET_INTENTION = 51`, `GET_VISION = 52`, `ENTITY_REF_EHANDLE = 3`; `VISION_*`, `BODY_*`,
  `KNOWN_*` from `linux64.json`; `IS_ALIVE`, `IS_PLAYER`, `EYE_POSITION`, `EYE_ANGLES` and
  `LOCOMOTION_*` absent until the slice that proves them.
- Destructors become one type, `enum Teardown { InPlace, AndFree }`, with per-ABI
  `install_destructors(primary: &mut [usize], query: &mut [usize], hooks: Destructors)` and
  `destroy(object: usize, original: Destructors, how: Teardown)`. On Itanium the binding's
  `LuaAction` gets **both** primary slots (D1: run the engine's `Action` D1, release the Lua
  slot; D0: the same, then drop the `Box`) **and** both query-table thunks (ours: `this - 8`,
  then our D1/D0), so no path into `Action`'s own D0 frees a `Box` with the engine's
  `operator delete`. `delete_action` and `Adopt`'s deletion of the engine's `CLuaBehaviour` use
  D0 (`AndFree`); `release_tree`'s `Behavior` and `legs_destructor` pass `InPlace` / `AndFree`
  as their win64 `flags` 0 / 1 do today. `main_nextbot::install` and
  `main_nextbotplayer::install` hook both intention destructor slots.
- `root::check`: on Itanium a slot counts as overridden when its **code** differs from
  `Action`'s (instructions to the first `ret`/`jmp`, RIP-relative displacements and call
  targets masked); the destructor rule becomes "`CLuaBehaviour`'s D1 only re-sets its two vptrs
  and tail-jumps to `Action`'s D1". MSVC keeps the address comparison.
- Intention query answers: the binding does not override `IIntention`'s query slots today. A
  later change that does must patch the primary entries (47–54) and the secondary table alike
  on Itanium; slice 0 adds a test that fails when only one is patched (a helper
  `intention_query_slots(abi) -> (primary: Option<Range>, secondary: Range)`).

### How a slot is proven

Four witnesses, the last one live:

1. **Named**: `linux64.json` names the function in each slot from TF2's symbolled binary.
2. **Compiled**: `sdk2013.json`'s Itanium vtable dumps (clang) for the SDK interfaces.
3. **Shape at bind**: the binding refuses unless the code it can recognise is where the slot
   says (FirstContained and GetBot getters, Reset loading `CLuaBehaviour`'s vtable, D0 calling
   D1, the `INextBot` thunks' displacement, `root::check`).
4. **Live**: the `probe` build's `EventProbe` hears each hook under its own name when the engine
   raises that event (slice 1's acceptance); a slot in the wrong place is heard under another
   name or crashes the probe run, never the shipped binary.

## 5. Member layouts

- The SDK's NextBot records (`Action`, `Behavior`, `IIntention`, `INextBotComponent`,
  `IVision`, `IBody`, `ILocomotion`, `INextBot`, `CKnownEntity`) are field-for-field identical
  on both ABIs (`sdk2013.json`), and the getters read on Linux agree (`+0x28`, `+0x10`,
  `+0x20`, `+0x8`, `+0xC`, `+0x260`). These stay shared constants. `ActionLayout` and its
  gamedata file apply unchanged.
- What differs is everything under `CBaseEntity` (Itanium reuses base tail padding and adds
  vptrs differently: the SDK's `NextBotCombatCharacter` is 2696 bytes under MSVC, 2744 under
  Itanium) and GMod's own subobject offsets. On Linux these are **read at bind**, never
  compiled:
  - `INextBot` in `CLuaNextBot` / `NextBotPlayer`: RTTI + thunk (§3).
  - `m_iTeamNum`, `m_lifeState`, `m_fFlags`, `m_iEFlags`, `m_vecAbsVelocity`: the server's
    datamaps (`typedescription_t`: the entry whose name pointer points at the field's name;
    type held to the expected `FIELD_*`; one offset across all entries naming it, or refused).
    New `memory::datamap::field(image, name, kind) -> Result<usize, LayoutError>`.
  - `GetRefEHandle`'s field: read from slot 3's `lea rax, [rdi+disp32]`.
- **The refusal-on-moved-layout carries over as "read, then held to a second witness"**: where
  win64 compares a compiled offset with the binary and refuses on a mismatch (`bind`'s
  `INEXTBOT_OFFSET` check, `world.rs`'s class and slot-count checks, `reach.rs`), Linux reads
  the value and refuses when its two witnesses disagree (RTTI vs thunk; datamap vs a getter's
  displacement where one exists, e.g. `m_lifeState` vs `IsAlive`'s `cmp byte [rdi+disp]`).
  `world.rs`'s own checks (the interface's vtable is the RTTI-named class's; its slot count is
  at least the SDK's) carry over as they are, through `Rtti`, against `engine.so`.
- Each part is a `Result` on the `Binding`, and a part's failure refuses only its functions,
  published as `engine.<Part>Refused` (the existing `componentsRefused` convention), the
  functions themselves left unset so Lua's `if engine.X then` fallbacks keep working. Today
  `reach::read` failing refuses the whole binding (`?` in `bind`); it becomes one such part
  (on both ABIs; win64 binds every part as before, so nothing it publishes changes).

## 6. Calling convention, hooks and the x86 patterns

- Every `extern "win64"` (123 sites, of which 36 in `actors_bind.rs`, 36 in `binding.rs`,
  10 in `api/src/engine/lift.rs`) becomes `extern "C"`: on x86-64 Windows that **is** win64, on
  Linux it is SysV, so the change is a no-op for the win64 build. What `extern "C"` does not
  cover is spelled out per ABI:
  - **A member function returning a class in memory** (`ActionResult`, 24 bytes;
    `EventResult`, 32): MSVC passes `this` in `rcx` and the return buffer in `rdx`; Itanium
    passes the buffer in `rdi` and `this` in `rsi`. Each such hook (`on_start`, `update`,
    `on_suspend`, `on_resume`, the `event_hook!` events, `on_stuck`, `on_injured`,
    `on_command_string`, and `lift.rs`'s twins) is one ABI-free body
    `fn update_body(this, me, interval) -> ActionResult` and a shim generated by one macro,
    `sret_hook!`, whose two arms differ only in the parameter order.
  - **A small all-float class returned by value** (`Vector`, 12 bytes: `EyePosition`,
    `GetCentroid`-like getters): MSVC member functions return it through a buffer after `this`;
    Itanium returns it in `xmm0`/`xmm1`, which a Rust `extern "C" fn(usize) -> Vec3`
    (`#[repr(C)] struct Vec3([f32; 3])`) reads correctly. One helper per call
    (`call_vector_getter(entity, slot) -> [f32; 3]`) with two cfg arms.
  - Float arguments are counted per class of register on SysV (`Update(this, me, float)`: the
    float is `xmm0`) and by position on win64 (`xmm3`); `extern "C"` with the right Rust
    signature handles both, so no shim is needed there.
- `hook::guard` and `Swap` are unchanged; a panic still never unwinds into GCC frames (an
  `extern "C"` function that unwinds aborts, and `guard` catches first).
- `x86.rs` gets an `Abi` value, not a second copy: `this` register (`rcx` = 1 / `rdi` = 7),
  float-argument register for argument *n*, and whether a frame may surround the body. Every
  builder takes it (`returns_qword_at(abi, field)` → `48 8B 41 28 C3` / `48 8B 47 28 C3`). A
  matcher `x86::matches(code, &[&[u8]]) -> bool` compares a body instruction by instruction,
  skipping GCC's frame instructions (`55`, `48 89 E5`, `5D`, `C9`) at instruction
  boundaries; the expected instructions never begin with those bytes. MSVC patterns keep their
  exact compare (the frame list is empty for MSVC).
- No MSVC prologue pattern (hot-patch `mov edi, edi`, `sub rsp` shapes) is relied on anywhere
  today; the readers match bodies and call/lea operands, which is what changes.
- The code-pattern readers built on MSVC's code generation (`reach.rs`, `actor_layout.rs`,
  `area_layout.rs`, `path_compute.rs`, `nb_player/input.rs`, `actors_bind::read`) do not port
  by changing registers: GCC lays those functions out differently (GMod's Lua methods are
  wrappers calling through `ILuaBase`'s vtable on Linux). Each gets an Itanium reader of its
  own in the slice that needs it, or a different witness (datamaps, RTTI).

## 7. Slices, in order

Common checks for every slice (all from `/home/user/jaycemod`):

- `cd addons/nextsoldier/native && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
- `NEXTSOLDIER_SERVER_SO=<path to server.so> cargo test --workspace` (new: the Linux twin of
  `NEXTSOLDIER_SERVER_DLL`; tests that read the binary pass without it, as today)
- win64 still builds: `rustup target add x86_64-pc-windows-msvc` once, then
  `cargo check --workspace --target x86_64-pc-windows-msvc` (no link needed); with a
  `server.dll` at hand, `NEXTSOLDIER_SERVER_DLL=… cargo test --workspace` still passes
- `.workbench/bin/check/check_lua.sh nextsoldier`
- Live: `python3 .workbench/bin/native_linux.py`, then the server started or its map changed by
  the gmod-server skill (a binary module loads only with a new Lua state), then the slice's
  `lua_run` checks; `lua_errors` with `since` shows none from the binding; `engine.Panics()`
  returns an empty list.

### Slice 0: the seam, no behaviour change (≈ 700–900 lines changed, mostly moved)

Split `image.rs` into `image.rs` + `pe.rs` + `rtti.rs` (`Msvc` only); `Class`; the ABI slot
modules (`msvc.rs` filled, `itanium.rs` filled from `linux64.json` and its tests); `sys/windows.rs`
for `GetModuleHandleA`/`GetProcAddress`/`GetModuleHandleExW`; `extern "win64"` → `extern "C"`;
`sret_hook!`; `Teardown`; `bind` split into a core and parts. `elf.rs` and `rtti::Itanium`
compiled and tested offline here too (they are pure), not yet called.

Acceptance:

- `cargo test --workspace` passes, including new tests:
  `test_itanium_slots_match_linux64_record` (each constant in `itanium.rs` equals
  `linux64.json`'s slot for its name; the JSON read with a 30-line test-only scanner over its
  `"slots"` object, or the check added to `nextbot_layout.py` instead, J5),
  `test_msvc_slots_match_win64_record` (the same against `win64.json`'s `layout_rs`),
  `test_itanium_classes_finds_a_group_by_its_typeinfo` (a hand-built ELF fixture: name,
  `__si` typeinfo, a two-table group, a tail-merged name),
  `test_itanium_classes_skips_typeinfo_base_lists`,
  `test_elf_parse_file_applies_relative_relocations`, `test_x86_matches_skips_gcc_frame`.
- With `NEXTSOLDIER_SERVER_SO`: `test_server_so_has_the_classes_the_binding_needs` finds all
  18 classes with `linux64.json`'s counts, `CLuaNextBot`'s `INextBot` at the same offset as its
  thunks, and `root::check` (Itanium rule) accepting `CLuaBehaviour`.
- `cargo check --target x86_64-pc-windows-msvc` passes; the existing win64 tests pass unchanged
  (with a `server.dll`).
- Live: the Linux server still loads both modules, `nextbot2.engine.refused` still says why (now
  naming the slice, e.g. "the Linux binding is not built yet"), attention and path cost load.

### Slice 1: a registered behaviour's root runs on a CLuaNextBot (≈ 1,200–1,600 lines)

Bind on Linux: `sys/linux.rs` (`loaded("server.so")`), `rtti::Itanium` in `bind`, the
`INextBot` offset read, the intention/Action/Behavior/CLuaBehaviour/IIntention/entity-list
checks, destructors and `sret_hook!` shims, `api`'s `lift.rs` hooks under
`cfg(any(windows, target_os = "linux"))` (the `probe` kind needs them), `engine/mod.rs`'s cfgs
widened. Functions bound: `Adopt`, `Adopted`, `Insert`, `Stack`, `End`, `Event`, `Query`,
`ShouldHurry`, `Observe`, `Defaults`, `Update`, `Pace`, `Panics`, `TickCount`,
`TickInterval`, and the natives registry. **Stay refused** (`<Part>Refused` set):
`Components`/`NextBotVision`/`NextBotBody`/`Sight*` (slice 4), `InsertGroup`/`EndGroup`/
`GroupStack`/`NextLegs` (slice 2), `Actor`, `player.CreateNextBot2`, the button functions
(slice 5), `ComputePath`, the direct path cost (slice 6), `SetFactions` (needs the entity
fields, slice 3).

Acceptance:

- `tests/nextbot2_native_open_test.lua` updated and passing in `check_lua.sh nextsoldier`: under
  LuaJIT (no `server.so` in the process) `engine.refused` says `server.so is not loaded` and
  `engine.Insert` is nil; on a non-Linux host the old message stands.
- Live, the release build (`lua_run`):

  ```lua
  local engine = nextbot2.engine
  assert (engine.refused == nil, engine.refused)
  local Probe = nextbot2.behavior.action.Extend ("NB2LinuxProbe")
  function Probe:OnStart (me) NB2P.started = (NB2P.started or 0) + 1 return self:Continue () end
  function Probe:Update (me, interval)
  	NB2P.updates, NB2P.interval = (NB2P.updates or 0) + 1, interval
  	return self:Continue ()
  end
  function Probe:OnEnd (me) NB2P.ended = true end
  local ENT = { Base = "base_nextbot", Type = "nextbot" }
  function ENT:Initialize () self:SetModel ("models/kleiner.mdl") end
  function ENT:RunBehaviour () while true do coroutine.yield () end end
  scripted_ents.Register (ENT, "nb2_linux_probe")
  NB2P = { bot = ents.Create ("nb2_linux_probe") }
  NB2P.bot:SetPos (ents.FindByClass ("info_player_*") [1]:GetPos ())
  NB2P.bot:Spawn ()
  engine.Adopt (NB2P.bot, action_registry.New ("NB2LinuxProbe"), NB2P.bot)
  return engine.Stack (NB2P.bot)
  ```

  returns a stack whose top is `NB2LinuxProbe`. Two seconds later
  `return { NB2P.started, NB2P.updates, NB2P.interval, engine.Adopted (NB2P.bot) }` gives
  `started == 1`, `updates >= 10`, `0 < interval <= 0.5`, adopted true. Then
  `NB2P.bot:Remove ()`; next tick `return NB2P.ended` is true and the server is up.
- Live, a plain bot under GMod's own root: a second `nb2_linux_probe` not adopted; from its
  `BehaveStart` (or a later `lua_run`) `engine.Insert (bot, action_registry.New ("NB2LinuxProbe"))`;
  `engine.Stack (bot)` lists GMod's root by **its own** `GetName` (read through the Itanium
  `GET_NAME` slot) above the probe, and the probe's `updates` grow.
- Live, the slot proof: the `probe` build (`cargo build --release --features probe` in the
  container; `native_linux.py` gains `--features`) inserts `EventProbe` under a plain bot; its
  `heard` list shows `OnStart` once, then `Update`s; `engine.Event (bot, "x")` adds
  `OnCommandString`; `bot:TakeDamage (1)` adds `OnInjured`; `engine.Query (bot, "ShouldHurry")`
  is answered by the probe; `engine.End (bot)` adds `OnEnd`. No other name appears.
- Live, unload: with one adopted and one inserted bot alive, `changelevel` to the same map;
  the server comes back, `lua_errors` holds nothing from the binding, and srcds did not crash
  (the unbind path: adopted bots get `CLuaBehaviour` back through the Itanium `Reset`, our
  actions deleted through our D0).

### Slice 2: gmsv_nextsoldier on Linux and a CLuaNextBot's legs (≈ 300–500 lines)

`nextsoldier/src/engine/open.rs` and `pin.rs` on `sys::pin` (Linux: `dladdr` on the interface's
address, then `dlopen(path, RTLD_NOW | RTLD_NOLOAD)`, released with `dlclose`; not
`RTLD_NODELETE`, which keeps a rebuilt binary's deleted file mapped across Lua states);
`main_nextbot` (legs: a copy of `CLuaNextBotIntention`'s 55 slots, both destructor slots,
`NEXT_CONTAINED`, `INTENTION_UPDATE`); `InsertGroup`, `EndGroup`, `GroupStack`, `NextLegs`.

Acceptance: live, `nextsoldier.engine.refused` is nil and its kinds are registered
(`TacticalMonitor`, `ScenarioMonitor`, `NextLegs` constructors are functions); a probe bot given
`engine.InsertGroup (bot, action_registry.New ("NB2LinuxProbe"), bot)` updates both trees
(`engine.GroupStack (bot)` non-empty, the group's probe counting updates); removing it runs the
legs' destructor (no crash, the group's `OnEnd` heard); `changelevel` with legs attached comes
back clean. Offline: `cargo test` in `nextsoldier` passes on Linux with the hooks compiled.

### Slice 3: the entity's fields and the roster (≈ 400–600 lines)

`memory::datamap`, the `GetRefEHandle` field, `reach` on Linux: `IsAlive` as `m_lifeState`
(witnessed by a getter where one is found, else datamap alone, flagged in its refusal text),
`IsPlayer` by GMod's player classes' vtables (`GmodPlayer` and `NextBotPlayer` RTTI), team,
flags, abs velocity, eye position and angles (`linux64.json` lacks `CBaseEntity`'s slots: found
by the Lua methods' calls at run time, or by the SDK's `CBaseEntity` Itanium vtable dump from
`sdk_layout.py` extended with it, whichever the live check confirms). `SetFactions`, the roster,
`teammates`, entity pushes from engine pointers.

Acceptance: offline with `NEXTSOLDIER_SERVER_SO`, `datamap::field` returns `0x2D4`, `0x198`,
`0x1C4`, `0x1C0`, `0x304` for the five fields. Live, a `lua_run` that compares, for every
player and NextBot, what the binding reads (a test-only `engine._ReadEntity (ent)` behind the
`probe` feature, returning team, alive, on ground, velocity, eye position) with GMod's own
`ent:Team ()`, `ent:Alive ()`, `ent:IsOnGround ()`, `ent:GetVelocity ()`,
`ent:EyePos ()`: all equal (positions within 0.01).

### Slice 4: components and the engine's world (≈ 800–1,200 lines)

`actor_layout` for Itanium (vision and body slots from `linux64.json`; `CLuaNextBotVision`'s
range getter/setter by the `x86::Abi` matcher, float argument in `xmm0`), `nextbot_bind`,
`engine.Components`, `NextBotVision`, `NextBotBody`, `SightKeep`/`SightLeave`,
`SetCullByPVS`; `world.rs` on `sys::symbol("engine.so", "CreateInterface")`, the interfaces'
classes by `rtti::Itanium` in `engine.so`, their slots checked (first, extend `sdk_layout.py`'s
probe to dump `IEngineTrace` and `IVEngineServer` under Itanium; if either has a virtual
destructor or reordered overloads, its slots differ from win64's and are taken from the dump).

Acceptance: offline, the Itanium `IVEngineServer`/`IEngineTrace` slot numbers equal clang's
dump; live, a `base_nextbot2` NPC (e.g. `npc_pathfollower`) spawns without "its components were
refused", `engine.componentsRefused` is nil, its native vision reports a player standing in
view as known within a second and forgets one behind a wall (the `nextbot2.senses.sight` checks
the win64 server runs), and a trace through the binding equals `util.TraceLine` for the same
points.

### Slice 5: bot players (≈ 1,000–1,500 lines)

`player.CreateNextBot2`, `main_nextbotplayer` (the plain `IIntention`'s 55 slots, its 8 primary
query entries left as GMod's), `actors_bind` (36 call sites), `nb_player::input` (button press
and release: GCC's shapes for `jump_through_vtable`, `or`/`and` on the buttons field read
anew), `drive_bind`.

Acceptance: live, `player.CreateNextBot2 ("x")` makes a bot whose NextSoldier stack runs
(`engine.Stack (ply)` grows, its probe counts updates), `engine.Actor` components answer from
Lua, a `PressFireButton` shows in the bot's `KeyDown (IN_ATTACK)` that tick, and kicking the bot
leaves the server up.

### Slice 6: native path cost and ComputePath (≈ 600–900 lines)

`area_layout` and `path_compute` readers for GCC (the Lua method tables found in the mapped
`.bss`; their wrapper functions followed to the bodies; fields cross-checked with `CNavArea`'s
datamap-free getters), `path_cost_bind::set_direct`, `engine.ComputePath`.

Acceptance: offline, the readers on `server.so` find what the live process finds (the `.bss`
tables are rebuilt offline from the static-init code, or the offline test is skipped and only the
live check counts, J6); live, `engine.ComputePathRefused` and `DirectRefused` are nil, and a
`ComputePath` between two nav areas returns the same areas as GMod's own `Path:Compute` with
Lua's cost.

### Slice 7: keeping it bound across GMod updates (≈ 150 lines, tooling and docs)

`nextbot_layout.py check` reads `server.so` alone (no TF2 or win64 binary needed) and fails when
a count, a getter's field, a datamap field or the `INextBot` offset moves; `ARCHITECTURE.md`
§2.1, `nextsoldier-engine-behaviors.md` "Platforms", `unbound.rs`'s doc and the
`dedicated-server` skill's "does not run there yet" updated; `linux64.json` rewritten for the
live build.

Acceptance: `uv run --with capstone .workbench/bin/nextbot_layout.py check addons/nextsoldier/native/layout <server.so>`
exits 0 on the live build and 1 on the older one `linux64.json` was first read from (its
`INextBot` offset differs).

## 8. Risks and unknowns

1. **`engine.so` interface slots** (slice 4): not inspected; a virtual destructor or overloads in
   `IVEngineServer` before slot 114 would shift them. Mitigated by the clang dump and the
   class/slot-count checks `world.rs` already makes.
2. **`CBaseEntity`'s Linux slots** (`IsAlive`, `EyePosition`…): neither record derives them.
   Slice 3 may need a different witness per method; until then those functions stay refused.
3. **`gEntList` and the Lua method tables live in `.bss`**: found only at run time, so offline
   tests cannot hold them; the live checks are their only proof.
4. **GMod updates move Linux offsets more often than expected**: the `INextBot` subobject moved
   8 bytes between two recent builds. Everything subobject- and entity-shaped is read at bind for
   that reason; anything still compiled is a risk named by slice 7's check.
5. **An Itanium struct return or by-value class missed**: a hook whose shim has the wrong order
   corrupts the engine's stack silently. Mitigation: every `ActionResult`/`EventResult`/`Vector`
   return goes through `sret_hook!`/`call_vector_getter`, and a test lists every
   `extern "C" fn` whose signature returns or takes such a type outside them (a grep in
   `cargo test` over the crate's source, failing on any).
6. **Secondary-table destructor thunks**: if anything in the engine deletes an action through
   its `IContextualQuery*`, the original thunk would `operator delete` a Rust `Box`. Replacing
   the thunks (§4) closes it; it is also latent on win64 today (MSVC's query destructor slot is
   left as the engine's), which this plan does not change (J4).
7. **Unwinding**: `catch_unwind` needs `libgcc_s`; the module is built on the server image's
   Ubuntu 22.04, so it matches.
8. **The live `server.so` may differ from the scratchpad copy**: slice 0's offline test is run
   against the file the live server has (`docker cp` from the container) before slice 1.
9. **History search was unavailable** (timeouts), so a past decision against a Linux binding
   recorded only in an unindexed place could have been missed.

Rough total: 5,000–7,000 lines changed over 8 slices; slices 0–2 (≈ 2,200–3,000) give a
Linux server the engine's own behaviours for NextBot NPCs.

## 9. Judgment calls for the operator

- **J1, compile-time ABI choice.** Each build binds the one server its target runs; a run-time
  choice would ship both readers' binding code in each binary for no server that needs it. Both
  readers are still compiled and tested on every host.
- **J2, `extern "C"` everywhere, with explicit shims only where the ABIs truly differ**, rather
  than `extern "win64"` / `extern "sysv64"` macros at every site. Identical on win64; fewer
  macros; the risk is a missed struct return (risk 5, guarded by a test).
- **J3, win64 keeps its compiled `INEXTBOT_OFFSET` and refuses on a move; Linux reads it.**
  Reading it on win64 too would follow a move instead of refusing, a behaviour change this
  plan does not make without approval.
- **J4, the query-table destructor thunks are replaced on Linux only.** Doing it on win64 too
  is one more line there; left out to keep win64 unchanged.
- **J5, where the slot constants are held to `linux64.json`**: a Rust test with a small JSON
  scanner (no `serde` dependency) is the default; the alternative is a `nextbot_layout.py`
  subcommand, which keeps JSON in Python but needs `uv` to check.
- **J6, `.bss`-only facts are proven live only** (entity list, Lua method tables), not by
  emulating static init offline.
- **J7, `thiserror` added** for the new error types (`ImageError`, `ModuleError`,
  `LayoutError`), pinned exactly in the cdylibs; existing `String` errors stay as they are.
- **J8, `reach` becomes a part that refuses alone** on both ABIs; on win64 it binds as today, so
  nothing published changes there.
