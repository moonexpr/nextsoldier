# What Lua can call on `actor.vision`, and who calls a mutating one

A-11 of `docs/api-authoring-plan.md` (decision B9), measured on `claude/beautiful-allen-ed0hxk`
at nextsoldier `8860822`, sandcastle `de02f57`, wartactics `d6fc160` (2026-12-17). This is the
list D-12's brief takes; it decides nothing.

## 1. Which object `actor.vision` is

`engine.Components(actor[, sees])` and a bot player's creation set `actor.vision` to a
`CLuaVision` userdata (`native/src/engine/actor_bind.rs:865-879`). Whether it stays there
depends on the body:

| Body | `actor.vision` at rest | Evidence |
|---|---|---|
| Bot player made by `nextbot2.engine.CreateBotPlayer` / `player.CreateNextBot2` | `CLuaVision`, its IVision made at once (`sees` true) | `native/src/nb_intention/main_nextbotplayer.rs:274-276`; `base_nextbot_player.lua` keeps its own sight on the input controller (`self.vision`, `lua/nextbots/base_nextbot_player.lua:244-260`), never on the player |
| `base_nextbot2` and every class on it (`base_nextsoldier`, `nextbot_cscanner`) | **not** `CLuaVision`: set by `engine.Components(self, false)` at `lua/entities/base_nextbot2/init.lua:148`, then overwritten at `:179` by `parts:Make(Components.VISION, self)`, which is the binary's `CLuaNextBotVision` handle from `engine.NextBotVision` (`lua/entities/base_nextbot2/vision/sv_vision.lua:141`, `lua/nextbot2/senses/sight.lua:128-138`) or a stand-in when cut | as cited |
| Any other CLuaNextBot that calls `engine.Components` itself | `CLuaVision` | only `.workbench/bin/srcds_smoke/ns_smoke.lua:184-185` does |

**Contradiction for the architect (not resolved here).** B9 says "`actor.vision` is documented
read-only". On a `base_nextbot2` body the field named `vision` is the binary's
`CLuaNextBotVision`, the bot's real vision, whose handle Lua writes every think (`Pin`,
`SetUrgency`, `SetRelation`, `Join`, `Hear`, `Attend`: `sv_vision.lua:274-470`). Read-only can
hold only for the `CLuaVision` type (what a bot player carries as `ply.vision`), not for the
field name on every body. D-12's page has to say which.

## 2. `CLuaVision`'s methods (the binary's)

Registered in `impl Native for CLuaVision`, `native/src/engine/actor_bind.rs:536-561`. Each
call fetches the component from INextBot first (`vision_at`, `:205-208`). The SDK column is
`NextBotVisionInterface.h` at Valve's `source-sdk-2013@e1f1fd4`.

| Method (Lua) | Defined | Registered | Engine call | SDK declaration | Verdict |
|---|---|---|---|---|---|
| `GetPrimaryKnownThreat([onlyVisible])` | `actor_bind.rs:226` | `:540` | `VISION_PRIMARY_THREAT` | `const` (h:49) | READING |
| `GetClosestKnown([team])` | `:237` | `:541` | `VISION_CLOSEST_KNOWN` | `const` (h:52) | READING |
| `GetKnownCount([team[, onlyVisible[, range]]])` | `:248` | `:542` | `VISION_KNOWN_COUNT` | `const` (h:53) | READING |
| `GetKnown(entity)` | `:268` | `:543` | `VISION_GET_KNOWN`, then `CKnownEntity` getters | `const` (h:57) | READING |
| `GetKnownEntities()` | `:336` | `:544` | `VISION_FOR_EACH_KNOWN` with a collecting visitor (`:318-331`, always answers true) | not `const` (h:45), but a walk; it writes nothing | READING |
| `AddKnownEntity(entity)` | `:357` | `:545` | `VISION_ADD_KNOWN` | not `const` (h:62) | **MUTATING**: adds to the known set |
| `ForgetEntity(entity)` | `:365` | `:546` | `VISION_FORGET` | not `const` (h:64) | **MUTATING**: removes from the known set |
| `ForgetAllKnownEntities()` | `:373` | `:547` | `VISION_FORGET_ALL` | not `const` (h:65) | **MUTATING**: empties the known set |
| `IsAbleToSee(entity or Vector[, checkFOV])` | `:381` | `:548` | `VISION_ABLE_TO_SEE` / `_POINT` | `const` (h:84-85) | READING |
| `IsInFieldOfView(entity or Vector)` | `:406` | `:549` | `VISION_IN_FOV` / `_POINT` | `const` (h:93-94) | READING |
| `IsLineOfSightClear(Vector)` | `:417` | `:550` | `VISION_CLEAR_TO_POINT` | `const` (h:99) | READING |
| `IsLineOfSightClearToEntity(entity)` | `:426` | `:551` | `VISION_CLEAR_TO` | `const` (h:105) | READING |
| `IsLookingAt(entity or Vector[, cosTolerance])` | `:442` | `:552` | `VISION_LOOKING_AT` / `_POINT` | `const` (h:108-109) | READING |
| `GetFieldOfView()` | `:478` (macro) | `:553` | `VISION_FOV` | `const` (h:96) | READING |
| `GetDefaultFieldOfView()` | `:483` (macro) | `:554` | `VISION_DEFAULT_FOV` | `const` (h:95) | READING |
| `SetFieldOfView(degrees)` | `:500` | `:555` | `VISION_SET_FOV` | not `const` (h:97) | **MUTATING**: the field of view |
| `GetMaxVisionRange()` | `:488` (macro) | `:556` | `VISION_MAX_RANGE` | `const` (h:75) | READING |
| `SetMaxVisionRange(units)` | `:509` | `:557` | `VISION_SET_MAX_RANGE` (GMod's one added slot, 73, on its `CLuaNextBotVision`: `docs/ARCHITECTURE.md:539`) | not in the SDK | **MUTATING**: the range; refused unless the vision's vtable is GMod's `CLuaNextBotVision` (`:512-517`) |
| `GetMinRecognizeTime()` | `:493` (macro) | `:558` | `VISION_MIN_RECOGNIZE` | `const` (h:76) | READING |
| `GetTimeSinceVisible([team])` | `:523` | `:559` | `VISION_TIME_SINCE_VISIBLE` | `const` (h:50) | READING |
| `__tostring` | `:530` | `:539` | none | | READING |

Totals: 20 named methods, **5 mutating** (`AddKnownEntity`, `ForgetEntity`,
`ForgetAllKnownEntities`, `SetFieldOfView`, `SetMaxVisionRange`), 15 reading; plus `__tostring`.

Also reachable, by the userdata's metatable being its own `__index`
(`foundation/native/src/userdata.rs:70-81`): `__index` and `__gc`. `__gc` drops the Rust value, a
`Copy` index and address (`actor_bind.rs:25-29`), so a manual call changes nothing in the engine.

### Side effects a READING call still has

- **It makes the IVision.** Every method asks INextBot's getter, "which makes it the first time it
  is asked" (`actor_bind.rs:81-87`); once made, the engine updates it (`:861-864`). On a bot player
  it is made at creation anyway (`sees` true, `main_nextbotplayer.rs:275`), so this matters only for
  a CLuaNextBot attached with `sees` false. GMod's wiki says the same of its own vision methods:
  "Using this function creates the nextbot vision interface which will cause a significant
  performance hit!" ([NextBot:IsAbleToSee](https://wiki.facepunch.com/gmod/NextBot:IsAbleToSee),
  quoted at `docs/ARCHITECTURE.md:1040`).
- **It reaches whatever answers the slot.** Where the binary adopted the vision
  (`engine.NextBotVision`, a copy of the vtable: `native/src/engine/nextbot_bind.rs:1-4`), only
  the slots `CLuaNextBotVision::answers` names go to the binary's vision
  (`native/src/nb_vision/nextbot_vision.rs:780-795`: among `CLuaVision`'s methods,
  `GetTimeSinceVisible`, `GetMaxVisionRange`, `GetMinRecognizeTime`, `GetDefaultFieldOfView`,
  `GetFieldOfView`, `SetFieldOfView`, `IsLineOfSightClear`, `IsLineOfSightClearToEntity`); every
  other slot stays the engine's own (`native/src/nb_player/actors.rs:8-10`). So on such a bot
  `AddKnownEntity`, `ForgetEntity` and `ForgetAllKnownEntities` write the engine's known set,
  which the binary's vision does not read (`nextbot_vision.rs:1704`), and `SetFieldOfView`
  writes the binary's. On a bot player whose class actors its vision (`BOT:ActorComponents`,
  `base_nextbot_player.lua:202-218`, by default `nextbot2.player.actors`' `Vision`),
  `SetFieldOfView` lands in Lua: `lua/nextbot2/player/actors.lua:98` sets
  `inputController.state.vision.fov`.
- `SetMaxVisionRange` raised on a bot player by design (`actor_bind.rs:507-508`); by the vtable
  check at `:512` it is also refused on a CLuaNextBot whose vision the binary adopted (inferred from
  the copied vtable; not seen live).

## 3. GMod's own vision surface

GMod gives no vision object; its NextBot class has five vision methods on the entity, all on
the same IVision `CLuaVision` reaches ([wiki NextBot](https://wiki.facepunch.com/gmod/NextBot);
`docs/ARCHITECTURE.md:1016`, `:1040`). The live smoke holds the two paths to agree
(`ns_smoke.lua:188-199`).

| Method | Verdict |
|---|---|
| `NextBot:IsAbleToSee(ent[, useFOV])` | READING (makes the vision, as above) |
| `NextBot:GetFOV()` | READING |
| `NextBot:SetFOV(fov)` | **MUTATING** |
| `NextBot:GetMaxVisionRange()` | READING |
| `NextBot:SetMaxVisionRange(range)` | **MUTATING** |

They are methods of a CLuaNextBot entity, not of `actor.vision`, and a bot player (a `Player`)
has none of them. The hooks `NEXTBOT:OnEntitySight` and `OnEntitySightLost` are callbacks, not
methods.

## 4. Who calls a mutating one today, by script

Method: every tracked `.lua` in the three repositories, hidden folders included, for a call of the
seven mutating names; then each hit read for its receiver:

    rg -n --hidden --type lua -e '[:.](AddKnownEntity|ForgetEntity|ForgetAllKnownEntities|SetFieldOfView|SetMaxVisionRange|SetFOV)\s*\(' nextsoldier sandcastle wartactics

| Script | `CLuaVision` mutating calls | GMod `NextBot` mutating calls |
|---|---|---|
| `nextsoldier/.workbench/bin/srcds_smoke/ns_smoke.lua` (the live smoke, a test tool) | 5: `SetMaxVisionRange` `:189`, `SetFieldOfView` `:191`, `ForgetAllKnownEntities` `:203`, `AddKnownEntity` `:205`, `ForgetEntity` `:225` | 1: `bot:SetFOV` `:194` |
| everything else in nextsoldier (`lua/`, `examples/`, `tests/`) | 0 | 0 |
| sandcastle (Sandcastle and Wetsands) | 0 | 0 |
| wartactics | 0 | 0 |

**Total: 1 script, 6 calls, all in the live smoke; no game code, example or test in the three
repositories calls a mutating method of `actor.vision` or of GMod's NextBot vision.** No Lua
reaches one by name as a string either (`"AddKnownEntity"` etc.: no hit).

Hits read and set aside, being other receivers:

- `nextsoldier/lua/nextbot2/player/actors.lua:98` `function Vision:SetFieldOfView`: the
  definition the engine's slot calls on a bot player (section 2), not a caller.
- 12 `SetFOV` calls in sandcastle on a `DModelPanel` or a `Player`'s view:
  `gamemodes/sandcastle/gamemode/gui/iconeditor.lua:353, 385, 520, 535, 549, 563, 577`,
  `gamemodes/sandcastle/gamemode/editor_player.lua:335, 353`,
  `gamemodes/wetsands/gamemode/cl_classes.lua:130`, `cl_menu_player.lua:135`,
  `player_class/player_spectator.lua:114`.
- Outside the three repositories, `jaycemod/tests/nextsoldier_player_test.lua:484` calls the
  `Vision` actor table directly, not `actor.vision`.
- The dev workbench's probe `jaycemod/addons/sandcastle_dev/lua/sandcastle_dev/probes/nextsoldier_components_check.lua`
  calls two mutating methods on `actor.vision`: `SetFieldOfView` at line 111 and `SetMaxVisionRange`
  at line 114 (`vision = a.vision`, line 108). It also expects `SetMaxVisionRange` to be refused on a
  soldier whose vision the binary has taken over (line 117). D-12 changes what this probe relies on.

Reading calls of `CLuaVision` are in the same smoke alone (`ns_smoke.lua:188-237`); the
`IsLineOfSightClear` hits in Wetsands' haunting bosses and `ws_bot_soldier` are on an actor port
or an entity (`base_nextsoldier_npc.lua:335`), not on a vision.
