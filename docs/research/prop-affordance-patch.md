# Props as affordances: a local 2.5D patch for NextBot2

**Status: research, opened 2026-12-03. No code.** The question, the prior art (checked against
Source SDK 2013's source where it says so), the problem stated formally, the case against, and
what to measure before a plan.

**Question (the operator, 2026-12-03):** prop and live obstacle detection for voxel-based and
nav-mesh-aided locomotion in NextBot2, driven by "a new martial arts NPC that can deflect props,
throw props, and quickly scale over props to take down a target." Representation chosen to lead
with: a local 2.5D patch.

## 0. The spirit

The operator, 2026-12-03: "this NPC is supposed to show our work in advanced locomotion and
challenge the player's mastery of their physgun as an elongated hammer." Two consequences rank
everything below:

- **It is a showcase of NextBot2, not of itself.** What it shows must be NextBot2's generic
  locomotion (the patch, the grip, scaling, the flight tracker) doing its work in the open. A
  move scripted for this NPC alone shows nothing about the library. The test: each of its feats
  should be one any NextBot2 could be given.
- **The physgun-held prop is the weapon it is built against.** The player's hammer is a prop
  held at the physgun's reach, swung by turning the view, pushed and pulled by the scroll wheel,
  and released to throw. The NPC's job is to read that hammer and beat it with its body: duck it,
  vault it, run up it, catch what it throws, shield against the grab, and punish a grab that
  lands. The player's job is to master the hammer well enough to crush it anyway.

### The hammer, stated

A held prop does not fly; it follows the hand. Its centre stays near a point at the hold
distance `d` along the holder's aim from the eye `e`: `h(t) ≈ e(t) + d(t)·aim(t)`, lagging it by
the shadow controller's speed limit (GMod's physgun is closed C++; the lag and limit are to be
measured). So the hammer's head moves on a sphere about the eye, and its next moves follow from
how fast the holder is turning (`aim`'s angular velocity), scrolling (`d`'s rate) and walking
(`e`'s velocity). Its **swept volume** over the next fraction of a second, the prop's bounds
carried along that arc, is the threat; the NPC dodges the swept volume, not the prop. A throw is
the hammer released: from then on it is a flight (§4a).

This is the flight tracker's third kind of motion (§7) moved to the centre: held props are the
main thing it tracks, and their prediction is by the holder's aim, not by ballistics.

### Phase 1: the gravity gun first

The operator, 2026-12-03: start with "simplified gravity gun movements and mechanics". The
gravity gun is the physgun's hammer with its variables fixed, so everything built against it
carries over. Its source is open (`weapon_physcannon.cpp`, checked), so its model is exact
rather than measured:

| Quantity | Gravity gun (SDK) | Physgun |
|---|---|---|
| Hold distance `d` | Fixed: the object's radius plus a carry offset (`GetCarryDistanceOffset`); height follows the holder's pitch, from 8 below the eyes to 24 above (`PLAYER_HOLD_*`) | Scrolled, unbounded |
| Mass | ≤ `physcannon_maxmass` 250 | Any |
| Reach | Pull and punt within `physcannon_tracelength` 250; finds objects in a cone (`physcannon_cone` 0.97, punts 0.997) | Thousands of units, a trace |
| Release | Throw with `player_throwforce` 1000; punt with `physcannon_minforce`–`maxforce` 700–1500 | Let go at the swing's speed |
| Hold breaks | When the object trails its target by more than 12 (`ComputeError() > 12`) | Holds through anything |
| Freeze | None | Yes (refused for this NPC) |
| Grab an NPC | Refused: a player's gun dry-fires at any NPC but headcrabs and antlions | Yes (retaliation, §4c) |

What the phase gives and does not give:

- **The hammer is short.** At about a body's length in front of the eye, a held prop swung is a
  small arc; the gravity gun's threat is the **punt and the throw**, so phase 1 is the flight
  tracker's: dodge, catch and deflect what comes at 1000+ u/s from within 250 units. The swing,
  the patch's cornering and the grab's retaliation wait for the physgun.
- **The grab is out by the engine's own rule.** No shield, no cover solver, no retaliation in
  phase 1: the cut is clean, not a stub.
- **The grip is in.** The NPC catches punted props and throws them back with the gravity gun's
  own constants, and its grip can be modelled on `CGrabController` (shadow toward a pose, speed
  limited by mass, dropped past an error), the same mechanism the player's gun uses: symmetry the
  player can read.
- **Perception by hooks, if they exist.** GMod's gamemode hooks for the gravity gun
  (`GravGunPickupAllowed`, `GravGunOnPickedUp`, `GravGunOnDropped`, `GravGunPunt`, from memory,
  unchecked) would tell the tracker which prop is held and when it is punted, with no guessing
  from velocities. GMod's `weapon_physcannon` is its own build of the SDK's; that its constants
  match the SDK's is unchecked.

Decided (the operator, 2026-12-03): phase 1 uses **GMod's stock `weapon_physcannon`**, unmodified.
Its first checks on the live server: its constants against the SDK's, and which `GravGun*` hooks
fire, with what arguments.

### Where mastery shows

The player wins by doing what the NPC's systems cannot answer, so the NPC's limits are where
mastery shows, and each must be a stated limit, not an accident:

- **Speed.** A sweep whose angular speed outruns the NPC's reaction plus a dodge's travel lands.
- **Ground.** A sweep that leaves the NPC no floor to dodge to in its patch (a corner, a ledge, a
  corridor) lands. Pinning it against the world is the hammer's purest win, and it is the patch
  that tells the NPC it is being cornered.
- **Two hands.** A thrown prop and a swung one at once divide its answers.
- **Bait.** A prop held still where it would scale or shield, then swung when it commits.

### What it must not become

The showcase's temptation is spectacle performed for the one watching rather than play offered
to the one playing (Matthew 6:1 names it: righteousness done "to be seen"). A feat a player cannot
read, or cannot beat, impresses once and teaches nothing. Every move it makes against the hammer
needs a tell the player can learn: a crouch before the duck, a plant before the vault, a glance at
the prop it will take.

## 1. Five verbs, five structures

The NPC's verbs (the operator added catching and shielding, 2026-12-03: "catch things like
grenades mid-air and throw them back", "counter the physgun by using props to shield itself") do
not share one perception problem, and only one of them is a locomotion problem:

| Verb | What it must know | Kind of question | Structure |
|---|---|---|---|
| Scale over | The top of what is ahead: its height, its footing, the floor beyond | Geometry, local, along the path, a snapshot | The **patch** (§4) |
| Throw | Which prop (mass, size, asleep, reach), where to stand to send it at the target | Selection over entities, then one standability query | The **prop index**; the patch for the stand point; the **grip** |
| Deflect | What is coming at it, when it arrives, from where | Prediction over moving bodies | The **flight tracker** |
| Catch and throw back | The same, plus an intercept point within reach before it lands, and the fuse left | Prediction, then interception, then a throw under a deadline | The **flight tracker**; the **grip**; `math.trajectory` |
| Shield | Who could grab it with a physgun, and the line from their eye to its body | Occlusion against a moving viewer, held continuously | The **prop index**; the **grip**; a **cover solver** |

Five structures, not one:

1. **Patch**: open spans over the ground ahead (§4). Scaling, stand points, clearance.
2. **Prop index**: the props near the bot, with mass, size, whether they are asleep, held or
   frozen. Throwing and shielding choose from it; the patch's prop layer is built from it.
3. **Flight tracker**: bodies in flight near the bot (grenades, thrown props, projectiles), with
   position, velocity, a predicted path and its time to reach the bot. Deflecting and catching.
4. **Grip**: a prop held by the bot and driven to a pose relative to its body, then released with
   a velocity. Throwing, catching and shielding all hold something; **this is the critical
   path**, because three verbs hinge on it and how GMod's Lua can drive a prop it did not create
   is unverified (§5).
5. **Cover solver**: where to hold the grip so it lies on the line between a viewer's eye and the
   bot's body. Shielding only.

Calling all of this "the voxel layer" would make one structure serve badly what five small ones
serve well. Of the five, the patch is the least novel and the grip the least certain.

## 2. What NextBot2 has today

| Seam | Where | What it does |
|---|---|---|
| Path cost | `native/src/nb_locomotion/path_cost.rs` (`rise_extra`, `passBeside`) | Prices rises and tops gone round; static mesh only |
| Feelers | `lua/entities/base_nextbot2/locomotion/sv_model.lua` `Avoid` | TF2's `PathFollower::Avoid`: two shoulder hulls 50 ahead, veer off the blocked side; both blocked, carries on. A TODO (line 330) says it belongs in the path cost |
| Stall and vault | `sv_locomotion.lua` 415-438 | No headway sets `stuckAt`; it looks ahead for a vault (`Vault`, `sv_jumps.lua`); `IsStuck` clears and replans, the replan not told what stopped it |
| Annotations | `docs/nav-annotations-plan.md` (phases 1-2 done) | Ephemeral `no_pass`/`avoid_pass`/`prefer_pass`/`must_pass` by radius, filter and life: area granularity |
| ILocomotion slots | `native/src/memory/layout.rs` | `IsPotentiallyTraversable`, `ShouldCollideWith` and the rest of the vtable reachable from native |
| Group spacing | `native/src/nb_locomotion/group.rs` | Boids separation (`GroupPush`): the only treatment of moving agents |

Nothing in NextBot2 enumerates props, reads their mass or motion, or remembers a blocker.

## 3. Prior art

### Checked in Source SDK 2013 (ValveSoftware/source-sdk-2013, master, fetched 2026-12-03)

**HL2 zombie, `CNPC_BaseZombie::FindNearestPhysicsObject`** (`src/game/server/hl2/npc_BaseZombie.cpp`).
A prop to swat at the enemy: `UTIL_EntitiesInBox` around itself, filtered to VPhysics objects
with mass ≤ `ZOMBIE_MAX_PHYSOBJ_MASS` (60), *asleep* and moveable; nearest in 2D and lying between
it and the enemy; no swat past `ZOMBIE_PLAYER_MAX_SWAT_DIST` (1000); rescanned every
`ZOMBIE_SWAT_DELAY` (5 s). And on a path failure, its recorded *obstructor* under 100 kg becomes the
thing it attacks (`SelectFailSchedule`): the blocker is remembered and turned into an action. This
is the closest prior art to "an obstacle is an affordance".

**Antlion guard, `FindPhysicsObjectTarget`, `GetPhysicsHitPosition`, `CanStandAtShoveTarget`**
(`npc_antlionguard.cpp`). Candidates come from its *sensed* objects (`GetNextShoveTarget` over
`AISightIter_t`), not a box: radius ≥ 6, moveable, ≥ 5 kg (and ≤ `ANTLIONGUARD_MAX_OBJECT_MASS`
750 elsewhere), speed ≤ 16 u/s, within a 45° cone when it prefers objects along the way, and not in
`m_FailedPhysicsTargets` (a memory of props it could not shove). The stand point is computed from
the prop's collision extent along the reverse of the throw direction, plus its own bounding
radius and 32; if the floor there fails a hull trace (`CanStandAtPoint`, ±48 units), it tries
±45° around the prop. That is the throw verb whole: selection, then one standability query,
which a patch answers without traces.

**NextBot `ILocomotion`** (`NextBot/NextBotLocomotionInterface.h`).
`IsEntityTraversable(obstacle, IMMEDIATELY | EVENTUALLY)`: *immediately* means it carries
through, *eventually* means it blocks until effort opens or destroys it. Valve's own vocabulary
already sorts props by what the bot does to them. `ClimbUpToLedge(goal, forward, obstacle)` takes
the obstacle it climbs. `ShouldCollideWith(object)` answers per entity.

**`PathFollower::FindBlocker`** (`NextBotPathFollow.cpp`). Hull traces along the path up to 750
units, through `NextBotTraceFilterOnlyActors`: *actors only*, and only when the intention says
hindrances matter (`IsHindrance`). Props are left to `Avoid`'s feelers and to `Climbing`.

**`CNavArea::UpdateBlocked`** (`nav_area.cpp`). One hull trace at the area's centre, at most
human-sized (`HalfHumanWidth`), through `CTraceFilterWalkableEntities` with
`WALK_THRU_DOORS | WALK_THRU_BREAKABLES`; rechecked on a timer growing by a second to at most
5 s. A prop off-centre in a large area is not seen; one on the centre closes the whole area. This
is the area-granularity failure in Valve's own code. `MarkAsBlocked(teamID, blocker)` exists in
C++; whether GMod's Lua `CNavArea` exposes it is **unchecked**.

**TF2 airblast, `CTFWeaponBase::DeflectProjectiles`** (`src/game/shared/tf/tf_weaponbase.cpp`).
No prediction: `UTIL_EntitiesInSphere` centred one radius ahead of the eye, `FL_CLIENT |
FL_GRENADE`, visible (`FVisible`, `MASK_SOLID`), and `IsDeflectable()` or `prop_physics`;
everything inside is redirected along the view. A player supplies the timing; an NPC must supply
it itself, which is where the prediction problem in §1 comes from.

**HL2 frag grenade, `CGrenadeFrag`** (`src/game/server/hl2/grenade_frag.cpp`). NPCs hear a grenade
only `FRAG_GRENADE_WARN_TIME` (1.5 s) before it detonates: `DelayThink` inserts a `SOUND_DANGER`
(radius 400) at `m_flWarnAITime`, and the Combine hear `SOUND_DANGER` and run (`npc_combine.cpp`,
`COND_HEAR_DANGER`). That warning is too late to intercept a throw in flight, so a catcher cannot
take its perception from the sound system; it has to track the entity from when it is thrown.
Valve's own rule for a grenade caught and sent back is in `OnPhysGunPickup`: the catcher becomes
the thrower (`SetThrower`, which decides who the blast is credited to), and in HL2MP the fuse is
reset to `FRAG_GRENADE_GRACE_TIME_AFTER_PICKUP` (1.5 s); in single player it is left running (the
X360 build gives 2 s). The fuse is also settable from outside: `SetTimer` is a map input in its
datadesc.

**Gravity gun, `CGrabController`** (`weapon_physcannon.cpp`). A held object is an `IMotionEvent`
driving the prop's shadow toward a target pose: `m_shadow.maxSpeed` 1000, lowered with mass up to
`physcannon_maxmass` (250); thrown with `player_throwforce` (1000). This is the grip in §1, in C++.
GMod's Lua offers shadow control (`PhysObj:ComputeShadowControl`) in a scripted entity's
`PhysicsSimulate`; whether a NextBot can drive a plain `prop_physics` that way, or must instead
push it with velocities each tick or parent it to a bone (which takes it out of physics), is
**unchecked**.

### From memory, unchecked

- GMod's physgun (`weapon_physgun`) is closed C++. Its pickup asks the gamemode's
  `PhysgunPickup(ply, ent)` hook (false refuses), and `PhysgunDrop` follows. What it grabs is what
  the user's aim trace hits first, so a prop on that line is grabbed in place of what is behind
  it. Its range convar and whether its trace passes through any collision group are unchecked.
- `Entity:SetSaveValue` and `GetInternalVariable` reach datadesc fields such as a grenade's
  `m_hThrower`; whether `m_hThrower` is in `CBaseGrenade`'s datadesc is unchecked.

- Recast's heightfield is a column of *spans* per cell (solid intervals), not one height; its
  compact heightfield stores the open spaces between them. A single-height field cannot represent
  standing under a table or on top of it in the same cell. Detour TileCache rasterizes temporary
  cylinder/box obstacles into cached compressed tiles and rebuilds only the touched tiles.
- GMod's `PhysObj:GetMeshConvexes()` returns a prop's convex pieces, tighter than its OBB.

## 4. The patch, stated

A **patch** P is a window of cells over the ground ahead along the bot's path: cell size `c`,
`W × L` cells, aligned to the path's direction, `L·c` reaching about the next 256 units. Each cell
holds a short list of **open spans** `(floor z, ceiling z, source)`, where `source` names the
world or the entity whose top is the floor. Queries, each a function of P alone:

- `Top(cell)`: the highest floor that a body could step onto from the floor below, within the
  climb height, and the entity under it.
- `Scale(from, to)`: a sequence of floors from the current one to beyond the obstacle, each
  rise ≤ climb height and each top wide enough to land on, or none. This is `Vault`'s question asked
  of a model, not of traces made at the time.
- `Stand(point, hull)`: whether a hull fits there (the antlion guard's `CanStandAtPoint`).
- `Clear(from, to, hull)`: whether a segment is free, which subsumes `Avoid`'s feelers.

**Where the cost goes.** The world is static between map loads; props are not. So split P into two
layers:

1. **World layer**: spans from down-traces against the world alone (`MASK_SOLID_BRUSHONLY` or the
   host's mask minus entities). Static, so cached by nav area and computed once a map, lazily, or
   ahead of time beside NavGen+'s data. Paid at most once.
2. **Prop layer**: each nearby prop rasterized *analytically* from its OBB (or convex pieces) into
   the cells it covers. No traces: an OBB-to-cell overlap is arithmetic. Rebuilt for the cells a
   prop touches when it moves or wakes, as TileCache rebuilds touched tiles.

The patch is then the world layer's cells merged with the prop layer's, a few hundred cells. That
split matters more than the choice of cell size.

## 4a. Catching: the flight tracker and the intercept

A **flight** is a body the tracker follows from when it is thrown: entity, position `p0`,
velocity `v0` at time `t0`, and, for a grenade, its detonation time. Until its first bounce its
path is ballistic, `p(t) = p0 + v0 t + ½ g t²` (VPhysics drag on a grenade is small, but not
zero: measure it). After a bounce it is not worth predicting; the catch window is the flight
before the first contact, and the deflect window too.

The **intercept** is the earliest `t` at which the bot, starting now from `b` at speed `s` with
reach `r`, can be where the body is: `|p(t) − b| ≤ r + s·t`, before the predicted first contact and
before detonation. Squared, that is a quartic in `t`. Sample it over the flight at tick spacing
rather than solve it: the flight is under two seconds and the answer is needed to the tick, not
exactly.

**Throwing back** is a deadline: the time left on the fuse, after the catch and the throw's
wind-up, must exceed the return flight (`math.trajectory`'s `Flight` gives its duration). If it
does not, the right throw is *away*, at whatever is safest, not at the target. Whether a catch
resets the fuse, as HL2MP's pickup does, is a design decision, not physics: without a reset, a
cooked grenade cannot be returned, and that is a counter the players keep.

Its perception is entity-based: a hook on entity creation, filtered to the classes that fly
(`npc_grenade_frag`, the gamemode's grenades, `prop_physics` given velocity by a player), then each
one's velocity each tick. The danger sound comes too late (§3).

## 4b. Shielding: the grip and the cover solver

The physgun takes what its user's aim hits first, and it takes it at once: the bot cannot react
after the click. So the shield is held *before* the click, against every player who carries a
physgun and aims near the bot. The cover solver's input is each viewer's eye and aim; its output
is a pose for the grip, on the line from the most dangerous eye to the bot's centre, at a distance
that lets the prop cover the bot's silhouette as seen from that eye. With two viewers on opposite
sides there is no pose that covers both, and the solver must say which it leaves open.

When the physgun grabs the shield, the counter has *worked*: the player holds a prop, not the bot.
The grip lets go (a tug of war against the physgun's force is lost), and the bot looks for another
prop. A shield also stops bullets, if it is solid to them: one mechanism, two defences.

## 4c. Picked up: the retaliation

The operator, 2026-12-03: "if this NPC is picked up, they will use a special attack which deals
heavy ranged damage against the player." So the shield beaten is not the bot beaten: the physgun
user who gets past it holds an NPC that hits back.

This is not perception and needs no structure: it is an **event**. Being picked up and being
dropped are things that happen to any NextBot2, so they belong in `nextbot2.behavior`'s `EVENTS`
(`OnPickedUp(by)`, `OnDropped(by)`, beside `OnInjured` and `OnContact`), told by the host from the
gamemode's physgun hooks; the attack is the NPC's own action, one its root suspends for while it
is held (`SuspendFor`, as the war's monitors suspend for `Humiliated`). The holder is known
exactly (the hook names the player), so targeting is free; what is hard is the body: a held NPC is
moved by the physgun every tick, its locomotion is not its own, and it aims from a body being
swung about.

From memory, unchecked: GMod calls `OnPhysgunPickup(ply, ent)` after a pickup succeeds and
`PhysgunDrop(ply, ent)` on release; whether the physgun holds a NextBot at all without the
gamemode's leave, and what `loco` does while it is held, must be read from the live server.

## 5. The case against, and the blind spots

- **Shield plus retaliation may leave the physgun no winning line.** The counter was decided
  *beatable* (§7). If beating the shield earns certain heavy damage, the shield was never the
  counter; the retaliation is, and it is absolute. For the grab to stay a real play the attack
  must be answerable: a wind-up the holder can see and hear, and a way out within it (dropping
  the NPC, throwing it clear, breaking its line to them, or hurting it enough to interrupt).
  Hitscan at a holder ten feet away cannot be dodged; a projectile, or a thrown prop from its own
  grip, can. And a held NPC can be frozen with the physgun's secondary: say what the attack does
  then.

- **"Voxel" is the wrong word, and the wrong cost model.** A 3D occupancy grid answers questions
  this NPC never asks (what is at head height in mid-air) and pays for every cell of them. Spans
  answer what a walker asks. If the patch is called a voxel layer, someone will build a voxel
  layer.
- **Snapshots of moving things.** A patch says where a prop *was*. Scaling a prop that tips under
  the body, or one a player is holding with the physgun, fails between ticks. The zombie only
  takes *asleep* props; the guard ignores those faster than 16 u/s. The same rule belongs here:
  only sleeping, unheld props enter the prop layer as floors; awake ones are hazards, not
  footing.
- **OBBs lie about round things.** A barrel's OBB has corners the barrel lacks; a ramp prop's OBB
  is a box. Footing on an OBB top over-promises. Convex pieces are tighter, at more cost.
- **Deflection is not here at all.** It needs bodies in flight with velocity, a time to impact,
  and an animation lead shorter than that time. At NextBot2's think rate, a prop thrown from 300
  units at 1000 u/s arrives in 0.3 s; whether the bot's decision, its animation's wind-up and
  the server's tick all fit in that is the first thing to measure, not to assume.
- **The physgun counter has a one-line alternative.** The gamemode owns `PhysgunPickup`: returning
  false for the NPC makes it ungrabbable, with no prop at all. The physical shield is worth
  building only if the design wants the counter to be *visible and beatable* (grab the shield, then
  the bot). If it does, use the hook as the arbiter rather than the trace alone: refuse the pickup
  when the bot's grip lies between the user's eye and the bot, so a shield that is nearly in
  place, or one the trace slips past at an edge, still counts. And settle first which mode puts a
  physgun in a player's hands at all: Sandcastle's sandbox does, its gameplay mode may not.
- **An NPC that catches every grenade makes grenades useless.** Catching has to fail: a reaction
  delay, only grenades it has *seen* (NextBot2's vision, not an omniscient entity hook), one at a
  time, none while its grip holds a shield, and not a cooked grenade. Booth's rule for L4D's
  bots applies: fallible, so players can read and beat it. The tracker can see everything; the
  NPC must not act on everything it sees.
- **Holding changes the body.** A prop in the grip widens the bot's silhouette and may collide with
  the world as it walks or scales; the patch's clearance queries must use the hull plus the held
  prop, or the bot drops its prop before climbing.
- **Damage credit.** A caught grenade must name the NPC as its thrower (as `OnPhysGunPickup` does),
  and a thrown or deflected prop that kills must name the NPC as the attacker
  (Source's physics attacker on the prop), or the gamemode's `kill_credit` names the world or the
  last player to touch it.
- **Layers.** The patch is generic (any NextBot2 could scale), so it belongs to NextBot2's
  locomotion, not to the martial-arts NPC. It is not foundation's: it is server-only, and a
  foundation module owes a Lua twin and a whole native twin. In NextBot2 the choice is native
  (`nb_locomotion`, beside path cost) with a Lua oracle for the tests, or Lua alone until measured.
  This is open.
- **The obstacle-memory gap remains.** A bot that cannot scale or throw a blocker still replans
  blindly. The zombie's obstructor memory and the guard's failed-target list are both cheap; the
  patch does not replace them.
- **The `Avoid` TODO.** If `Clear` subsumes the feelers, the patch is where avoidance moves to,
  which answers the TODO in steering rather than in the path cost. Decide that deliberately.

## 6. What to measure before a plan

**Measured (2026-12-03, moonexpr/jaycemod's `.workbench/experiments/gravgun-probe`, stock GMod
2026.09.17):** thrown props pass straight through a plain NextBot and hurt it at no speed (the
operator's suspicion, confirmed: its body is a box for traces, which VPhysics does not see). A
VPhysics shadow the size of its hull stops every drum dead, but still no damage reaches
`OnInjured`: collision needs a shadow, and damage from props needs the NextBot to compute it
itself. The gravity gun cannot hold a NextBot (nothing to grab); punting one deals 1 damage,
`DMG_PHYSGUN | DMG_CRUSH`. GMod's gravity gun constants match the SDK's. `GravGunPickupAllowed`
is polled every tick and `GravGunPunt` fires once a punt; pickup and drop are not yet observed.

**And measured again, the shadow (same experiment, `shadow_probe.lua`):** a NextBot given a shadow
the way an NPC makes its own, `PhysicsInitShadow (true, false)` with its mass set to a body's
(85 kg), takes Source's own impact damage from thrown props, matching an `npc_citizen` (5, 25 and
175 health at 600, 1200 and 2000 u/s, against 5, 60 and 170), as `DMG_CRUSH` with the prop as
attacker, with no damage computed in Lua. A shadow made with `(false, false)` (50000 kg) collides
but takes none; one at the model's own 12.8 kg is struck repeatedly and takes ten times as much.
**And the shove probe:** the shadow does not move the body (a drum at 1200 u/s moves a shadowed
NextBot no more than a plain one, 2 units), and nothing keeps it on the body: walking, it is left
behind (214 units in 2 s) unless the NextBot moves it each tick (`UpdateShadow`, within 12.8 units
at 120 u/s), as `CAI_BaseNPC` does for NPCs. A physics object does not make a NextBot fall; an
earlier report that it did was the probe's own error, targets set in the air past the edge of
`gm_flatgrass`'s spawn platform. So the recipe stands: an NPC's kind of shadow
(`PhysicsInitShadow (true, false)`) at a body's mass, moved onto the body every tick.

**And on base_nextbot2 itself (`nb2_probe.lua`, GMod 2026.12.03 x86-64, the Windows server under
Wine, the binding ported to that build):** the probes above ran on a stock `base_nextbot`;
this one ran on `npc_pathfollower`, walking its path at 90 u/s on the native locomotion. A plain
one is not there for props (drums at 600, 1200, 2000 u/s fly on 243, 516, 808 units; no damage).
With the recipe (`PhysicsInitShadow (true, false)`, 85 kg, `UpdateShadow` each `Think`) it loses
5, 55, 110 health at rest and the same 5, 55, 110 while walking, against `npc_citizen`'s 5, 55,
155 at rest, all `DMG_CRUSH` from the prop; its shadow trails the walking body by at most 11
units. The recipe holds for NextBot2's damage as it held for a stock NextBot. Not measured here:
whether a struck NextBot2 strays from its path (the shove probe's question, asked of a stock
NextBot only), a shadow kept on a body that runs, climbs, vaults or is moved by `SetPos`, and what
a shadow does to the bot's own traces against props it walks into.

So the first piece of the NPC is not the patch: it is **a body the physics engine sees**, for
every NextBot2 (a shadow kept on the hull, and impact damage reckoned from its contacts),
without which nothing can be thrown at it, caught, blocked or crushed.

1. **Cost of a world layer.** Down-traces per cell for a nav area's footprint at `c` = 8 and 16
   on the dev maps: traces per area, milliseconds per area in Lua and natively, total per map.
2. **Prop density.** Props per 256-unit window along bots' routes on the maps played, asleep and
   awake: the prop layer's real size.
3. **The deflection window.** Times to impact of thrown props at plausible speeds against the bot's
   think interval plus a deflect animation's wind-up.
0. **Phase 1: does a punt hurt?** Whether a prop punted or thrown by the stock gravity gun damages
   a NextBot, how much at 700-1500 force, and by what damage type; and GMod's gravity gun
   constants and `GravGun*` hooks, read live. Then the physgun's question below, for phase 2.
0. **The hammer's lag** (phase 2; damage from held props is out of scope, §7): how far the held prop trails `e + d·aim` at given turning speeds, and
   how far the server's prop trails what the holder's client draws (`hit_audit`'s question, for
   props): the NPC dodges the server's hammer, the player aims the client's.
4. **The grip.** Whether a NextBot can hold a `prop_physics` steadily at a pose by
   shadow control, by velocities set each tick, or only by parenting; how it behaves at 5, 50 and
   250 kg; and what a physgun grabbing a held prop does to it. Everything but scaling waits on
   this.
5. **Grenade flights.** Recorded throws of `npc_grenade_frag` and the gamemode's grenades: flight
   time to first bounce, how far the ballistic prediction drifts with drag, and how often an
   intercept exists for a bot of the NPC's speed and reach.
6. **The physgun's reach.** Its range and what its trace passes through, read from the live server.
7. **Feelers vs `Clear`.** Whether the patch's `Clear` agrees with `Avoid`'s two traces on the
   routes the dev workbench's scenarios already record.

Each is a `.workbench/experiments/<name>/` with its question, in the repository that runs the dev
server.

## 7. Open questions for the operator

- Is the martial-arts NPC a NextSoldier (`base_nextsoldier`) or its own class on `base_nextbot2`?
- Scaling: over props only, or over any geometry (walls, ledges), which widens it into parkour?
- Throwing: answered by catching and shielding, which both hold an object; the grip is needed
  regardless, so throwing is carried, and the guard's shove is the fallback for props too heavy
  for the grip.
- Deflecting: props only, or projectiles too (rockets), as airblast does? Grenades are caught.
- In which mode does the NPC meet a physgun?

**Decided (the operator, 2026-12-03):**

- Grabbing the NPC is **always punished**; the way to beat it is with props: "Holder can crush
  the NPC by moving props or throwing props super fast at the NPC. Gameplay rewards
  resourcefulness and punishes control grabs." So §5's first worry is answered by design: the
  physgun's winning line is not the grab but the prop, and the contest is prop against prop.
  What follows from it:
  - The **deflect and catch window is the balance dial**, not an engineering limit to push down.
    A prop faster than some speed must get through; §6's deflection measurement sets where that
    speed can honestly be put, and the NPC's reaction delay puts it there.
  - A prop **held by a physgun** is a third kind of motion, neither asleep nor in flight: it goes
    where the player's hand goes, so the flight tracker's ballistic prediction is wrong for it.
    The tracker must mark held props (the pickup hooks say which) and the NPC answer them by
    position, not prediction: step clear, scale onto it, or shield.
  - **Damage from held props is out of scope** (the operator, 2026-12-03: "Ignore held prop
    damage"). Source's impact damage can refuse damage from a prop a player holds
    (`FVPHYSICS_PLAYER_HELD` in `CalculatePhysicsImpactDamage`); whether it does for a NextBot,
    and whether a held prop should hurt, are left open. The design does not wait on them: the
    held prop is a threat to dodge and a surface to use, and damage comes from props in flight.
- The NPC **cannot be frozen**: the gamemode refuses the physgun's freeze on it (GMod's
  `OnPhysgunFreeze`, from memory, unchecked).

- A caught grenade's fuse **keeps running** (HL2's rule, not HL2MP's reset): a cooked grenade
  cannot be returned, and the NPC throws away when the deadline in §4a is not met.
- The physgun counter is **beatable**: a real prop held on the user's line of aim, with
  `PhysgunPickup` refusing the NPC only while the grip covers that line (§4b, §5). Grabbing the
  shield, or flanking it, beats it.
