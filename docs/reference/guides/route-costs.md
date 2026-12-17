# Shaping routes: the cost calculator and nav annotations

A bot's route across the nav mesh is the cheapest one its search finds. There are two
ways to change which route that is:

- **The cost calculator** belongs to the bot's class. It prices every link of every path that
  class searches, always, for every bot of the class. You change it with a hook,
  `ENT:GetLinkCost`.
- **Nav annotations** belong to the map. They are notes dropped on areas of the mesh at run
  time, for a while, binding the bots a filter names. You drop them through the global
  library [`nav_notes`](../nextbot2/nav-notes.md).

The rule of thumb: if the reason is *what the bot is*, it goes in the calculator. If the
reason is *what is happening on the map*, it is an annotation.

| | Cost calculator (`GetLinkCost`) | Annotation (`nav_notes`) |
|---|---|---|
| Who it binds | Every bot of the class | The bots its filter names: classes, entities, players, teams; every bot when it names none |
| How long | For good | Its `life` in seconds, or until removed |
| Where | Wherever the hook decides, link by link | The nav areas within a radius of a point, found once as it is dropped, or the area ids given |
| What it can say | Any cost added to a link, or refuse it | Close the areas, multiply or divide their cost, or make routes pass through them |
| Who writes it | The class's author | Anyone: a gamemode, an entity, a mapper through `info_annotator`'s inputs |
| Cost | A Lua call for every link the search prices | Nothing extra: priced with the rest of the spec, in the binary for a bot player |
| Bot players | **Not read.** See below | Read: closed areas and factors |

## The standard calculator

With nothing changed, a `base_nextbot2` prices a step into an area as:

```
cost so far + (the link's length + its detour round a low top + GetLinkCost) × the annotations' factor
```

The link's length is the distance between the two areas' centres, or the ladder's length when
it climbs one. A step is refused outright when:

- it rises higher than the bot can jump, or drops further than its death drop,
- its hull does not fit (`nextbot2.locomotion.clearance`),
- it is a laid sprint jump the bot cannot make,
- an annotation closes the area, or
- `GetLinkCost` returns a number below 0.

The source is `ENT:GetPathCostSpec` in `lua/entities/base_nextbot2/locomotion/sv_locomotion.lua`
and `PricedInLua` in `sv_model.lua`.

## Changing the calculator: `ENT:GetLinkCost`

Define the hook on the class. Return a cost to add to the link, `nil` for none, or a number
below 0 to refuse it. `ladder` is the nav ladder when the link climbs one.

```lua
-- this bot never goes into water, and dislikes crouching
function ENT:GetLinkCost (from, to, ladder)
	if to:IsUnderwater () then return -1 end
	if to:HasAttributes (NAV_MESH_CROUCH) then return 200 end
end
```

What it costs you:

- **A Lua call for every link priced.** A class that keeps the default hook is priced without
  calling it. Once you define it, `ENT:GetNativePathSpec` answers `nil` for the class, so its
  paths cannot be priced in the binary. Today `base_nextbot2` prices in Lua by default anyway
  (`ENT.NativePathCost = false`), so the extra cost is the call itself.
- **It sees one link at a time.** It cannot say "avoid this whole room" except by checking
  each area, every search.
- **It is scaled by annotations.** What it adds is inside the factor, so an `avoid_pass` of 8
  makes your 200 into 1600 in those areas.

A **bot player** (`base_nextbot_player`) has a `BOT:GetLinkCost (me, from, to, ladder)`
stub, but nothing calls it. A bot player's path is searched and priced by the engine with no
Lua per link. To shape a bot player's routes, drop annotations, or give its spec a pricer
another binary registered (`nextsoldier.locomotion.path_walker`).

## Changing the map: annotations

Every annotation is held by the map's `info_annotator`, which `nav_notes.Annotator ()`
returns, making one if the map has none.

```lua
-- keep team 2's bots away from a fire for ten seconds
local note = nav_notes.Annotator ():Drop (
	{
		kind = "avoid_pass",
		pos = fire:GetPos (),
		radius = 256,
		life = 10,
		filter = { teams = { 2 } },
		name = "fire",
		reason = "burning"
	}
)

-- put out early
note:Remove ()
```

The four kinds:

| Kind | What it does to the areas it covers |
|---|---|
| `no_pass` | Closes them: no route enters them |
| `avoid_pass` | A step into them costs `factor` times as much (8 when no factor is given) |
| `prefer_pass` | A step into them costs `factor` times less (8 when none is given) |
| `must_pass` | Not priced. A `base_nextbot2` walks to it first, on its way to wherever it is going |

How they combine:

- Several factors on one area multiply. Two `avoid_pass` of 8 make 64; an `avoid_pass` and
  a `prefer_pass` of the same factor cancel.
- A closed area stays closed, whatever factors are on it.
- `factor` must be above 1, and only `avoid_pass` and `prefer_pass` take one. A drop that
  breaks a rule is refused with an error naming what is wrong.

How big a factor to choose: roughly, an `avoid_pass` makes the bot take a detour when the detour is
shorter than `factor` times the stretch it avoids. A factor of 8 on a 100-unit corridor sends
it round by anything under 800 units. Use `no_pass` when no detour is too long.

### `must_pass`

A `must_pass` is a waypoint, not a price. When a `base_nextbot2` follows a path
(`FollowPath`, `ChasePath`, `PrecisePath`), it walks to the nearest unvisited `must_pass`
that binds it, judged by the length of the two legs (here to it, then it to the goal), and
counts it visited once it stands within its radius. Reaching one is not arriving: the bot
goes on to its goal.

A bot player does not read `must_pass` at all: its annotations are only the closed areas and
the factors.

The mapper's form of it is the brush entity `func_nav_prerequisite`, which drops a
`must_pass` over the areas in its volume while it is enabled.

### When a bot notices

An annotation binds from the moment it is dropped, but a path already planned is not planned
again for it. The bot sees it on its next plan: when its path is old enough to plan again, when
its goal has moved far enough, or when you call `ENT:Repath ()`. `ENT:PlanPath` plans
without walking the `must_pass` legs.

The areas are found once, as it is dropped. If the mesh changes under it, drop it again.

### From a map

A mapper can place an `info_annotator` and drive it with inputs:
`Drop` (`"kind target radius [life]"`, at the entity named `target`), `Remove` (a name),
`RemoveAll`, `Enable`, `Disable`; and outputs `OnDropped` and `OnExpired`. Its keyvalues
`avoidfactor` and `preferfactor` set the factor a drop gets when it gives none. See
[info_annotator](../nextbot2/info-annotator.md).

## When a mode prices its own routes

A mode can hand the search its own cost (a path spec's `cost`, as a mode's strategy does).
Then the annotations are **not** added to that spec: `ENT:GetPathCostSpec` leaves them out,
and `PricedInLua` refuses a spec that has both. Such a mode must read
`ENT:GetPricedAnnotations ()` and price them itself.

A spec with a registered `pricer` (a walker from `nextsoldier.locomotion.path_walker`) is
different: the annotations do apply on top of it, closed areas refused and factors scaling
each step.

## Choosing

- The bot is heavy, cannot swim, hates ladders: **`GetLinkCost`**, on a `base_nextbot2`.
- A grenade, a fire, a sentry's field of fire, a door that is shut for now: **`avoid_pass`**
  or **`no_pass`**, with a `life`.
- One team should use a route the other should not: an annotation with a `teams` filter.
- A bot player of any kind: **annotations**, or a registered pricer. `GetLinkCost` does
  nothing for it.
- Every bot should go through a point first: **`must_pass`**, on `base_nextbot2` bots only.
