# Plan: `npc_popctrl_s`, an advanced `npc_combine_s` on `base_nextbot2`

Status: proposal, nothing implemented. PROMPTER approves before the programmer starts.

## 1. What is being asked, and what I assumed

Build one NextBot2 entity, `npc_popctrl_s`, that fights like the Workshop addon
"Realistic Combine Soldier AI: Remastered" (3500863715) makes `npc_combine_s` fight,
and that can also be given a **duty** like `npc_metropolice`: patrol a route, guard an
object, or block passage into an area.

Assumptions (say if any is wrong):

1. **The source addon was recovered.** Steam's page for item 3500863715 is removed, but
   `steamcmd +workshop_download_item 4000 3500863715` still serves the archive (103 KB,
   `orun/combine_ai.lua`, 1579 lines, by "kenni"). It is **one server Lua file that hooks
   the engine's `npc_combine_s`**: 39 ConVars (`remastered_realistic_combine_ai_*`), a 0.09 s
   throttled `Think` over every `npc_combine_s`, and the engine's own schedules
   (`SetSchedule(SCHED_AMBUSH / SCHED_SHOOT_ENEMY_COVER / SCHED_TAKE_COVER_FROM_ORIGIN ...)`)
   plus `SetSaveValue` writes to engine NPC fields (`m_nShots`, `m_CurrentWeaponProficiency`,
   `m_iMySquadSlot` ...). **None of that transfers**: `npc_popctrl_s` has no engine schedules,
   so each behaviour is re-implemented as a NextSoldier `Action` or model. Section 3 is the
   behaviour list taken from that file. It is a clean-room port: I port what each behaviour
   *does*, and copy none of its code. The author's page was removed by Steam, so licence is
   unclear: see risk 6.
2. **"Single entity"** means one entity class with no helper NPCs. Shared logic still lives
   in pure modules, as this repo does everywhere.
3. **Home:** the entity goes in `nextsoldier` (`lua/entities/npc_popctrl_s/`), because it
   is generic and the base is here. clubrandom wires it in later (section 8).
4. "popctrl" reads as "population control", the metropolice-like role. Name kept as given.

## 2. What already exists (so we don't rebuild it)

| Need | Already in NextSoldier |
|---|---|
| Entity base, components, engine `Action` root | `base_nextbot2`, `base_nextsoldier` |
| Weapons, aim, magazine, gaze, gestures, voice | `sv_weapons`, `sv_aim`, `body/*`, `responserules` |
| Sight, hearing, attention | `senses/sight`, `body/noise`, `body/attention` |
| Pathing, doors, ladders, leaps, stairs | `locomotion/*`, `world/*` |
| Squads: muster, fall back, assault, ambush, occupy, fortify, radio | `behavior/group_identity`, `gib_behaviors`, `squad/*` |
| Patrol between stops, hold a post, stack up | `LegsPatrol`, `LegsStationary`, occupy's `LegsGuard`/`LegsHold` |

**Gaps** (a grep for cover, grenade, flank and suppress finds no combat-tactics module here;
those live in the host, jaycemod `features.aiwar.ns_behaviors`):

- cover choice, peek-and-shoot, flanking, suppressing fire, grenade throw and grenade flush
- a retreat that starts on its own (not just "exhausted" or squad fall-back)
- a **duty** concept for a lone soldier (patrol / guard / block)
- warn-then-engage rules for a law-enforcement role (metropolice style)

## 3. Tactical capacities to build (the "advanced" part)

Taken from the addon's 39 ConVars and its logic. "Addon" is what it does on the engine NPC;
"Here" is the NextSoldier equivalent. Each becomes a pure model plus an `Action` in
`lua/nextsoldier/tactics/`, with a ConVar of the same meaning (`ns_popctrl_*`).

| # | Capacity (addon ConVar) | Addon does | Here |
|---|---|---|---|
| T1 | **Cover search** (`navmesh_pathfinding`, `ainodes_pathfinding` = 1500) | scores navmesh areas within 1500 u of the enemy, over 270 u from it and out of its view cone (55°, 6000 u); falls back to parsed `.ain` AI nodes when no navmesh; picks one at random, runs there | `tactics/cover.lua`: score nav areas by hidden-from-enemy, not underwater, reachable (`FollowPath`); pick best, not random; radius cap as a ConVar. No `.ain` parsing: the navmesh is the one source |
| T2 | **Take cover on trigger**: `avoidcrosshair` (player aims at me), `avoiddamage`, `enemytooclose` (≤130 u), `avoidbullet` (impact ≤245 u while idle/alert), `runfrom_dead` (saw a soldier die) | each calls the cover search when not already moving | one `CoverTrigger` enum fed by sight, damage, bullet and death events; one controller reacts to any |
| T3 | **Suppressing fire** (`suppressionfire`) | enemy lost behind cover: traces 26 directions round its last spot, finds a visible impact point, fires there 1 to 3 s after losing sight, for up to 6 s, stops when enemy is seen | `tactics/suppress.lua`: fire at last-seen point within burst/magazine limits |
| T4 | **Stay in cover / ambush** | while trying to get a line of fire and the enemy is hidden, wait crouched in ambush; leave when the enemy is seen or danger is heard | `Ambush` action (`squad/behaviors/ambush.lua` is a squad cousin) |
| T5 | **Retreat** (`retreatbehavior`) | below 30 health, or alone with an armed enemy: move to cover, stay down, call out | retreat model driven by health and squad count; `responserules` line |
| T6 | **Grenades** (`improvedgrenade`, `retreat_grenade`) | throws more, aimed with a computed arc, forced target every 0.3 s; flees a live `npc_grenade_frag` within 200 u | `GrenadePort` (spawn/throw) and a `FleeGrenade` trigger |
| T7 | **Weapon specials** (`allowsmg_grenade`, `eliteAR2`, `elite_head`) | SMG1 soldiers randomly fire a launcher grenade; AR2 elites fire combine balls, aimed at the head | per-weapon `AltFire` rules; needs the host's grenade/ball entity |
| T8 | **Shotguns** (`improvedshotgunners`, `shoot_long`) | no rushing: stay at range and attack at 0.3 s after seeing; squad members fire from far away (≤6000 u) | range profile in `IntentionDefaults` (`ReachEnemyRange` etc.) |
| T9 | **Targeting** (`target_nearest`) | each tick, switches to the nearest visible known enemy | `ThreatChoice` with hysteresis (the addon flickers) |
| T10 | **Senses**: `fov` (75°), `flashlight_detection` (player's lit flashlight in view within 1365 u becomes the enemy), `goto_footstep` (go to a footstep ≥0.5 volume within 2048 u when idle), `nerf_omniscient` (forget an enemy out of the world) | engine FOV and sound hook | already in `senses/sight` and `body/noise`; add flashlight and footstep rules and a world-bounds forget |
| T11 | **Accuracy and shots** (`weaponaccuracy` 1-5, `moregunshots`, `morethantwoshoot`) | proficiency by range (far over 900 u, else close; 0 while suppressing; shotgun at 5 gets -10); more shots per burst; more than 2 shooters per squad | `sv_aim` spread by range band; burst length; remove the 2-shooter cap |
| T12 | **Body**: `movementspeed` 1.15, `reloadlow` (crouch to reload), `stealthbehavior` (crouch-walk when not seen, unseen and no danger), `allowjump`, `allowclimb`, `allow_shoot_while_moving`, `additionalhealth` +50, `fastmelee` ×1.5, `damage_*` scalars (smg1 1, ar2 1, shotgun 2) | engine capability bits, playback rate, damage scale in `EntityTakeDamage` | `CalcDesiredSpeed`, `base_nextbot2` jumps/climbs, `OnDealtDamage` scale, health in `Initialize` |
| T13 | **Chatter** (`morechatter`) | plays a sentence every 3 s while it has an enemy | `responserules` with a rate limit |
| T14 | **Master switch** (`addon`) | turn the whole thing off | `ns_popctrl_enable` |

Core combat loop: T1 to T5, T9, T11. T6 to T8, T10 and T13 can ship after.

Things the addon does that I would **not** copy: random cover pick (no scoring), a 0.09 s poll
of every NPC by class (the entity owns its own tick instead), and writes to engine fields, which
this base does not have.

## 4. Duties: patrol, guard, block (the metropolice-like part)

A duty is a **value**, built once from raw input and never re-checked afterwards (parse, don't
validate). Everything downstream trusts the type.

```
Duty = Patrol { route: [Point], loop: bool, pause: seconds }
     | Guard  { object: Entity-handle, radius: units, facing: object|outward }
     | Block  { line: Segment, side: Vec,  warn_range, stand_off }   -- a doorway or corridor
```

- `Duty.New(kv)` builds from map keyvalues or a spawn table and refuses a bad route (fewer
  than 2 points), a nonpositive radius, or a degenerate line. The refusal is a named error, so
  the spawner learns of it.
- **Patrol** extends `LegsPatrol`: walk stops, `pause` at each, look along the route's
  direction, break off for an enemy, return to the nearest stop afterwards.
- **Guard**: hold within `radius` of the object, face outward or toward it, walk a small
  circuit round it, never leave when the enemy is outside `radius + leash`; if the object is
  destroyed or removed, fall back to Patrol of the last circuit, then idle.
- **Block**: stand on `side` of `line` at `stand_off`. A non-hostile entity that crosses
  `warn_range` is warned (line + gesture), then on repeated entry shoved or shot,
  per a `Stance`:
  `Stance = Passive | Warn | Hostile`, decided by the host through the existing
  `nextsoldier.host` port (a `PlayerFactions`-style call), not hard-coded here. Metropolice
  semantics ("move along", "get back") map to `responserules`.
- **Duty and combat**: a duty is the soldier's *idle* behaviour. Combat preempts it; when the
  enemy is gone it returns to the duty's anchor, never wandering past it (`Guard` and `Block` are
  anchored; `Patrol` resumes at the nearest stop).

## 5. Architecture (relationships first)

```
host (mode) ──Duty + Stance──▶ ENT npc_popctrl_s
                                 ├─ PopCtrl (Action root, extends NextSoldier)
                                 │    ├─ Idle(duty) → LegsPatrol / Guard / Block actions
                                 │    └─ Combat → T1..T10 actions (cover, flank, retreat...)
                                 ├─ model: tactics/*.lua, duty.lua  (pure, immutable, no GMod globals)
                                 └─ I/O ports: Cover scoring over nav + trace, GrenadePort, VoicePort
```

- **Models are pure Lua** under `lua/nextsoldier/popctrl/` (`duty.lua`, `cover.lua`,
  `flank.lua`, `threat.lua`, `retreat.lua`), tested under LuaJIT, in the same style as the
  repo's existing models.
- **Controllers only coordinate**: the `PopCtrl` action asks the models and drives the body.
- **I/O behind interfaces**: nav queries, traces, grenade spawn, and sound are passed in as
  ports. Tests use fakes; the entity wires the real ones in one composition root
  (`ENT:Initialize`).
- **One entity**: `npc_popctrl_s` derives from `base_nextsoldier`, sets `ENT.Behavior =
  "PopCtrl"`, keeps all components (`NeededComponents` unchanged), and adds `ENT:SetDuty`,
  `ENT:GetDuty`, `ENT:SetStance`.
- **Native module**: not required. All of this is Lua on the engine `Action` root, which needs
  the binary only as `base_nextbot2` already does. Rust is touched only if profiling (section 7)
  shows a per-tick hot spot.
- **Errors**: `DutyError` (caller's fault: bad route/object), and server faults propagate. No
  silent fallback if an object handle goes stale: the soldier says so and drops to Patrol or
  Idle on purpose, as a documented transition.

## 6. Milestones

Every item is test-first: a failing test, then the fix, per the code-style rule.

| M | Deliverable | Acceptance |
|---|---|---|
| M0 | Skeleton: `npc_popctrl_s` spawns, holds a weapon, idles, is hostile to the right faction, appears in the spawn menu as an NPC | spawns on `gm_construct` and `gm_mobenix_v3_final`, no Lua errors, `base_nextbot2` inspector shows its action stack |
| M1 | `Duty` model + Patrol/Guard/Block idle actions | LuaJIT tests: bad duties refused with named errors; a Patrol visits stops in order and loops; Guard stays within radius over a long run; Block never crosses its line |
| M2 | Combat core: T9 target choice, T1/T2 cover and triggers, T3 suppress, T4 ambush, T5 retreat, T11 accuracy | scenario tests with a fake nav (cover score, target switch cost); live `check` script where a soldier with 1 enemy takes cover, fires, retreats when hurt |
| M3 | Squad play: advance/leapfrog and flank (beyond the addon; optional), search after losing the enemy | two soldiers advance with one always covering; flank path avoids sight cone in a scripted room |
| M4 | T6 grenades, T7 weapon specials, T10 senses (flashlight, footsteps), T13 chatter | grenade thrown only at an enemy in cover within range, never at a friend; chatter rate limited |
| M5 | T8, T12, T14 and the remaining `ns_popctrl_*` ConVars (speed, accuracy, search radius, chatter) and a `docs/popctrl.md` page | each ConVar read once at startup or by name, defaults documented |

## 7. Verification

- LuaJIT pure tests for every model (`tests/lua/popctrl_*_test.lua`), including edge cases as
  they occur to us: empty route, route with duplicate points, object removed mid-patrol, enemy
  appears while pausing at a stop, line crossed twice in one frame, no cover found, friend in
  the grenade's blast.
- A live smoke through the existing `run_srcds_smoke.sh` path for M0 and the M2 scenario, plus
  clubrandom's `check_trip`-style in-game run for M5.
- Performance: measure against `docs/PERFORMANCE.md`'s 32-agent setup; cover scoring is
  cached per enemy position bucket and recomputed on change, not every tick.
- `cargo test` stays green if native code is touched (it should not be).

## 8. Integration in clubrandom (after M1)

- A `features/guards` unit entry for `npc_popctrl_s` (a stand-in for the VJ units there), with
  its post's stance mapped to a `Stance` and its post's position as the duty anchor
  (`info_aigoal_guard_post` already holds a post).
- Block duties for zone enforcement could replace `npc_metropolice` in
  `maps/gm_mobenix_v3_final/sv.lua` where that file spawns officers.
- Submodule order: commit in `nextsoldier` first, then update the pointer in clubrandom.

## 9. Risks and open questions for PROMPTER

1. **Source addon recovered** (section 1); this is settled unless you want a different
   scope (T7 launcher/combine-ball needs host entities).
2. **Weapons/relationships**: the Combine faction rules come from the host. Which factions
   should `npc_popctrl_s` treat as hostile by default for the Workshop-style fight, and which
   `Stance` should a Block duty take by default? (My default: Warn.)
3. **Grenade support** needs a grenade entity the host spawns; HL2's `npc_grenade_frag` is
   assumed. Confirm that's acceptable.
4. **Linux builds don't bind the native engine** (`unbound.rs`), so none of this runs there; the
   live checks need the win64 server or the Wine smoke harness.
5. The nextsoldier `CLAUDE.md` is Rust-oriented (doc comments, no `unwrap`); the Lua here
   follows the repo's existing Lua style instead. Say if you want it otherwise.
6. **Licence / provenance.** Steam removed the item for guideline violations, and it carries no
   licence. The plan ports behaviours as a clean-room reimplementation and copies no code. The
   extracted copy stays outside the repo. Say if you'd rather not model it at all.

## 10. Suggested first step

M0 + M1 only, behind approval: the entity, the `Duty` value with its refusal tests, and the three
idle behaviours. That gives you the metropolice-like role on its own while combat (M2 onward)
waits on the answers to questions 2 and 3.
