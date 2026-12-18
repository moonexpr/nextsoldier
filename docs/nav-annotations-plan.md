# Ephemeral nav annotations

**Status: approved (2026-12-02); phases 1 and 2 done; phase 3 done as revised (2026-12-13, the superproject's `docs/aiwar-routes-plan.md`); the dev map and a live check next.** Annotations are records `info_annotator` holds; an empty filter binds every bot; `must_pass` acts in the search; the war's soldiers later (phase 3). The design `nextbot2-split-plan.md` §6 asks for
("its own plan and tests"): logical entities made by Lua that bias or bind the routes NextBot2's
bots take, each with a radius, a kind, a filter and a life. Phases 1 to 3 are built:
`nav_notes`, `info_annotator` and `func_nav_prerequisite`.

**Goal (the operator, 2026-12-02):** "Ephemeral navigation mesh annotations with an entity
filter ... so nb2 entities can drop in world annotations using Lua to help guide nextbots ...
generic instead of assault, ambush, etc.: `no_pass`, `avoid_pass`, `prefer_pass`, `must_pass`."
And: "logical entities with a radius, type, and filter for entities, players, and teams."

## 1. What there is today

| Seam | Close an area | Multiply its cost | A waypoint first |
|---|---|---|---|
| `graph.meshsearch`'s told (Lua and native) | `closed`, `uncrossable` | no | no |
| navsearch's strategy (`bot.penalized`, `lanePenalty`) | | one factor over one set | no |
| base_nextbot2's spec (`nextbot2.locomotion.path_cost`, `engine.ComputePath`) | only through `extra` < 0 or a whole `cost`, both in Lua a link and off `engine.ComputePath` | additive only (`extra`) | no |
| The war's marks, `sv_blockers` | as `told.closed` (`ClosedFor`) | no | no |

base_nextbot2 does not search with navsearch: a bot's `ComputePath` is `engine.ComputePath` on
its spec, or `Path:Compute` with the native cost or `PricedInLua`. Enlisted war soldiers reach
navsearch through the spec's `cost` slot (`SoldierPathCost`, the npc controller's calculator:
until phase 3, which gave them a walker spec). Source's
`func_nav_avoid`, `func_nav_prefer` and `func_nav_prerequisite` are no-ops in Wetsands
(`wetsands/path/tfbot.lua:9`); `func_nav_blocker` counts only as the engine's own blocked flag.
Areas by position are found with `navmesh.Find` by each caller; no shared helper.

## 2. The design

**The controller, `info_annotator`** (the operator, 2026-12-02: "its role is similar to
tf_gamerule"). One point entity a map holds, as `tf_gamerules` is to TF2's rules
(Sandcastle's `sc_gamerules`): the map's own where a mapper placed one, with its keyvalues and
I/O, else one NextBot2 makes as the map loads and again after a cleanup (`game.CleanUpMap`
removes it; a map's own comes back with the map). Everything reaches annotations through it:
`nav_notes.Annotator()` returns it, as `TeamplayRoundBasedRules()` returns the rules. It
owns the live annotations (the model below is its state), their expiry (its `Think`), the told
cache, and what a map says:

| Its | What |
|---|---|
| Keyvalues | `avoidfactor`, `preferfactor` (the defaults a `Drop` without `factor` takes), `startdisabled` |
| Inputs | `Enable`, `Disable` (a disabled annotator binds no bot: every told empty), `Drop` (a map's annotation: `kind target radius life`, at the named entity's origin, binding every bot), `Remove` (by name), `RemoveAll` |
| Outputs | `OnDropped`, `OnExpired` (the annotation's name as the parameter) |

**An annotation** is a record the annotator holds, made by Lua (or a map's `Drop` input) and
never by a map's brushes; a handle comes back:

```lua
local note = nav_notes.Annotator ():Drop {
	kind = "avoid_pass",            -- no_pass | avoid_pass | prefer_pass | must_pass
	pos = Vector (0, 0, 0),
	radius = 192,                   -- the nav areas it covers, found once as it is made
	life = 30,                      -- seconds; it expires then (nil: until removed)
	factor = 8,                     -- avoid/prefer only; else the annotator's default
	filter = { classes = { "npc_nb2_walker" }, entities = { ent }, players = true, teams = { 2 } },
	name = "grenade",               -- optional: for Remove and the outputs
	reason = "a grenade landed"     -- for nb2_debug
}
note:Remove ()                      -- or let it expire
```

The filter is parsed once as it is made, into sets: an annotation **binds** a bot whose class
is in `classes`, or that is in `entities`, or that is a player when `players` is true, or whose
team is in `teams` (any one suffices). An empty filter binds every bot. A bad kind, a radius not
above 0, a factor not above 1, or a filter key not one of these four is refused as it is made
(the caller's mistake), never later.

**The model** is `nav_notes` (`lua/includes/modules/nav_notes.lua`, a global library) (pure Lua, no GMod globals; the clock and
`navmesh.Find` are its ports), the annotator's state: the live annotations, a version bumped on each add, remove and
expiry, and `For(bot) -> told`, what binds that bot as one value:

```lua
told = { version, closed = { [areaId] = true }, factors = { [areaId] = f }, must = { annotation... } }
```

Overlaps: `no_pass` beats every factor; factors on one area multiply (avoid 8 and prefer 4 on
one area: 2). A told is cached per **audience** (class, team, player or not) and version, so
bots alike share one, rebuilt only when an annotation changes, never per search.

**The four kinds, where each acts:**

| Kind | Acts in | How |
|---|---|---|
| `no_pass` | the path cost | its areas impassable to the bots it binds (Source's `func_nav_blocker`) |
| `avoid_pass` | the path cost | each step into its areas costs `factor` times its own cost (`func_nav_avoid`) |
| `prefer_pass` | the path cost | divided by `factor` (`func_nav_prefer`) |
| `must_pass` | the search | the route goes through it: of the unvisited ones binding the bot, next the one whose two legs cost least; visited once the bot stands in its radius (TF2's `func_nav_prerequisite`) |

**The cost, natively.** The told reaches the native cost as a userdata,
`nextbot2.locomotion.path_cost.Told{ closed, factors }` (built once per told, like navsearch's
`Told`), named by the spec's new `told` field. `path_cost.rs`'s price becomes: closed →
IMPASSABLE; else `so_far + (link + extra) * factor`. `PricedInLua` prices the same (the Lua twin,
the oracle), and `engine.ComputePath` takes `told` too, so an annotated bot stays on the native
path, no Lua a link. base_nextbot2's `GetPathCostSpec` sets `told = annotations.For(self)` when
one binds it.

**The war's soldiers** price through navsearch, whose told has no factors. Phase 3 adds
`factors` to navsearch's told in both twins (`Told`, `Calculator`, the native `Known`), and the
war's `EngineKnown` merges the bot's annotation told into its own. Until then annotations bind
NextBot2's own bots (and `npc_pathfollower`), not enlisted war soldiers; said so in the model.

**must_pass in the search** (the operator, 2026-12-02). A bot's route goes through each
unvisited `must_pass` binding it, the order by summed cost: the next is the one whose two legs,
cost(here → it) + cost(it → goal), priced by the same told, sum least. GMod's `Path` cannot hold
two searches' legs as one path (no append), so base_nextbot2's `ComputePath(goal)` computes both
legs and follows the first; arriving in the annotation's radius marks it visited for that bot,
and the next leg is computed then. One whose legs find no path is dropped for that bot (nb2_debug
says so), never a bot stuck. With one `must_pass` this is TF2's `func_nav_prerequisite`; with
several, their order is the cheapest, not the nearest.

## 3. Phases

Each with its tests first, `check_lua.sh nextsoldier` (and `war` from phase 3) green in both
passes, and the live map (§4).

1. **The model and the annotator.** `nav_notes` (`Drop`, `Remove`, `For`,
   `Version`, expiry on a clock port), the filter's parse, overlaps, audiences;
   `info_annotator` (the singleton made where a map has none, again after a cleanup; its
   keyvalues, inputs, outputs) and `nav_notes.Annotator()`; its FGD entry in NextBot2's
   own `nextbot2.fgd` (NextBot2 stands without Sandcastle's). LuaJIT tests: refusals,
   binding, overlap arithmetic, expiry, the cache, the singleton, each input.
2. **The cost.** `told` in the spec: the native `Told` userdata and price, `PricedInLua`'s twin,
   `engine.ComputePath` taking it; base_nextbot2 setting it; must_pass in `ComputePath`. Tests:
   the twins price alike move by move (`nextsoldier_path_cost_test.lua`'s way), a closed area
   never routed, a factor flipping which of two routes is taken, must_pass's goal order.
3. **The war.** `factors` in navsearch's told (both twins, `foundation_twin_parity_test.lua`),
   the war's `EngineKnown` merging it; then the marks' `AVOID` and `sv_blockers`' func_nav_*
   folded onto annotations (the war's meaning kept, the mechanism shared).

   **Done as revised** (2026-12-13, `docs/aiwar-routes-plan.md` in the superproject, its §7.2).
   Navsearch's told gained no `factors`, and there is no `EngineKnown` to merge into: the war's
   soldiers left navsearch for their own routes. An enlisted NPC and a bot player are priced by
   `engine.ComputePath` on a spec with a `pricer` (their strategy's model as a walker
   NextSoldier's binary registers with NextBot2's path pricers:
   `nextsoldier.engine.CreatePathWalker`; first built as a `walker` table NextBot2 parsed),
   `rooms` and `uncrossable`, and annotations price over the pricer inside NextBot2, as for any
   bot. What
   folded onto annotations is `sv_blockers`' own closures, published as named `no_pass` notes
   (`ws_door:<entindex>`, `ws_brush:<entindex>`, `ws_hazard`, `ws_engine:<team>`, and the doors
   the war notes shut, `ws_shut:<entindex>`); `sv_blockers` reads no `func_nav_*` entity, so
   there was none of those to fold. A bot player is briefed as itself (`BriefPathCost`, its
   base's `GetPricedAnnotations`). The marks' `AVOID` stays the war's own. Navsearch stays for the
   whole-mesh analyses (lanes, setup gates, rooms), which read `ClosedFor`, not annotations.
4. **nb2_debug** draws live annotations, their radius, kind and whom they bind. Built as the
   `NOTES` layer: `nextbot2.debug.model`'s `Annotations` decides what is drawn of the selected
   bot (the notes near it and the areas they brief it), and the view draws it.

## 4. The dev map

`dev_nb2_locomotion` (jaycemod's `.workbench/experiments/dev-nb2-locomotion/`, compiled with
`vbsp-build`'s vbsp): locomotion lanes (stairs, clip ramps, ledges, gaps, drops, doorways and
jambs, a crawlspace) and annotation fields, each a start and a goal `info_target` with two or
three routes of known length between them and named markers where a test drops an annotation.
The map places an `info_annotator`, holds no annotation of its own: the bench's Lua drops them
(and one field drops its own through the annotator's `Drop` input, to hold the map's I/O), and
checks which route a bot takes.

## 4b. Phase 2, as built

- The told reaches the cost as `spec.annotations`, the plain table `info_annotator`'s `For`
  gives (`closed`, `factors`), read raw a link as `spec.sprints` is: no userdata (one raw read a
  link, as cheap) and no copy. The name, not `told`, because `engine.ComputePath`'s spec has a
  `sprintTold` already.
- `base_price` scales the step (the link and the class's extra) by the factor, never what was
  spent; a closed area is refused before the class's `extra` is asked. Both native costs
  (`path_cost`, `engine.ComputePath`) and `PricedInLua` price alike
  (`nextsoldier_path_cost_test.lua`, both passes). A spec with both `cost` and `annotations` is
  refused in both twins: the war's strategy prices its own (phase 3).
- base_nextbot2: `ENT:GetAnnotations()` (its told, or nil where none binds it),
  `ENT:GetPricedAnnotations()` into `GetPathCostSpec`, and `Loco:Leg(goal)`: `Loco:Move` walks to the
  next `must_pass` (`sv_model`'s `NextWaypoint`), and reaching a leg is no arrival.
- **must_pass's legs are priced by distance.** GMod's `Path:Compute` searches only from the bot,
  so the leg from a waypoint to the goal cannot be searched; `NextWaypoint` takes the legs' cost
  as a port, the distance until a search from any point prices them (navsearch's, phase 3).

## 4c. func_nav_prerequisite (the operator, 2026-12-02)

TF2's prerequisite volume, which GMod lacks, is NextBot2's own brush entity
(`lua/entities/func_nav_prerequisite.lua`, in `nextbot2.fgd`): one `must_pass` over the nav
areas in its box (`navmesh.FindInBox`, given to the drop as its `areas`), its centre the
waypoint, visited within its larger half-width; `TeamNum` binds one team's bots, `StartDisabled`,
`Enable` and `Disable` as TF2's. TF2's `Task`, `Entity` and `Value` are not kept. The engine's
`func_nav_avoid`, `func_nav_prefer` and `func_nav_blocker` stay GMod's (the operator): NextBot2
does not take them on, and the plan's "never by a map's brushes" gives way for this one.

## 5. Decided

1. Annotations are records the annotator holds, a handle each; no entity, no edict.
2. An empty filter binds every bot; a map's `Drop` input makes one so.
3. `must_pass` acts in the search, by its legs' summed cost (§2).
4. The war's soldiers are phase 3, a push of their own.
5. Left to phase 2's tests: the default `factor` (8, the lanes' `LANE_PENALTY`, until Source's
   own values are read from its code).
