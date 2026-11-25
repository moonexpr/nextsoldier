# Plan: `npc_popctrl_s`, an advanced `npc_combine_s` built on NextBot2

Status: proposal, nothing implemented. PROMPTER approves before the programmer starts.
Revised to the standing constraints: **everything is the Intention system and NextBot2's
components, with no glue code**, and **monitors and event responders are used where they fit**
(the engine's own `TacticalMonitor` and `ScenarioMonitor`, Lua monitors for state, and actions
that answer the engine's events).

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
  behavior   ENT.Behavior = "PopCtrl"      root action, deriving from NextBot2 (pace + look);
             ENT:InitialAction() returns the monitors (section 4)
  legs       none at first (M5: a squad's formation, section 5)
  locomotion native   Chase / Follow / Precise paths, scrambles (jump, climb), Hold, Pace
  body       native   posture (SetCrouching), head (Attend / Focus / Forget), weapons and aim
  vision     native   Look, Events, Enemy, Visible, Recognized, Estimate, Hurt, Hear
  profile    LocomotionDefaults, BodyDefaults, NextBotDefaults, BatteryDefaults, IntentionDefaults,
             and one new table, TacticsDefaults, listed in ENT.ProfileTables
```

All four components stay (`NeededComponents` unchanged: a soldier cuts none). No component is
given or modified except as section 7 says, and only through its interface
(`nextsoldier.components.INTERFACES`).

## 4. The Intention: monitors over a scenario, with event responders

This is TF2's shape, which `behavior/ctfbot.lua` already builds for the flag carrier **by config
alone, no Rust**:

```
PopCtrl (root: pace, look)                                  ENT:InitialAction()
 └ TacticalMonitor   (native)  retreat = Retreat; commands = { take_cover, hold, regroup, ... }
    └ ScenarioMonitor (native)  choose(me) = the duty's place; rechoose = 1 s
        ├ the scenario     DutyPatrol | DutyGuard | DutyBlock | DutyIdle      (section 5)
        └ interrupts       asked EVERY update, in order, each { when(me), action(me), reason }:
             1 FleeGrenade   a live grenade is near
             2 Engage        it has an enemy: a Lua monitor (below)
             3 Investigate   it heard a footstep, or a flashlight lit
```

- **The tactical monitor** is native. It suspends the whole scenario for `Retreat` when the
  intention's `ShouldRetreat` walk answers yes, and for a **command** by name when the engine
  delivers `OnCommandString` (a director's or squad leader's "take cover", "hold", "regroup"),
  each over everything it runs.
- **The scenario monitor** is native. `choose(me)` names the duty; a change of duty starts the
  new one over. The **interrupts** are the combat triggers, not code that polls for them: each
  suspends the duty and, when it is `Done`, the engine **resumes** the duty with `OnResume`. There
  is no "go back to your post" code anywhere.
- **`Engage` is a Lua monitor** (`Action.Monitor`): it **holds the soldier's combat state**
  (the enemy, its last seen spot, what it has tried) and **contains** the action a pure `engage`
  model picks from that state, each update. It is what TF2's monitors are: a holder of state that
  swaps what it contains when what it watches changes.

```
Engage (monitor: threat, last seen, tried cover)
 ├ Attack        hold or move, fire (burst), reload; the weapon's own range stages
 ├ TakeCover     score areas, run, wait hidden
 ├ Ambush        stay down while the enemy is hidden
 ├ Suppress      fire at the last-seen spot
 └ AltFire       launcher grenade / combine ball
```

- **Event responders.** An action answers the engine's events (`INextBotEventResponder`): the
  event goes to the innermost action and out; a response is `TryContinue`, `TryChangeTo`,
  `TrySuspendFor` or `TryDone`. The responders here:

  | Event | Where it is answered | Does |
  |---|---|---|
  | `OnInjured` | `Engage` | `TrySuspendFor(TakeCover)` (`avoiddamage`) |
  | `OnOtherKilled` | `Engage`, `Idle` | takes cover if it saw the soldier die (`runfrom_dead`) |
  | `OnSight`, `OnLostSight` | `Engage` | records the last seen spot; `Attack` to `Suppress` |
  | `OnSound` | `Investigate` | a footstep to walk to (`goto_footstep`) |
  | `OnWeaponFired` | `Idle`, `Engage` | a near shot: take cover (`avoidbullet`), if the engine raises it for GMod bullets |
  | `OnMoveToFailure`, `OnStuck` | `TakeCover`, `Duty*` | pick other cover; give the post up as unreachable |
  | `OnCommandString` | the tactical monitor | a command, by name |
  | `OnKilled` | the root | its last line |

  A **passthrough monitor** (`Action.Passthrough`, left out of the debug stack) holds a responder
  that only listens, so it adds no frame to the tree.
- **How events reach a Lua action.** The engine hands a Lua action `OnInjured`, `OnStuck`,
  `OnCommandString`, `OnMoveToSuccess`, `OnMoveToFailure`, `OnPickUp`, `OnDrop` directly. The
  others (`OnSight`, `OnLostSight`, `OnSound`, `OnOtherKilled`, `OnWeaponFired`, `OnContact`) a
  Lua action hears only if the bot **delivers** them through `engine.Event(bot, name, ...)`,
  which the engine routes by its own priorities, as the legs' `OnLegsHold` already is. Today the
  bot tells only its class's hooks (`VisionTell`). Two ways, settled in the M0 spike (section 9):
  **(a)** `VisionTell` and the death notice deliver each event to the tree as well (one place in
  `base_nextbot2`, a rule of the bot, not of this class); **(b)** a **native** `Act` that lists
  those hooks, typed, in Rust (`act.rs` hears all nineteen), for the ones that need it. (a) first.
- **Return to duty, held legs.** An action that steers the body uses `Action.HoldsLegs` (an
  existing helper), so any legs tree stays put meanwhile.
- **Queries**: `Retreat` and the tree answer `ShouldRetreat` (hurt, outmatched, out of ammo);
  `ShouldHurry` as `NextBot2`'s root does for the battery. The vision component's
  `IsMoreDangerous` asks the class's `OnFetchEnemy(a, b)`: the nearest threat, with a switch
  cost, from a pure `threat` model.
- Every action also runs under `generator.state_chart`'s Behavior in LuaJIT with no engine, so
  monitors, responders and interrupts are unit-tested as the same classes.

## 5. Duty: a scenario, chosen by `choose`, run by a `Duty*` action

TF2's scenario monitor picks **what the bot is for** (fetch the flag, defend the point). A
popctrl soldier is for a duty, so a duty is a **scenario**: the same mechanism, the same
engine-side restart when it changes.

```
Duty (a value, built only by a constructor that refuses a bad one):
  Patrol { route, loop, pause }   place 1  monitors[1] = "DutyPatrol"
  Guard  { object, radius, face } place 2  monitors[2] = "DutyGuard"
  Block  { line, side, warn }     place 3  monitors[3] = "DutyBlock"
  (none)                          sides    "DutyIdle": hold where it stands, as the soldier spawned
```

- `ENT:SetDuty(duty)` stores the value and nothing else. `choose(me)` returns its place; a
  new duty is chosen at the next `rechoose` and **starts over**, as the scenario monitor
  already does. A `Duty*` action reads `me:GetDuty()` once, in `OnStart`.
- **Patrol**: `FollowPath` between stops, `pause` at each (an action's own timer in its state),
  look along the route (`Attend`), loop. **Guard**: hold within `radius` of the object, face as
  declared; the object removed or destroyed is `Done`, and the scenario falls to `DutyIdle`.
  **Block**: stand across the line; an entity entering `warn` is warned by a line and gesture,
  then pressed back, by the soldier's **stance** (`Passive | Warn | Hostile`), which the host sets
  through `nextsoldier.host` (the existing `PlayerFactions` / `FactionEnemy` port), not coded here.
- Each `Duty*` answers `ShouldRetreat` as `no` while it holds a line, so a block does not
  abandon its post to a nuisance, but the tactical monitor still wins when it is truly hurt.
- **A squad of popctrl soldiers** (M5) shares one **order kind** per duty
  (`nextsoldier.squad.orders`): `Places` gives each member its post, the legs tree
  (`ENT.Legs`) walks it there, and the same `Duty*` actions hold it. Optional, after M1.

## 6. Tactical capacities: each as an Action, an event, a query or a profile value

All 39 ConVars are accounted for. "Profile" means a value in a `*Defaults` table read once at
spawn (`OnProfile`) and, for tuning, a `ns_popctrl_*` ConVar read there, never per tick.

| # | Addon behaviour (ConVar) | NextBot2 form |
|---|---|---|
| T1 | Cover search: navmesh areas within `navmesh_pathfinding` / `ainodes_pathfinding` (1500), farther than 270 u, hidden from the enemy; random pick; AI-node fallback | `TakeCover` action over a pure `cover` model that **scores** areas (hidden, reachable, distance) from the navmesh; locomotion `FollowPath`. No `.ain` parse: one source. Radius in `TacticsDefaults` |
| T2 | Take cover when aimed at (`avoidcrosshair`), hurt (`avoiddamage`), enemy within 130 u (`enemytooclose`), a soldier died (`runfrom_dead`), a bullet lands near while idle (`avoidbullet`) | **event responders** (section 4): `OnInjured`, `OnOtherKilled`, `OnWeaponFired` each `TrySuspendFor(TakeCover)`; "aimed at" and "too close" are `Engage`'s own `Update` over its held state. No poll. `OnWeaponFired` is probed first (open question 4) |
| T3 | Suppressing fire (`suppressionfire`): enemy hid, fire at its last spot for about 6 s | `Suppress` action (`SuspendFor` from `Attack` when `Visible(enemy)` turns false), a time-limited state of its own; the magazine from `body.weapons` |
| T4 | Stay in cover / ambush while the enemy is hidden | `Ambush` action: crouch (`body:SetCrouching`), wait; leaves on `OnSight` or a danger heard. (`squad/behaviors/ambush` is the room-sized cousin) |
| T5 | Retreat when hurt (under 30) or alone with an armed enemy (`retreatbehavior`) | the `ShouldRetreat` **query** answered by `Engage`; the native **tactical monitor** suspends the scenario for `Retreat`. Battery exhaustion already feeds the same query |
| T6 | Grenades: throw more, aimed (`improvedgrenade`); flee a live one (`retreat_grenade`) | `AltFire` / `Throw` action; a grenade is an entity the soldier **fears**: `ENT:Disposition` returns `D_FR`, vision raises `OnSight`, and the scenario monitor's first **interrupt** `FleeGrenade` has `when(me)` read what vision saw. No per-tick entity scan |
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
`duty` (the three duty values; M5 adds their order kinds' `Places`), `cover`, `threat`, `engage`
(which combat state follows which, as a table the `Engage` monitor asks), `lines` (chatter rate). Each is built by a constructor
that either returns a valid value or refuses with a **named error** (the caller's fault, or ours).

Changes **outside** the entity, each a rule of its component, none a hook:
1. `senses/sight`: a lit flashlight, and the field of view as a profile value (T10).
2. `body/noise`: a footstep as a `Hear` event kind (T10).
3. `vision` events: near-miss bullets (T2), only if wanted (open question 4).
4. `base_nextbot2`: the bot **delivers** the vision events and a death it witnesses to its tree
   (`engine.Event`), so a Lua responder hears `OnSight`, `OnLostSight`, `OnSound`, `OnOtherKilled`
   (section 4, route (a)). Every NextBot2 gains the delivery; none loses anything.
5. `TacticsDefaults`, and (M5 only) the registration of the three order kinds.

Anything that would make one component call another is refused by design.

## 8. Milestones and acceptance

Every behaviour is test-first (a failing test, then the fix). Actions run in LuaJIT under the
state_chart Behavior, so M1 to M4 need no server.

| M | Deliverable | Acceptance |
|---|---|---|
| M0 | The spike (section 9), then the skeleton: `npc_popctrl_s` spawns, holds a weapon, idles; `PopCtrl` root, `Idle`, `Engage` (attack only) | spawns on `gm_construct`; the `base_nextbot2` inspector shows `PopCtrl > PopCtrlMonitor > Idle`; no Lua errors |
| M1 | `Duty` values, `SetDuty`, `choose`, the three `Duty*` actions in the `ScenarioMonitor` under the `TacticalMonitor` | tests: a bad duty refused with a named error; patrol visits stops in order and loops; guard stays within radius; block never crosses; a changed duty starts over; the duty resumes after an interrupt |
| M2 | The `Engage` monitor and its actions (`Attack`, `TakeCover`, `Ambush`, `Suppress`), the `Retreat` command and `ShouldRetreat`, `OnInjured` / `OnSight` responders; `threat`, `cover`, accuracy | scenario tests with a fake nav and a fake vision; a live check: with an enemy it takes cover, fires, retreats at low health, and resumes its patrol afterwards |
| M3 | Vision rules (flashlight, footstep, FOV), the `FleeGrenade` and `Investigate` interrupts, `OnOtherKilled` / `OnSound` / `OnWeaponFired` responders | sight tests; a grenade within range is fled, and never thrown at a friend |
| M4 | `AltFire`, grenade throw, chatter, all `ns_popctrl_*` | each ConVar read once, in `OnProfile`; documented in `docs/popctrl.md` |
| M5 | A squad of them on a shared duty order kind, with legs | members take distinct places; the leader's radio calls; commands reach them as `OnCommandString` |

Verification also covers a tick cost within `docs/PERFORMANCE.md`'s 32-agent budget (no per-tick
class scans exist to remove), the Wine smoke run for M0, and clubrandom's in-game check for M1.

## 9. First spike (M0): three questions, each settled by a test

1. **What runs the look and the weapon ranges?** `base_nextsoldier`'s root, `NextSoldier`, runs
   the Lua intention each update (`VisionLook`, then chase / avoid / attack by range). `PopCtrl`
   decides itself, so it must not run that too. **(a)** `PopCtrl` derives from `NextBot2` (pace)
   and its `Update` does the one `VisionLook` step; `Engage` owns chase, avoid and attack
   (preferred). **(b)** it derives from `NextSoldier` and its actions claim the class hooks
   (`OnChaseEnemy` ... return true).
2. **How do the non-direct events reach a Lua action?** Try route (a) of section 4 (the bot
   delivers through `engine.Event`) against route (b) (a native `Act`). The repo's `EventProbe`
   (`probe` feature, `run_srcds_smoke.sh`) notes every hook an action hears, and **also answers
   whether the engine raises `OnWeaponFired` for GMod bullets** (open question 4).
3. **Does the tree stack as drawn?** `engine.TacticalMonitor` > `engine.ScenarioMonitor` returned
   from `ENT:InitialAction()` under `PopCtrl`'s root, as `ctfbot.lua` does for a bot player. A
   NextBot's `InitialAction` takes an engine action; the spike confirms it takes the native ones.

## 10. Integration in clubrandom (after M1)

- A `features/guards` unit for `npc_popctrl_s` in place of the VJ stand-ins, with a post's stance
  mapped to the soldier's `Stance` and its position as the duty (`info_aigoal_guard_post`).
- Block duties in place of spawned `npc_metropolice` in `maps/gm_mobenix_v3_final/sv.lua`.
- Submodule order: commit in `nextsoldier`, then move the pointer in clubrandom.

## 11. Risks and open questions for PROMPTER

1. **Duty as a scenario** (the soldier's own, one at a time) with squads' order kinds later (M5).
   Confirm, or say if a duty should be a squad order from the start.
2. **Hostile factions and default `Stance`.** Which factions are hostile by default, and should
   `Block` default to Warn? (My default.)
3. **Grenade and combine-ball entities** come from the host (`npc_grenade_frag`,
   `prop_combine_ball`). Confirm.
4. **Bullet near-miss (`avoidbullet`)** needs `OnWeaponFired`. If the engine does not raise it
   for GMod bullets (the spike probes it), it is a new vision event kind, or dropped. Which?
5. The nextsoldier `CLAUDE.md` is Rust-oriented; this Lua follows the repo's Lua style.
6. **Licence / provenance.** The source addon was removed from Steam and has no licence. This is a
   behaviour-level clean-room port; the extracted copy stays out of the repo. Say if you would
   rather not model it at all.
7. **Linux builds don't bind the native engine** (`unbound.rs`); live checks need win64 or the
   Wine smoke harness.

## 12. Suggested first step

M0 (the spike and skeleton) and M1 (the duty as a scenario under the native monitors): the
metropolice-like role on its own, while combat waits on questions 2 to 4.
