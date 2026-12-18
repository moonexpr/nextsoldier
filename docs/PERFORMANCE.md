# NextSoldier performance

What a soldier costs a server, where that cost is, and what has been done about it: the
surfaces that run every tick and every update, what other many-agent NextBot work does, and
the order to work in, with the 32-agent reference measured live. How NextSoldier is built is
[ARCHITECTURE.md](ARCHITECTURE.md), which `ARCHITECTURE §N` cites; a bare `§N` is this
document's.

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

Statements marked *inference* are a reading of the code, not measured or run.

---

## 1. Hot surfaces

"Tick" means a server tick: 66 per second, a 15 ms budget on the dev server
([JM ns-performance-baseline.md L9](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L9)).
"Update" means the NextBot manager's scheduled update. It runs at
`nb_update_frequency` (0.1 s by default) and is spread across ticks under a
`nb_update_framelimit` budget
([SDK NextBotManager.cpp L24-L26, L331-L384, L416-L456](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/NextBotManager.cpp#L24-L26)).
About 9 updates per second per tree were observed on GMod
([JM nextsoldier-engine-behaviors.md L149-L151](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L149-L151)).

### 1.1 Every tick, per soldier

| Surface | Language | Work | Source |
|---|---|---|---|
| `soldier_upkeep` (bot players with a head) | Rust | `IsAlive` (virtual), `EyePosition` (virtual), `Look::upkeep`, `EyeAngles`, and `SetEyeAngles` if the angles changed. When a friend look is due, `teammates()` too (below) | [main_nextsoldier.rs L92-L129](../native/src/nb_intention/main_nextbotplayer.rs#L92-L129) |
| `ENT:Think` → `Loco:Update` | Lua | a climb step, *or* `path:Update(bot)` (GMod's `PathFollower`), within 0.5 s of the intention's last request; `ClimbPathLadder`'s look-ahead; `FaceTowards` the visible enemy. `NextThink(CurTime())` makes it every tick | [init.lua L198-L211](../lua/entities/base_nextbot2/init.lua#L198-L211), [sv_locomotion.lua L93-L108](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L93-L108) |
| `ENT:Think` → `Attending:Update` | Lua | a timer check every tick; the work runs every 0.2 s (`self.body:Focus`, a linear scan in Rust) | [sv_vision.lua L193-L209](../lua/entities/base_nextbot2/vision/sv_vision.lua#L193-L209) |
| `ENT:BodyUpdate` → `Body:Update` | Lua | `RefreshCache` (compares the model string), `Aim` (vision estimate, the hand's pan), activity selection, `BodyMoveXY` / `FrameAdvance` | [sv_body.lua L72-L92](../lua/entities/base_nextbot2/body/sv_body.lua#L72-L92), [shared.lua L183-L185](../lua/entities/base_nextbot2/shared.lua#L183-L185) |

### 1.2 Every update, per soldier

| Surface | Language | Cost shape | Source |
|---|---|---|---|
| `soldier_update`: separation | Rust → C++ | `teammates()` reads this tick's roster: the live players of `gEntList`'s 128 slots, with up to 3 virtual calls each (`IsPlayer`, `IsAlive`, `EyePosition`), walked **once a tick for every soldier**, the first time a tick asks, then filtered by team per soldier. A tick is told by the bots' upkeep, which the engine runs once a tick for every bot: the first soldier seen again begins the next. Before, the walk ran once per soldier per call, O(N·128) per manager cycle | [main_nextsoldier.rs L61-L68](../native/src/nb_intention/main_nextbotplayer.rs#L61-L68), [engine.rs L857-L875](../native/src/engine/binding.rs#L857-L875), [roster.rs](../native/src/utils/roster.rs#L1-L60) |
| Each running Lua action's `Update` | Rust → Lua | one `hook()` per action in the active chain: about 4 Lua API calls (its error handler one registry lookup, cached at load), then a `pcall`. `decode` reads 4 fields from the result table and interns a reason if it has one | [engine.rs L349-L399](../native/src/engine/binding.rs#L349-L399) |
| `TacticalMonitor::Update` | Rust | the engine's `ShouldRetreat` query walk, which calls **every** action's `ShouldRetreat` hook from the inside out (one `hook()` each) | [monitor_nextsoldier_tactical.rs L91-L115](../native/nextsoldier/src/nb_intention/monitor_nextsoldier_tactical.rs#L91-L115), [engine.rs L623-L625](../native/src/engine/binding.rs#L623-L625) |
| `ScenarioMonitor::Update` | Rust → Lua | runs its config's `choose(me)` (Lua: a place, or nil), then each interrupt's `when(me)` (Lua) in order. The choice is made again only every `rechoose` seconds (1 s by default; the first wait phased by action id, so a wave does not choose on one tick); the interrupts are asked every update, a flag picked up being heard at once. So O(interrupts) Lua calls per update, and one chooser call a second. It was O(scenarios + interrupts) on every update. The chooser is plain: no scenario registry is NextSoldier's (CTFBot's `Choose`; the war's `wartactics.scenarios`, Lua) | [monitor_nextsoldier_scenario.rs](../native/nextsoldier/src/nb_intention/monitor_nextsoldier_scenario.rs) |
| `NextSoldier:Update` (its root) → `Intention:Update` (Lua-run NPCs) | Lua | `VisionLook` (below), choose a stage, then `ChasePath` / `FollowPath` / `FaceTowards`, then an attack (`LineOfFire`: one `TraceHull`) | [sv_intention.lua L48-L82](../lua/entities/base_nextsoldier/sv_intention.lua#L48-L82), [sv_weapons.lua L126-L132](../lua/entities/base_nextsoldier/sv_weapons.lua#L126-L132) |
| `self.vision:Look()` (every 0.2 to 1 s, by urgency; engine-updated and `VisionLook`) | Rust, the engine's own trace and PVS | for every combatant on the map: a distance check, `Disposition`, `TestPVS`, and then **up to 2 `util.TraceLine`s** for what its PVS holds (each bot's scan and look-round phased by entity index over eighths of their interval, so a wave does not scan on one tick). That is O(N·M) traces per 0.2 s, where M counts every player, NPC and NextBot. The combatant list itself is an `ents.Iterator()` sweep over all entities, at most once a second | [vision.rs `look`, `sight`](../native/src/nb_vision/nextbot_vision.rs#L249), [sv_vision.lua NativeWorld](../lua/entities/base_nextbot2/vision/sv_vision.lua#L103-L137) |

### 1.3 Repathing: what can recompute often

Every path is computed **synchronously** with GMod's `PathFollower:Compute`,
which is A* on the calling thread ([Wiki `PathFollower:Compute`](https://wiki.facepunch.com/gmod/PathFollower:Compute)).
In the engine that is `NavAreaBuildPath`
([SDK NextBotPath.h L321](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotPath.h#L321)).
For **every area-to-area edge it expands**, it calls the Lua cost
generator, and that generator:

1. asks the host's clearance whether the body fits `area`, and then the link
   (`clearance:Area`, `clearance:Link`). Those verdicts are the binary's,
   measured ahead of any search a budget a tick (`nextbot2_clearance_ms`);
   until then they were hull traces in the gamemode, cached across repaths since jaycemod `59af16ac`
   ([JM combat-repath-optimization.md L5-L20](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/combat-repath-optimization.md#L5-L20))
2. calls `ComputeAdjacentConnectionHeightChange` and `GetLinkCost`, the
   class hook
3. returns `costSoFar + length + extra`

([sv_locomotion.lua L405-L433](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L405-L433)).
`GetPathGenerator` builds two new closures and asks the host for a clearance
object **on every repath**
([sv_locomotion.lua L135-L138](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L135-L138)).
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
([sv_locomotion.lua L182-L218](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L182-L218);
[pursuit.lua L99-L125](../lua/nextbot2/locomotion/pursuit.lua#L99-L125)). The checks run in this order, and
the first that holds decides:

| Trigger | Condition | How often it can fire | Notes |
|---|---|---|---|
| Failed lately | the last `Compute` found no way, its wait not out, and the goal not moved away | holds: **no compute** | the wait is `0.005 × distance` seconds, TF2's `ChasePath` back-off ([SDK NextBotChasePath.h L250](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L250)), capped at 2 s (`FAIL_WAIT_MAX`, ours: a follow goal across the map would else be held for many seconds) ([pursuit.lua L19-L24, L87-L91](../lua/nextbot2/locomotion/pursuit.lua#L19-L24)). A goal moved away (below) is computed at once, so a new order is not held. A climb or `Move`'s stuck branch clears the wait through `Loco:Repath()` ([L125-L131, L244-L251](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L125-L131)) |
| No valid path | `not path:IsValid()` | once per reached goal, finished climb ([sv_jumps.lua L107](../lua/entities/base_nextbot2/locomotion/sv_jumps.lua#L107)), stuck, or wait out | an unreachable goal now costs one compute per wait, not one per call; `Move` answers "unreachable" while the held path is invalid |
| Mode changed | `mode ~= self.mode` | only for a goal moved away | the same goal by another tool is **retuned**, not computed: the path's lookahead and goal tolerance are set to the new mode's, since the follower reads both in `Update`, not in `Compute`. *Verified* in the SDK (`m_goalTolerance` only in `IsAtGoal`, `m_minLookAheadRange` only in `CheckProgress`, both from `PathFollower::Update`: [SDK NextBotPathFollow.cpp L253, L469-L475](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotPathFollow.cpp#L253)) and in GMod's x64 `server.dll` (Steam build 25375525, file version 2026.09.16): the Lua setters write `+0x56e8` (tolerance) and, through the SDK virtual, `+0x5678` (lookahead), whose constructor defaults are the SDK's 25 and -1; every instruction in `.text` addressing either offset is in the constructor, the Lua getters and setter, or the two readers `CheckProgress` and `IsAtGoal`, none of them in `PathFollower:Compute` (`0x1801af760`) or the path build it calls (`0x1801ae0c0`). Alternating `ChasePath` and `FollowPath`/`PrecisePath` on one goal (two actions, or the base intention's CHASE and AVOID stages, which `Ranges.Stage` separates with no hysteresis: [intention.lua L29-L33](../lua/nextbot2/behavior/intention.lua#L29-L33)) no longer recomputes on each call |
| Too young | `path:GetAge() < mode.repathInterval` | holds: **no compute** | chase 0.5 s, TF2's `ChasePath` minimum interval ([SDK NextBotChasePath.h L185, L232-L234](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L185)); follow and precise 0 |
| Goal moved away | `moved > max(repathDistance, repathShare × distance)` | chase at most every 0.5 s | the chase threshold is 32 u or a third of the distance, TF2's tolerance ([SDK L115-L127](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/NextBot/Path/NextBotChasePath.h#L115-L127)); follow 64 u, precise 8 u. The chase goal is the **led** point `at + velocity × min(d/speed, 0.5)` ([pursuit.lua L79-L86](../lua/nextbot2/locomotion/pursuit.lua#L79-L86)), which moves more than 32 u between 0.1 s updates on a running target: before the interval it recomputed **on every update** |
| Aged | `path:GetAge() > mode.repathAge × ageScale` | chase every 0.5 to 0.61 s, follow every 2 to 2.44 s, precise never | `ageScale` is the bot's own, 1 to 1.25 by entity index (`Pursuit.AgeScale`), so a wave does not repath on one update; matches TF2's cadence for the war's bots: a route is planned again every 1 to 2 s ([JM … L132-L134](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L132-L134)) |

Repaths are also bounded by the **update** rate, not the tick rate, because
`Plan` runs from the intention or from an engine action, while `Think` only
follows the existing path. A valid partial path from a failed `Compute` is
followed while the wait holds. Ages are not yet jittered (§2.2 #10), so
soldiers that began a chase together still repath together. **Hidden
per-tick work:** the chase/approach decision in `Loco:Chase` runs a
`TraceHull` (`Clear`) on every call made inside 150 u
([sv_locomotion.lua L257-L287](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L257-L287)),
and an out-of-range lead point costs a `navmesh.GetNearestNavArea`
([L285](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L285)).

**An unreachable goal is the worst case for a repath.** `NavAreaBuildPath` with
no `maxPathLength` (0, the default) keeps going until its open list is empty
([SDK nav_pathfind.h L96, L150, L414](https://github.com/ValveSoftware/source-sdk-2013/blob/e1f1fd42271805072f052051c26c21caa2c87b04/src/game/server/nav_pathfind.h#L150)).
A goal it cannot reach therefore expands every area reachable from the start,
and in GMod each expanded link is a Lua cost call. `Loco:Plan` passes no length
limit ([sv_locomotion.lua L138](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L138)),
so each failed search could be a whole-region search. Before the fail wait
(§1.3) it ran on every update; now once a wait (`0.005 × distance`, at most
2 s) per goal. The search is bounded too: a goal farther than `GOAL_SNAP`
(128) from any nav area is not searched at all, and the cost generator refuses
a route already dearer than `Pursuit.SearchBound` (four times the straight
distance, at least 4096), TF2's `maxPathLength` made relative
([sv_locomotion.lua L135-L141, L225](../lua/entities/base_nextbot2/locomotion/sv_locomotion.lua#L135-L141)).
*Inference:* a goal reachable only by a detour over four times its straight
distance is now refused; the span is a tuning call.

### 1.4 Spikes, not steady cost

- **Binding**: one linear scan of `server.dll`'s data sections per layer
  (3 passes), plus a scan of the method tables for each Lua method name, once
  per map load ([image.rs L116-L170](../native/src/memory/image.rs#L116-L170)).
- **Respawn waves** in the AI war cost 80 to 200 ms in one tick, measured
  when soldiers were DrGBase entities
  ([JM ns-performance-baseline.md L29, L101-L104](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L101-L104)).
  That has not been measured again on `base_nextsoldier`.
- **`gmod13_close`** collects every tree's top action in one pass over
  `live` and deletes them, rounding until none is left (one round in
  practice): O(n) in live actions at unload. It was a linear search of `live`
  for each top, O(n²)
  ([engine.rs L1878-L1898](../native/src/engine/binding.rs#L1878-L1898)).

### 1.5 Not yet measured

The cost per update of engine-run trees against the Lua chart, real soldiers
at scale, and many bots at once
([JM … L265](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L265)).
The baseline above predates the native binding and the DrGBase replacement.
Its JIT-capacity finding (LuaJIT defaults made the server's Lua 2 to 5 times
slower) applies to every Lua surface listed here
([JM ns-performance-baseline.md L89-L92](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/ns-performance-baseline.md#L89-L92)).

---

## 2. Many agents at once: what others do

Two bodies of work run many NextBot agents on one server: L4D2's, from its designers' account,
and sigsegv-mvm's, from its source. Each is read for what it would cut here.

### 2.1 L4D2: population by area, cheap repaths, visibility from the mesh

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
  for another reason, the Lua cost callback per expanded link (§1.3), so
  L4D2's rule holds only once the cost model is native.
- **Visibility from the nav mesh.** "Is area X potentially visible by area
  Y?" ([p57](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=57)) is the question §2.2's techniques #2 and #3 put
  before a trace.
- **Two trees that coordinate through queries.** The contextual queries
  exist to let "concurrent Behaviors … coordinate" ([p44](https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf#page=44)).
  NextSoldier's `TacticalMonitor` asks only its own tree (ARCHITECTURE §5.2).

### 2.2 sigsegv-mvm: techniques for many agents at once

MvM runs a server full of robots, and sigsegv-mvm's `Perf:` mods are mostly
about what that costs. Below is every technique in its source that bears on
NPC count, read at
[`3ec830c`](https://github.com/rafradek/sigsegv-mvm/tree/3ec830cdca755834a0fa69ff187cdde4a2591289),
with the NextSoldier surface (§1) each one would cut. "Port" says whether
NextSoldier can use the technique from Lua or Rust without detouring GMod.

| # | Technique | In sigsegv-mvm | NextSoldier surface it fits | Port |
|---|---|---|---|---|
| 1 | **Stagger, then reuse the last answer.** An expensive per-bot step runs on one tick in 8, phased by entity index. In between, the bot replays its last result | `CTFBot::AvoidPlayers` runs when `(entindex + tickcount) % 8 == 0`; on other ticks it adds the stored forward/side deltas to the command ([func_optimize.cpp L474-L491](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/func_optimize.cpp#L474-L491)) | `soldier_update`'s separation push and its 128-slot `teammates()` walk (§1.2); the friend look in `soldier_upkeep`. Vision's 0.2 s timer starts from each bot's spawn, so a **respawn wave** puts a whole wave's scans on the same tick ([sv_vision.lua L160-L169](../lua/entities/base_nextbot2/vision/sv_vision.lua#L160-L169)). Phase by entity index instead | Rust and Lua, directly |
| 2 | **Incremental visibility sets.** Each nav area keeps the actors that could see into it. Moving to a new area updates only the difference between the old area's potentially visible set and the new one's | `CTFPlayer::OnNavAreaChanged` rewritten: collect the entered area's PVS, drop those shared with the left area, remove the player from the rest, add it to the new ones ([func_optimize.cpp L493-L556](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/func_optimize.cpp#L493-L556)) | `VisionUpdate`'s loop over **every** combatant with up to two traces each (§1.2). With per-area actor lists, a scan considers only actors in areas its own area can potentially see. GMod has `CNavArea:IsPotentiallyVisible` ([Wiki](https://wiki.facepunch.com/gmod/CNavArea:IsPotentiallyVisible)). *Inference:* it needs the mesh's visibility data, which `nav_analyze` computes, so check a generated mesh has it before relying on it | Lua; the set kept in Rust when it pays |
| 3 | **A PVS test before any trace**, and approximate body points | CS:S bots: the eye's PVS is built once per threat search (`ResetPVS`, `AddOriginToPVS`). Each candidate is refused by `CheckBoxInPVS` before a ray is cast, and the gut/head/side/feet points come from origin and angles, not bones ([css_bot_vision_optimize.cpp L82-L111](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/css_bot_vision_optimize.cpp#L82-L111)). Its convar admits it makes vision "slighty less accurate" | the same loop: test `Entity:TestPVS` ([Wiki](https://wiki.facepunch.com/gmod/Entity:TestPVS)) before `Clear`'s `TraceLine`s ([sv_vision.lua L80-L91, L302-L323](../lua/entities/base_nextbot2/vision/sv_vision.lua#L302-L323)). It is cheaper than #2 and needs no nav data | Lua, directly |
| 4 | **Rate-limit an O(N) fan-out per source** | `NextBotManager::OnWeaponFired` (which tells every bot of every shot) passed at most once per shooter per 0.6 s ([func_optimize.cpp L672-L683](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/func_optimize.cpp#L672-L683)). *As written, the test returns early when **0.6 s or more** have passed, the opposite of its comment, so read it for the idea, not the code* | hearing: `OnSound` runs per bot per noise ([sv_vision.lua L321-L332](../lua/entities/base_nextbot2/vision/sv_vision.lua#L321-L332)). In a firefight, N soldiers each hearing N guns is O(N²) per volley. The dispatch is the host's, so rate-limit it there per source entity, and let `noticed`'s 2 s hold cover the gap | the host's Lua |
| 5 | **The dead and the idle go dormant** | Spectator-team NextBot players dead for over 1 s are simulated once in 64 ticks ([hltv_optimize.cpp L169-L176](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/hltv_optimize.cpp#L169-L176)). The SDK already skips a dormant-when-dead bot's update (ARCHITECTURE §5.2) | Per-tick Lua on bot players that are dead or spectating (their `StartCommand` keys, `player_body`). Rust's `soldier_upkeep` already returns early when dead ([main_nextsoldier.rs L105-L107](../native/src/nb_intention/main_nextbotplayer.rs#L105-L107)); the Lua hooks should too | Lua, directly |
| 6 | **Pace one costly action, not the whole tree** | `Perf:Squad_Escort_Optimize` runs `CTFBotEscortSquadLeader::Update` from its own think functions and leaves the manager's flag as it was (ARCHITECTURE §6.1) | `engine.SetManualUpdate` paces a whole main tree. `ScenarioMonitor`'s unthrottled Lua calls (§1.2) are the one costly action: give it its own period inside `update` and return `Continue` between | Rust (the native kind's `state`) |
| 7 | **Budget classes, not one budget** | `NextBotManager::ShouldUpdate` answers yes for every non-player NextBot when a popfile asks for fast NPC updates ([popmgr_extensions.cpp L4375-L4385](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/pop/popmgr_extensions.cpp#L4375-L4385)): one class of bot is taken out of the shared frame budget | Paced trees leave the engine's budget entirely (ARCHITECTURE §4). The host's `list.calendar` already runs "recurring jobs … a budget at a time", weighted by system ([jaycemod CLAUDE.md](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/CLAUDE.md)). Put each soldier's paced `engine.Update`, and the vision scans, on it as weighted systems, so many agents degrade by running later rather than by overrunning the tick | Lua, on foundation |
| 8 | **Devirtualize hot getters** | `Perf::Virtual_Call_Optimize_Inline_Virtuals` patches trivial virtual getters (`GetBaseEntity`, `GetNetworkable`, `GetCollideable`, `GetModelIndex`, …) to inline code ([virtual_call_optimize.cpp L895-L930](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/virtual_call_optimize.cpp#L895-L930)) | `teammates()` makes up to three virtual calls per slot (`IsPlayer`, `IsAlive`, `EyePosition`, [engine.rs L857-L875](../native/src/engine/binding.rs#L857-L875)). A slot ≤ `MAX_PLAYERS` holding a known player vtable *is* a player, and `IsAlive` is a read of `m_lifeState`. Read those fields as `team_of` already reads `m_iTeamNum`, each offset checked at bind from the Lua glue's code as `reach.rs` checks `Team`'s | Rust, at bind |
| 9 | **Threads only where the engine is already parallel** | `Perf:SendProp_Optimize` packs entity snapshots on a thread pool (`sig_network_threads`, default 3) ([sendprop_optimize.cpp L1270-L1320, L2058](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/perf/sendprop_optimize.cpp#L1270-L1320)). The AI itself stays on the game thread | The same split for NextSoldier, in Rust: **gather** on the game thread (positions, teams, a snapshot), **compute** the pure parts in parallel (`locomotion::separation`, `vision::closest_known`, `Look::upkeep` are already plain functions over values), then **apply** on the game thread. `std::thread::scope` needs no new crate. *Inference:* worth it only past the point where #1 and #8 stop being enough, since a thread hop costs more than a separation of a few dozen points | Rust, later |
| 10 | **Jitter every recompute timer** | its own actions repath on `RandomFloat(1.0, 2.0)` s timers (engineer dispensers; its older MvM defender actions used `0.4` to `0.6` s) ([engiebot_dispensers.cpp L102-L105](https://github.com/rafradek/sigsegv-mvm/blob/3ec830cdca755834a0fa69ff187cdde4a2591289/src/mod/ai/engiebot_dispensers.cpp#L102-L105)), so bots spawned together do not search together Done: each bot's age limit is scaled by its entity index (`Pursuit.AgeScale`, 1 to 1.25). Before, | `pursuit.lua`'s fixed `repathAge` (0.5 s, 2 s) lets a wave spawned on one tick repath on one tick ([pursuit.lua L40-L70](../lua/nextbot2/locomotion/pursuit.lua#L40-L70)). Draw each path's age limit from a range, as TF2's own bots replan "every 1 to 2 seconds" ([JM … L132-L134](https://github.com/moonexpr/jaycemod/blob/e68ff5fd8128463b0f61543972d2b1dd021bb76e/docs/nextsoldier-engine-behaviors.md#L132-L134)) | Lua, directly |

**What sigsegv-mvm does not have.** Its pathfinding changes are gameplay
(what is traversable for whom) and the jittered timers above, not search
cost. A search of its source for async, a path cache or
`NavAreaBuildPath` changes found none. NextSoldier's biggest every-update surface, the unthrottled
repath (§1.3), had to be fixed with TF2's own rules, not with
sigsegv-mvm's.

---

## 3. Future and present work

What has been done about the surfaces of §1, each measured where it was, and then what has not.
The 32-agent reference (§3.2) is what the work is held to now; the order of what is left (§3.3)
follows what it showed.

### 3.1 Done

1. **Repath guards** (§1.3): a fail wait, a minimum chase interval, and a path retuned when only
   the mode changed. Not measured alone; they are under the reference's numbers (§3.2).
2. **`teammates()`** (§1.2): one walk of the 128 slots a tick for every soldier (`roster.rs`),
   in place of one per soldier per call.
3. **`ScenarioMonitor`** (§1.2): the choice made again every `rechoose` seconds, phased; its
   interrupts still every update.
4. **Vision** (§1.2): staggered by entity index, culled by `TestPVS` before tracing, and its
   interval variable, 1 s at ease (CTFBot rescans every 0.9 to 1.1 s) to 0.2 s at the most
   urgent (`Vision.ScanInterval`): its behaviour's hurry, the stress about it (being hurt, a
   hostile heard, an enemy fought, or its mode's `GetAmbientStress`), and its squad's adherence
   to its director (`Director.Adherence`: a commander failing the director's commands has its
   whole squad look the harder).
5. **`hook()`**: `debug.traceback` cached in the registry at load (`TRACEBACK`), one lookup on
   every call into Lua instead of two.
6. **Desynchronize and cull** (§2.2): every periodic step phased by entity index (#1: vision's
   scan and look-round, and in Rust a soldier's separation, one tick in `SEPARATION_PHASES`
   (4), and its first friend look, an eighth of its interval by address), repath ages jittered
   (#10), `TestPVS` before vision traces (#3), the hearing fan-out rate-limited per source (#4:
   gunfire once a shooter per 0.5 s, `HearShot`; body noises once a source per 0.6 s unless
   louder, `NoticeNoise`), the dead skipped (#5: the `StartCommand` hooks and the war's look
   job return for a dead bot, Rust's upkeep and update too), and paced trees and scans put on
   `list.calendar` budgets (#7: the war's bots' looks were the "looks" system already; each
   soldier's tree is now a job of a "trees" system of its own, sandcastle's `TreeJob`, not run
   inside the field's 13 to 18 ms think).
7. **Hot getters devirtualized** (§2.2 #8): `IsAlive` read as `m_lifeState` and `IsPlayer` as
   GMod's two player classes' vtables where both check out at bind (`reach.rs`), else the
   virtual.
8. **The path's cost, native** (§1.3): the per-link Lua callback was the cost of a repath.
   A full-mesh search on gm_construct under Wine, measured live as each step landed: 112 ms with
   a hull trace a link; 6 ms with the hull's verdicts kept across repaths (sandcastle's per-hull
   memo); 0.82 ms with the Lua twin, its sprint-jump verdicts kept too (2.0 ms before); 0.27 ms
   with `engine.ComputePath`, the engine's own search priced by an `IPathCost` of ours that
   reads the areas as fields and calls no Lua a link. The same routes on all 20 goals. The engine's default cost, which prices nothing of ours,
   takes 0.12 ms. A class that adds to a link (`GetLinkCost`) or a mode's strategy (the AI
   war's) still prices in Lua.
9. **The war's door sweep** (sandcastle): a held soldier looks for a door every 0.25 s and
   within 96 u of it, not every tick to its goal: 15 ms ticks with 32 soldiers to 0.1 to 0.3 ms.
10. **The 32-agent pass** (§3.2): a search's links capped, the tick's searches budgeted, a
    path's segments read once.

### 3.2 The reference: 32 active agents

The target is 32 agents active at once (`nextbot2.bots.ACTIVE_TARGET`), a reference to measure
against, not a gate: nothing refuses the 33rd. What is held to it is the frame, not the mean:
a tick (15 ms at 66 Hz) a player feels is one that runs over, so a single search or scan that
takes a tick whole matters more than the steady cost.

The workload is a horde's, the case the reference is for: 32 plain `base_nextbot2` agents, no
class cost (`GetLinkCost` the default, so `engine.ComputePath` prices every search with no Lua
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
   inside the cost bound (§1.3), and one of 75 ms on a hull clearance not yet traced (a search traces none now). Past its
   links a search refuses every link, and the engine builds the path to the area nearest the
   goal it reached, as for a goal it cannot reach: a chase made again within a second walks on
   from nearer. About 1 µs a link under Wine, so 3000 is a search of 3 ms at most.
2. **The tick's searches** (`Pursuit.PATH_BUDGET`, `nextbot2_path_budget_ms`, 2 ms): a search
   starts while the tick has spent less, the tick's first always; the rest wait a tick.
3. **What follows a path**: `GetCurrentGoal`/`NextSegment` build a table a segment, and the
   ladder, ledge and sprint checks asked them every tick for every walker; now a path's
   segments are read once, when first followed.

4. **A hull's clearance** (`engine.HullClearance`, `nextbot2_clearance_ms`, 2 ms a tick): where
   a body fits each area and link, measured in the binary by its own traces and read by the
   search there. A war soldier's hull over the whole mesh took 45 ms on ctf_2fort (902 areas,
   4268 links) where the Lua before it took 459, and 87 ms on cp_dustbowl (2086 and 10245)
   where it took 884, every verdict the same (live, under Wine, 2026-12-16).

### 3.3 Not done

In the order the reference points to:

1. **Far walkers followed less often** (L4D2's, §2.1): what is left of a horde's cost is the
   engine's `PathFollower::Update` (a third of it, its feelers' traces) and the engine calling
   into Lua for each `Think` and `BodyUpdate`, every tick for every walker. A walker no player
   is near can be followed every few ticks.
2. **The war's strategy cost**: an enlisted soldier still prices its paths in Lua, single
   searches of 8 to 14 ms. The links cap reaches it but has not been measured there.
3. **Vision by area** (§2.2 #2): each nav area's actors kept, so a scan reads the areas it can
   see rather than every combatant; and the senses onto the engine's own `IVision`
   (ARCHITECTURE §5.1).
4. **Population by area** (L4D2's active area set, §2.1): agents no one can reach deleted back
   into a count, costing nothing.
5. **Threads** (§2.2 #9), only after all of the above.

Not yet measured: a respawn wave on `base_nextsoldier` (§1.4); whether the one 16 ms tick in
the chase with no search in it was the collector; anything on a native Windows server rather
than Wine.
