# Plan: `npc_popctrl_s`, an advanced `npc_combine_s` on `base_nextbot2`

Status: proposal, nothing implemented. PROMPTER approves before the programmer starts.

## 1. What is being asked, and what I assumed

Build one NextBot2 entity, `npc_popctrl_s`, that fights like the Workshop addon
"Realistic Combine Soldier AI: Remastered" (3500863715) makes `npc_combine_s` fight,
and that can also be given a **duty** like `npc_metropolice`: patrol a route, guard an
object, or block passage into an area.

Assumptions (say if any is wrong):

1. **The Workshop item cannot be read.** Steam shows it as removed ("violates Community
   & Content Guidelines", "incompatible with Garry's Mod"), and its description is just a
   UI command and a trailer link. The only behaviour names visible are from its changelog:
   `retreat_grenade`, `target_nearest`, `nerf_omniscient`, a movement speed of 1.15, and a
   navmesh + AI-node pathfinding radius capped at 1500. User comments say the soldiers are
   "much more aggressive", have a chatter setting, and miss shots on walls at a set accuracy.
   So section 3 is a **behaviour list reconstructed from those hints and from what a
   realistic Combine soldier does**, not a port of its code. The addon is not in the repo,
   and I did not look for a copy. If PROMPTER has the addon's Lua, or its ConVar list
   (`REMASTERED_REALISTIC_COMBINE_AI` in its console), that replaces section 3 and
   this plan's structure still holds.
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

Each is a pure model + an `Action`, in `lua/nextsoldier/tactics/`:

| # | Capacity | Notes / origin |
|---|---|---|
| T1 | **Cover**: score nav areas near me by hidden-from-enemy, distance, and distance to enemy; step in, fire, peek out | needs `senses/sight` line checks; new `tactics/cover.lua` |
| T2 | **Advance and leapfrog**: move cover to cover toward the enemy, one of a pair moving while the other fires | uses squad radio for "moving"/"covering" |
| T3 | **Flank**: when the enemy is held in cover, route round it by a nav path that avoids its sight cone | `gib_behaviors` already has "walks round, not through" for rooms; reuse the idea |
| T4 | **Suppress**: fire at the last known position of an enemy that ducked behind cover, burst-limited by the magazine | `body/weapons` magazines |
| T5 | **Grenades**: throw to flush an enemy in cover (`retreat_grenade` from the changelog: a grenade used as it falls back), and avoid or run from a live one | needs a grenade entity probe and a throw action |
| T6 | **Retreat**: pull back to cover when hurt, outnumbered or out of ammo, then reload | `battery.lua` exhaustion is the seed; call out by `responserules` |
| T7 | **Target selection** (`target_nearest`): nearest threat, or the one shooting me, with a switch cost so it doesn't flicker | `senses` + a small chooser |
| T8 | **Limited senses** (`nerf_omniscient`): no tracking through walls; act on last-seen + sound only | already how `senses/sight` works; expose as a knob and test it |
| T9 | **Pace**: walk/run ratio, ×1.15 on `CalcDesiredSpeed` while engaged | `ENT:CalcDesiredSpeed` |
| T10 | **Search**: after losing the enemy, check last-seen then nearby areas for a bounded time (pathing radius cap, 1500 as a default) | `FollowPath` with area limit |
| T11 | **Chatter**: lines for contact, reloading, grenade out, cover, man down, with a rate limit | `responserules` scripts + `scripts/responserules/` |
| T12 | **Squad hooks**: share contact with nearby `npc_popctrl_s` through the radio, optional | `squad/comms/radio` |

T1 to T4 and T6 form the core combat loop. T5 and T12 can ship after the first milestone.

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
| M2 | Combat core: T7 target choice, T1 cover, T4 suppress, T6 retreat | scenario tests with a fake nav (cover score, target switch cost); live `check` script where a soldier with 1 enemy takes cover, fires, retreats when hurt |
| M3 | T2 advance/leapfrog, T3 flank, T10 search | two soldiers advance with one always covering; flank path avoids sight cone in a scripted room |
| M4 | T5 grenades, T11 chatter, T12 squad sharing | grenade thrown only at an enemy in cover within range, never at a friend; chatter rate limited |
| M5 | Tuning ConVars (`ns_popctrl_*`: speed, accuracy, sense limits, search radius, chatter) and a `docs/popctrl.md` page | each ConVar read once at startup or by name, defaults documented |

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

1. **The source addon is unreadable** (section 1). Decision: use my reconstructed list, or
   supply the addon's Lua or ConVar list, or a trailer-based behaviour list?
2. **Weapons/relationships**: the Combine faction rules come from the host. Which factions
   should `npc_popctrl_s` treat as hostile by default for the Workshop-style fight, and which
   `Stance` should a Block duty take by default? (My default: Warn.)
3. **Grenade support** needs a grenade entity the host spawns; HL2's `npc_grenade_frag` is
   assumed. Confirm that's acceptable.
4. **Linux builds don't bind the native engine** (`unbound.rs`), so none of this runs there; the
   live checks need the win64 server or the Wine smoke harness.
5. The nextsoldier `CLAUDE.md` is Rust-oriented (doc comments, no `unwrap`); the Lua here
   follows the repo's existing Lua style instead. Say if you want it otherwise.

## 10. Suggested first step

M0 + M1 only, behind approval: the entity, the `Duty` value with its refusal tests, and the three
idle behaviours. That gives you the metropolice-like role on its own while combat (M2 onward)
waits on the answer to question 1.
