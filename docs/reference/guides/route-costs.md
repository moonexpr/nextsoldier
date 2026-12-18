# Shaping routes: the cost calculator and nav annotations

An actor's route across the nav mesh is the cheapest one its search finds. There are two ways
to change which route that is:

- **The cost calculator** belongs to the actor's class. It prices every link of every path the
  class plans, for every actor of the class, for good. You change it with the hook
  `ENT:GetLinkCost`.
- **Nav annotations** belong to the map. They are notes dropped on areas of the mesh at run
  time, for a while, binding the actors a filter names. You drop them through the global
  library [`nav_notes`](../nextbot2/nav-notes.md).

The rule of thumb: if the reason is *what the actor is*, it goes in the calculator. If the
reason is *what is happening on the map*, it is an annotation.

This guide builds `npc_route_courier`, an NPC that walks where it is sent, and the commands
and hooks that steer it. It is a complete addon in the repository, at
`examples/nextbot2_route_courier/`, which you can copy into `garrysmod/addons/`. Every listing
on this page is quoted from those files. It needs the NextBot2 binary module
(`gmsv_nextbot2`), as every `base_nextbot2` entity does, and a map with a nav mesh.

## The two side by side

| | Cost calculator (`GetLinkCost`) | Annotation (`nav_notes`) |
|---|---|---|
| Who it binds | Every actor of the class | The actors its filter names: classes, entities, players, teams; every actor when it names none |
| How long | For good | Its `life` in seconds, or until removed |
| Where | Wherever the hook decides, link by link | The nav areas within a radius of a point, found once as it is dropped, or the area ids given |
| What it can say | Any cost added to a link, or refuse it | Close the areas, multiply or divide their cost, or make routes pass through them |
| Who writes it | The class's author | Anyone: a gamemode, an entity, a mapper through `info_annotator`'s inputs |
| What it costs | A Lua call for every link the search prices | Nothing extra: priced with the rest of the path's cost, in the binary for a bot player |
| Bot players | **Not read.** See below | Read: closed areas and factors |

## What the example does

| File | What it holds |
|---|---|
| `lua/entities/npc_route_courier/shared.lua` | What it is and its tunables |
| `lua/entities/npc_route_courier/init.lua` | Its cost calculator, and its errands: each a move its locomotion keeps |
| `lua/entities/npc_route_courier/behavior.lua` | Its one action: it hears how each errand ended |
| `lua/autorun/server/route_courier.lua` | The annotations: console commands, and grenades |

The commands, for superadmins:

| Command | What it does |
|---|---|
| `courier_goto` | Every courier walks to where you aim |
| `courier_note KIND [RADIUS [LIFE [FACTOR]]]` | Drops an annotation where you aim, binding couriers |
| `courier_clear` | Removes the annotations `courier_note` dropped |
| `courier_notes` | Prints what binds each courier now, and the annotations binding it where it stands |

And every actor keeps out of the ground round a frag grenade once it lands, until it goes off.

## The standard calculator

With nothing changed, a `base_nextbot2` prices a step into an area as:

```
cost so far + (the link's length + its detour round a low top + GetLinkCost) × the annotations' factor
```

The link's length is the distance between the two areas' centres, or the ladder's length when
it climbs one. A step is refused outright when:

- it rises higher than the actor can jump, or drops further than its death drop,
- its hull does not fit (`nextbot2.locomotion.clearance`),
- it is a laid sprint jump the actor cannot make,
- an annotation closes the area, or
- `GetLinkCost` returns a number below 0.

The source is `ENT:GetPathCostSpec` in `lua/entities/base_nextbot2/locomotion/sv_locomotion.lua`
and `PricedInLua` in `sv_model.lua`.

## The class's calculator: `ENT:GetLinkCost`

A courier never wades, and would rather walk round than crouch. That is what a courier *is*,
so it goes in the class. The tunable is on the shared table:

<!-- reference: quote examples/nextbot2_route_courier/lua/entities/npc_route_courier/shared.lua -->

```lua
-- What a step into an area an NPC has to crouch through adds to its cost, in units: a courier
-- goes round by anything shorter.
ENT.CROUCH_COST = 200
```

and the hook is on the server's:

<!-- reference: quote examples/nextbot2_route_courier/lua/entities/npc_route_courier/init.lua -->

```lua
-- A courier never goes into water, and would rather not crouch.
function ENT:GetLinkCost (from, to, ladder, route)
	if to:IsUnderwater () then return -1 end
	if to:HasAttributes (NAV_MESH_CROUCH) then return self.CROUCH_COST end
end
```

Return a cost to add to the link, `nil` for none, or a number below 0 to refuse it. `ladder`
is the nav ladder when the link climbs one. `route` names the route of the move being planned
(`"default"` where the move names none), so a class with several routes in `ENT.Routes` can
price each its own way. The courier has one route and ignores it.

What it costs you:

- **A Lua call for every link priced.** A class that keeps the default hook is priced without
  calling it. Once you define it, `ENT:GetNativePathSpec` answers `nil` for the class, so its
  paths cannot be priced in the binary. Today `base_nextbot2` prices in Lua by default anyway
  (`ENT.NativePathCost = false`), so the extra is the call itself.
- **It sees one link at a time.** It cannot say "keep out of this room for a minute" except by
  checking each area, in every search, for every actor of the class.
- **It is scaled by annotations.** What it adds is inside the factor, so an `avoid_pass` of 8
  makes the courier's 200 into 1600 in those areas.

A **bot player** (`base_nextbot_player`) has no `GetLinkCost`: its path is searched and priced
by the engine with no Lua per link. To shape a bot player's routes, drop annotations, or give its path a pricer
another binary registered (`nextsoldier.locomotion.path_walker`).

## The map's annotations: `nav_notes`

Every annotation is held by the map's `info_annotator`, which `nav_notes.Annotator ()`
returns, making one if the map has none. The four kinds:

| Kind | What it does to the areas it covers |
|---|---|
| `no_pass` | Closes them: no route enters them |
| `avoid_pass` | A step into them costs `factor` times as much (8 when no factor is given) |
| `prefer_pass` | A step into them costs `factor` times less (8 when none is given) |
| `must_pass` | Not priced. A `base_nextbot2` walks to it first, on its way to wherever it is going |

How they combine:

- Several factors on one area multiply. Two `avoid_pass` of 8 make 64; an `avoid_pass` and a
  `prefer_pass` of the same factor cancel.
- A closed area stays closed, whatever factors are on it.
- `factor` must be above 1, and only `avoid_pass` and `prefer_pass` take one.

How big a factor to choose: roughly, an `avoid_pass` makes the actor take a detour when the
detour is shorter than `factor` times the stretch it avoids. A factor of 8 on a 100-unit
corridor sends it round by anything under 800 units. Use `no_pass` when no detour is too long.

### Dropping one

`courier_note` drops one where the player aims. Its filter names the courier's class, so no
other actor is bound by it:

<!-- reference: quote examples/nextbot2_route_courier/lua/autorun/server/route_courier.lua -->

```lua
concommand.Add ("courier_note", function (ply, _, args)
	local aim = AimOf (ply)
	if not Allowed (ply) or not aim then return end
	local spec =
	{
		kind = args [1],
		pos = aim,
		radius = tonumber (args [2]) or 128,
		life = tonumber (args [3]),
		factor = tonumber (args [4]),
		filter = { classes = { CLASS } },
		reason = "courier_note"
	}
	-- a spec that breaks a rule is refused with an error naming what is wrong
	local annotator = nav_notes.Annotator ()
	local ok, note = pcall (annotator.Drop, annotator, spec)
	if not ok then
		Tell (ply, tostring (note))
		return
	end
	dropped [#dropped + 1] = note
	-- a path already planned is not planned again for it: send them on their way afresh
	for _, courier in ipairs (Couriers ()) do courier:Repath () end
end)
```

`Drop` takes `{ kind, pos, radius }` and, optionally, `life` (seconds), `factor`, `filter`
(any of `classes`, `entities`, `players`, `teams`), `name`, `reason` and `areas` (area ids
given outright, in place of a radius search). It returns the annotation. A spec that breaks a
rule is refused with an error that names what is wrong, which is why the example calls it
through `pcall` and tells the player.

### When an actor notices

An annotation binds from the moment it is dropped, but **a path already planned is not
planned again for it**. An actor sees it on its next plan: when its path is old enough to plan
again, when its goal has moved far enough, or when you call `ENT:Repath ()`. That is why
`courier_note` ends by sending every courier on afresh, and why sending one on an errand does
the same:

<!-- reference: quote examples/nextbot2_route_courier/lua/entities/npc_route_courier/init.lua -->

```lua
-- Sends it to pos: its locomotion's move there, its path planned again at once.
function ENT:SendTo (pos)
	self.loco:FollowPath (pos, { tolerance = self.ARRIVE_TOLERANCE })
	self:Repath ()
end
```

### Where its areas come from

The areas an annotation covers are found **once, as it is dropped**: the nav areas within its
radius of `pos`. It does not follow anything that moves, and if the mesh changes under it,
drop it again.

A grenade shows why this matters. Dropped as the grenade is made, the note would cover the
thrower's hand. The example waits for it to land:

<!-- reference: quote examples/nextbot2_route_courier/lua/autorun/server/route_courier.lua -->

```lua
-- A note's areas are found once, as it is dropped: a grenade still flying is not dropped on
-- until it slows down, or until it has been watched for long enough.
local function DropOnLanding (grenade)
	local id = "route_courier.grenade." .. grenade:EntIndex ()
	timer.Create (id, GRENADE_POLL, GRENADE_POLLS, function ()
		if not IsValid (grenade) then return timer.Remove (id) end
		local settled = grenade:GetVelocity ():Length () < GRENADE_SETTLE_SPEED
		if not settled and timer.RepsLeft (id) > 0 then return end
		timer.Remove (id)
		grenades [grenade] = nav_notes.Annotator ():Drop (
			{
				kind = "no_pass",
				pos = grenade:GetPos (),
				radius = GRENADE_RADIUS,
				reason = "frag grenade"
			}
		)
		-- the couriers' paths are planned again for it; other NPCs see it on their next plan
		for _, courier in ipairs (Couriers ()) do courier:Repath () end
	end)
end

hook.Add ("OnEntityCreated", "route_courier.grenades", function (ent)
	if ent:GetClass () == "npc_grenade_frag" then DropOnLanding (ent) end
end)
```

This note has no filter, so it binds every actor, and no `life`: it is removed when the grenade
goes off.

### Removing one

`Drop` returns the annotation, and `Remove ()` takes it off the mesh. Removing it twice does
nothing.

<!-- reference: quote examples/nextbot2_route_courier/lua/autorun/server/route_courier.lua -->

```lua
hook.Add ("EntityRemoved", "route_courier.grenades", function (ent)
	local note = grenades [ent]
	if not note then return end
	note:Remove ()
	grenades [ent] = nil
end)
```

<!-- reference: quote examples/nextbot2_route_courier/lua/autorun/server/route_courier.lua -->

```lua
concommand.Add ("courier_clear", function (ply)
	if not Allowed (ply) then return end
	for _, note in ipairs (dropped) do note:Remove () end
	dropped = {}
	for _, courier in ipairs (Couriers ()) do courier:Repath () end
end)
```

An annotation with a `life` removes itself when the life is out; the annotator fires its
`OnExpired` output then.

### Seeing what binds an actor

`BriefBot (bot)` answers what binds one actor, as one table: `closed` (area id → true),
`factors` (area id → its combined factor) and `must` (the `must_pass` annotations, a list).
Actors alike (the same class and team, both players or neither) share one such table until an
annotation changes, so asking is cheap.

<!-- reference: quote examples/nextbot2_route_courier/lua/autorun/server/route_courier.lua -->

```lua
-- What binds each courier now: closed areas, areas with a factor, and waypoints; then the
-- annotations binding it where it stands, nearest first.
concommand.Add ("courier_notes", function (ply)
	if not Allowed (ply) then return end
	local annotator = nav_notes.Annotator ()
	for _, courier in ipairs (Couriers ()) do
		local told = annotator:BriefBot (courier)
		local closed, factored = table.Count (told.closed), table.Count (told.factors)
		local line = "%s: %d closed, %d with a factor, %d to pass"
		Tell (ply, string.format (line, tostring (courier), closed, factored, #told.must))
		for note in nav_notes.FindAt (courier:GetPos ()):Filter (courier) do
			Tell (ply, string.format ("  where it stands: %s (%s)", note.kind, note.reason or "no reason"))
		end
	end
end)
```

Its inner loop asks what is *at a place* rather than what binds an actor everywhere:
`nav_notes.FindAt (origin, radius)` finds every annotation within `radius` (32 by default) of
`origin`, nearest first, to iterate (`for note in found do`) and filter: `found:Filter (bot)`
keeps those binding an actor (or an audience table), `found:Where (keep)` those a function keeps.
It answers from where each annotation was dropped and its radius, not from its nav areas.

### `must_pass`

A `must_pass` is a waypoint, not a price. When a `base_nextbot2` follows a path
(`FollowPath`, `ChasePath`, `PrecisePath`), it walks to the nearest unvisited `must_pass`
that binds it, judged by the length of the two legs (here to it, then it to the goal), and
counts it visited once it stands within its radius. Reaching one is not arriving: the actor
goes on to its goal. `ENT:PlanPath` plans without walking them.

A bot player does not read `must_pass` at all: its annotations are only the closed areas and
the factors.

The mapper's form of it is the brush entity `func_nav_prerequisite`, which drops a
`must_pass` over the areas in its volume while it is enabled.

### From a map

A mapper can place an `info_annotator` and drive it with inputs: `Drop`
(`"kind target radius [life]"`, at the entity named `target`), `Remove` (a name),
`RemoveAll`, `Enable`, `Disable`; and outputs `OnDropped` and `OnExpired`. Its keyvalues
`avoidfactor` and `preferfactor` set the factor a drop gets when it gives none. See
[info_annotator](../nextbot2/info-annotator.md).

## When a mode prices its own routes

A mode can hand the search its own cost (a path spec's `cost`, as a mode's strategy does).
Then the annotations are **not** added: `ENT:GetPathCostSpec` leaves them out, and
`PricedInLua` refuses a spec that has both. Such a mode must read
`ENT:GetPricedAnnotations ()` and price them itself.

A spec with a registered `pricer` (a walker from `nextsoldier.locomotion.path_walker`) is
different: the annotations do apply on top of it, closed areas refused and factors scaling
each step.

## Trying it

1. Copy `examples/nextbot2_route_courier/` into `garrysmod/addons/` and load a map with a
   nav mesh.
2. Spawn a Route Courier from the NextBot2 examples category, aim across the map, and run
   `courier_goto`. It prints `reached` or `unreachable` to the server's console.
3. Aim at a corridor on its way and run `courier_note no_pass 200 30`. It goes round, and for
   thirty seconds every errand does.
4. Try `courier_note avoid_pass 200 30 4` and `courier_note prefer_pass 300`, and run
   `courier_notes` to see how many areas each courier is bound by, and which annotations bind
   it where it stands.
5. Aim at a spot off its way and run `courier_note must_pass 64`: it walks there first.
6. `courier_clear` removes them all.

## Choosing

- The actor is heavy, cannot swim, hates ladders: **`GetLinkCost`**, on a `base_nextbot2`.
- A grenade, a fire, a sentry's field of fire, a door that is shut for now: **`no_pass`** or
  **`avoid_pass`**, with a `life` or removed with what caused it.
- One team should use a route the other should not: an annotation with a `teams` filter.
- A bot player of any kind: **annotations**, or a registered pricer. It has no
  `GetLinkCost`.
- Every NPC should go through a point first: **`must_pass`**, on `base_nextbot2` NPCs only.
