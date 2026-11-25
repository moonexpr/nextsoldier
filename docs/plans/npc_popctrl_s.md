# Plan: `npc_popctrl_s`, an advanced `npc_combine_s` built on NextBot2

Status: proposal, nothing implemented. PROMPTER approves before the programmer starts.
Revised to the standing constraint: **everything is the Intention system and NextBot2's
components, with no glue code.**

## 1. What is being asked

One entity, `npc_popctrl_s`, that fights with the tactics of the Workshop addon "Realistic
Combine Soldier AI: Remastered" (3500863715) and can be given a **duty** like
`npc_metropolice`: patrol a route, guard an object, or block passage into an area.

The addon was recovered with `steamcmd +workshop_download_item 4000 3500863715` (one file,
`orun/combine_ai.lua`, 39 ConVars). It is read here for **what** each behaviour does. None of its
code is copied or ported: it hooks the engine's `npc_combine_s` with a `Think` poll over every
instance, `timer.Simple` chains, engine schedules (`SetSchedule(SCHED_*)`) and writes to engine
fields (`SetSaveValue`). That is exactly the glue this plan excludes. Its page was removed from
Steam and has no licence, so this is a clean-room reimplementation (risk 6).

## 2. The rule: what "no glue" means here

| Not allowed | Instead (NextBot2) |
|---|---|
| `hook.Add("Think")` / `OnEntityCreated` scanning a class | the bot's own tree: `Update` of the action that is running |
| `timer.Simple` chains for delays and bursts | an action's state (`OnStart` time, `Update` interval) and `ChangeTo` / `SuspendFor` / `Done` |
| a behaviour as a callback on a hook | a registered `Action` (`action_registry`, `Action.Extend`) in the tree |
| reacting by polling for a change | the engine's **events** an action answers: `OnInjured`, `OnSight`, `OnLostSight`, `OnContact`, `OnOtherKilled`, `OnMoveToFailure`, `OnStuck`, `OnCommandString` |
| asking "should I retreat / hurry" from outside | the engine's **queries** the tree answers: `ShouldRetreat`, `ShouldHurry` (innermost action first), others by name through `engine.Query` |
| writing engine NPC fields or schedules | none exist: the intention decides, then asks a component through the bot |
| one component calling another | each asks the **bot**, which asks the other (`nextsoldier.components`) |
| a wrapper or port around a hook to adapt it | a typed value (a model) the action asks; no adapter layer |

A class changes the bot by **declaring**: `ENT.Behavior`, `ENT.Legs`, `ENT:InitialAction`, the
`*Defaults` profile tables, and, where it must, `ENT.Components` / `ENT.Cut`. It does not wire.

## 3. Composition

```
npc_popctrl_s   ENT.Base = "base_nextsoldier"   (relations, weapons, aim; on base_nextbot2)
  behavior   ENT.Behavior = "PopCtrl"      root action, deriving from NextBot2 (pace + look)
  legs       ENT.Legs     = "PopCtrlLegs"  the tree beside it: the duty (section 5)
  locomotion native   Chase / Follow / Precise paths, scrambles (jump, climb), Hold, Pace
  body       native   posture (SetCrouching), head (Attend / Focus / Forget), weapons and aim
  vision     native   Look, Events, Enemy, Visible, Recognized, Estimate, Hurt, Hear
  profile    LocomotionDefaults, BodyDefaults, NextBotDefaults, BatteryDefaults, IntentionDefaults,
             and one new table, TacticsDefaults, listed in ENT.ProfileTables
```

All four components stay (`NeededComponents` unchanged: a soldier cuts none). No component is
given or modified except as section 7 says, and only through its interface
(`nextsoldier.components.INTERFACES`).

## 4. The Intention: the main tree (decisions)

TF2 shape: a monitor holds the soldier's state and contains one action; what it watches
changes what it contains. Same here, in Lua first (`Action.Monitor`), so every action also runs
under `generator.state_chart`'s Behavior **in LuaJIT tests with no engine**: "the same classes
either way".

```
PopCtrl (root: pace, look)                       InitialAction
 └ PopCtrlMonitor                                 holds state; Update picks what it contains
     ├ Idle        the soldier at rest: hears footsteps, sees flashlights; the duty runs in the legs
     └ Engage      SuspendFor'd on an enemy; Done when it is gone, so the engine resumes Idle
         ├ Attack      hold or move, fire (burst), reload; the weapon's own range stages
         ├ TakeCover   score areas, run, wait hidden        ┐ each is a state: ChangeTo / SuspendFor,
         ├ Ambush      stay down while the enemy is hidden  │ the engine suspends and resumes them;
         ├ Suppress    fire at the last-seen spot           │ no timers
         ├ Retreat     back to cover and reload             │
         ├ FleeGrenade run from a live grenade              │
         └ AltFire     launcher grenade / combine ball      ┘
```

- **Return to duty is the engine's, not ours.** Engage ends with `Done`; Idle and the legs
  resume with `OnResume`. No "go back to your post" code.
- **Legs are held when combat moves the body.** An Engage action that steers the soldier uses
  `Action.HoldsLegs`, as the repo already does (`HoldLegs` on `OnStart`, released on `OnEnd`, let go
  while suspended). The duty never walks a soldier off mid-fight.
- **Queries**: `PopCtrl` answers `ShouldRetreat` (hurt, outmatched, out of ammo) and
  `ShouldHurry`, as `NextBot2`'s root does for the battery.
- **Threat choice** is the vision component's `IsMoreDangerous`, which asks the class's
  `OnFetchEnemy(a, b)`: the nearest threat, with a switch cost, from a pure `threat` model.
- Lines are said by an action's own `OnStart` (section 6, T13); there is no chatter loop.

## 5. Duty: the legs tree, as squad **orders**

The repo already has this shape: a squad **order kind** registers the leggings' action it runs
(`nextsoldier.squad.orders` `Register{ kind, action, awaiting, underway }`), as `occupy`,
`ambush` and `fortify` do. A duty is three more kinds, so a lone soldier and a squad of them
use one mechanism, and a squad gets its members' places for free.

```
Duty (a value, built only by a constructor that refuses a bad one):
  Patrol { route, loop, pause }   -> order kind "patrol"   Places: stops split among members
  Guard  { object, radius, face } -> order kind "guard"    Places: a ring round the object
  Block  { line, side, warn }     -> order kind "block"    Places: spread along the line
```

- Each kind is `Orders.Kind()` with the order contract (`Places(members, spacing, admit,
  admitAt)`, plus its own steps) and registers its legs action: `LegsDutyPatrol`,
  `LegsDutyGuard`, `LegsDutyBlock`, deriving from `Legs`, and going back to ease when the order
  changes or ends (`Legs.OnOrders`).
- The entity answers the legs' seam (`LegsOrder`, `LegsSense`, `LegsPlace`, `LegsHeadFor`,
  `LegsSay`, `LegsAdmit`, ...) from its own state: `ENT:SetDuty(duty)` stores the order and that
  is all. It is the seam's implementation, not an adapter around a hook.
- **Patrol**: walk the places in order, `pause` at each (`LegsHeadFor(spot, GAIT.WALK)`), look
  along the route (`Attend`), loop. **Guard**: hold within `radius` of the object, face as
  declared; the object removed or destroyed ends the order (`Done`) and the soldier is at ease.
  **Block**: stand across the line; an entity entering `warn` is warned by a line and gesture,
  then pressed back, by the soldier's **stance** (`Passive | Warn | Hostile`), which the host sets
  through `nextsoldier.host` (the existing `PlayerFactions` / `FactionEnemy` port), not coded here.
- A **squad of popctrl soldiers** shares one order: `Places` gives each member its post; the
  leader's `Lead` and the radio (`squad/comms/radio`) already exist.

## 6. Tactical capacities: each as an Action, an event, a query or a profile value

All 39 ConVars are accounted for. "Profile" means a value in a `*Defaults` table read once at
spawn (`OnProfile`) and, for tuning, a `ns_popctrl_*` ConVar read there, never per tick.

| # | Addon behaviour (ConVar) | NextBot2 form |
|---|---|---|
| T1 | Cover search: navmesh areas within `navmesh_pathfinding` / `ainodes_pathfinding` (1500), farther than 270 u, hidden from the enemy; random pick; AI-node fallback | `TakeCover` action over a pure `cover` model that **scores** areas (hidden, reachable, distance) from the navmesh; locomotion `FollowPath`. No `.ain` parse: one source. Radius in `TacticsDefaults` |
| T2 | Take cover when aimed at (`avoidcrosshair`), hurt (`avoiddamage`), enemy within 130 u (`enemytooclose`), a soldier died (`runfrom_dead`), a bullet lands near while idle (`avoidbullet`) | engine **events** the Engage actions answer with `TryChangeTo(TakeCover)`: `OnInjured`, `OnOtherKilled`; "aimed at" and "too close" in `Attack:Update` (it runs every update; no poll). Near-miss: a vision event kind (open question 4) |
| T3 | Suppressing fire (`suppressionfire`): enemy hid, fire at its last spot for about 6 s | `Suppress` action (`SuspendFor` from `Attack` when `Visible(enemy)` turns false), a time-limited state of its own; the magazine from `body.weapons` |
| T4 | Stay in cover / ambush while the enemy is hidden | `Ambush` action: crouch (`body:SetCrouching`), wait; leaves on `OnSight` or a danger heard. (`squad/behaviors/ambush` is the room-sized cousin) |
| T5 | Retreat when hurt (under 30) or alone with an armed enemy (`retreatbehavior`) | the `ShouldRetreat` **query** answered by `PopCtrl`; a `Retreat` action under it. Battery exhaustion already feeds the same query |
| T6 | Grenades: throw more, aimed (`improvedgrenade`); flee a live one (`retreat_grenade`) | `AltFire` / `Throw` action; a grenade is an entity the soldier **fears**: `ENT:Disposition` returns `D_FR`, vision raises `OnSight`, `FleeGrenade` answers it. No per-tick entity scan |
| T7 | SMG launcher grenade (`allowsmg_grenade`), AR2 combine ball and head aim (`eliteAR2`, `elite_head`) | `AltFire` rules per weapon class (`body/weapons`); needs the host's grenade / ball entity |
| T8 | Shotgunners hold range; squad shoots from far away (`improvedshotgunners`, `shoot_long`) | the weapon's own `IntentionDefaults` ranges (`ReachEnemyRange` ... `RangeAttackRange`) read by `Attack`; no special case |
| T9 | Nearest target (`target_nearest`) | `OnFetchEnemy` from the `threat` model, with a switch cost (the addon flickers) |
| T10 | Senses: FOV 75 (`fov`); a lit flashlight within 1365 u gives the player away (`flashlight_detection`); go to a footstep within 2048 u (`goto_footstep`); forget an enemy out of the world (`nerf_omniscient`) | the **vision component**: FOV and the flashlight rule in `senses/sight`; the footstep in `body/noise` to `Hear` to an `Idle` action answering the sound; the world-bounds forget in `Forget`. These are rules of the senses, not of the entity |
| T11 | Accuracy 1 to 5 by range; more shots per burst; more than 2 shooters (`weaponaccuracy`, `moregunshots`, `morethantwoshoot`) | the host's `Marksmanship` port, by a profile level and range band; burst length in `TacticsDefaults`; no 2-shooter cap exists here |
| T12 | Body: speed x1.15 (`movementspeed`), crouch to reload (`reloadlow`), crouch-walk unseen (`stealthbehavior`), jump / climb (`allowjump`, `allowclimb`), shoot while moving, +50 health, fast melee x1.5, damage scalars | `LocomotionDefaults` (`WalkSpeed` / `RunSpeed`, `SprintJumps`, `ClimbLedges`); `body:SetCrouching` from `Reload` / `Stealth` states; `NextBotDefaults.SpawnHealth`; `ENT:OnDealtDamage` (an existing seam) for the scalars; melee rate in `BodyDefaults` |
| T13 | Chatter (`morechatter`) | each action says its line in `OnStart` through `responserules`; the rate limit lives in the line's model, not a timer |
| T14 | Master switch (`addon`) | `ns_popctrl_enable` read at spawn |

Core combat: T1 to T5, T8, T9, T11. T6, T7, T10 and T13 follow.

## 7. Models, and what is touched outside the entity

Pure Lua, immutable, no GMod globals, tested under LuaJIT (`lua/nextsoldier/popctrl/`):
`duty` (the three duty values and their order kinds' `Places`), `cover`, `threat`, `engage`
(which state follows which, as a table), `lines` (chatter rate). Each is built by a constructor
that either returns a valid value or refuses with a **named error** (the caller's fault, or ours).

Changes **outside** the entity, each a rule of its component, none a hook:
1. `senses/sight`: a lit flashlight, and the field of view as a profile value (T10).
2. `body/noise`: a footstep as a `Hear` event kind (T10).
3. `vision` events: near-miss bullets (T2), only if wanted (open question 4).
4. `TacticsDefaults` and the registration of the three order kinds.

Anything that would make one component call another is refused by design.

## 8. Milestones and acceptance

Every behaviour is test-first (a failing test, then the fix). Actions run in LuaJIT under the
state_chart Behavior, so M1 to M4 need no server.

| M | Deliverable | Acceptance |
|---|---|---|
| M0 | The spike (section 9), then the skeleton: `npc_popctrl_s` spawns, holds a weapon, idles; `PopCtrl` root, `Idle`, `Engage` (attack only) | spawns on `gm_construct`; the `base_nextbot2` inspector shows `PopCtrl > PopCtrlMonitor > Idle`; no Lua errors |
| M1 | `Duty` values, three order kinds and legs actions; `SetDuty` | tests: a bad duty refused with a named error; patrol visits places in order and loops; guard stays within radius; block never crosses; a duty ended by `Done`; the duty resumes after combat |
| M2 | `Engage`: `Attack`, `TakeCover`, `Ambush`, `Suppress`, `Retreat`, `ShouldRetreat`; `threat`, `cover`, accuracy | scenario tests with a fake nav and a fake vision; a live check: with an enemy it takes cover, fires, retreats at low health, and resumes its patrol afterwards |
| M3 | Vision rules (flashlight, footstep, FOV), `FleeGrenade`, `OnOtherKilled` | sight tests; a grenade within range is fled, and never thrown at a friend |
| M4 | `AltFire`, grenade throw, chatter, all `ns_popctrl_*` | each ConVar read once, in `OnProfile`; documented in `docs/popctrl.md` |
| M5 | A squad of them on a shared duty order | members take distinct places; the leader's radio calls |

Verification also covers a tick cost within `docs/PERFORMANCE.md`'s 32-agent budget (no per-tick
class scans exist to remove), the Wine smoke run for M0, and clubrandom's in-game check for M1.

## 9. First spike (M0): what runs the look and the weapon ranges

`base_nextsoldier`'s own root, `NextSoldier`, runs the Lua intention each update (`VisionLook`,
then chase / avoid / attack by range). `PopCtrl` makes its own decisions, so it must not run that
too. Two ways, settled by a test before M0 finishes:
- **(a)** `PopCtrl` derives from `NextBot2` (pace) and its `Update` does the one `VisionLook` step
  the intention did; Engage owns chase, avoid and attack. (Preferred.)
- **(b)** `PopCtrl` derives from `NextSoldier` and its actions claim the class hooks
  (`OnChaseEnemy` ... return true).

Also in the spike: the native `TacticalMonitor` + `ScenarioMonitor` (a chooser, once a second)
against a Lua `Action.Monitor` for the monitor. The tree is the same either way.

## 10. Integration in clubrandom (after M1)

- A `features/guards` unit for `npc_popctrl_s` in place of the VJ stand-ins, with a post's stance
  mapped to the soldier's `Stance` and its position as the duty (`info_aigoal_guard_post`).
- Block duties in place of spawned `npc_metropolice` in `maps/gm_mobenix_v3_final/sv.lua`.
- Submodule order: commit in `nextsoldier`, then move the pointer in clubrandom.

## 11. Risks and open questions for PROMPTER

1. **Order kinds for a lone soldier.** Squad orders assume a leader and members. A single soldier
   is a squad of one: confirm that is acceptable, or say if a duty should be a tree of its own.
2. **Hostile factions and default `Stance`.** Which factions are hostile by default, and should
   `Block` default to Warn? (My default.)
3. **Grenade and combine-ball entities** come from the host (`npc_grenade_frag`,
   `prop_combine_ball`). Confirm.
4. **Bullet near-miss (`avoidbullet`)** is not an engine event. It is a new vision event kind, or
   dropped. Which?
5. The nextsoldier `CLAUDE.md` is Rust-oriented; this Lua follows the repo's Lua style.
6. **Licence / provenance.** The source addon was removed from Steam and has no licence. This is a
   behaviour-level clean-room port; the extracted copy stays out of the repo. Say if you would
   rather not model it at all.
7. **Linux builds don't bind the native engine** (`unbound.rs`); live checks need win64 or the
   Wine smoke harness.

## 12. Suggested first step

M0 (the spike and skeleton) and M1 (the duty as order kinds): the metropolice-like role on its
own, while combat waits on questions 2 to 4.
