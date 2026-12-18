# nav_notes

**Realm:** server · **Source:** `lua/includes/modules/nav_notes.lua`, `lua/entities/info_annotator.lua`

Annotations dropped on the nav mesh at run time to guide actors. It is a global module, loaded
with `require ("nav_notes")` by NextBot2 on the server, as
[`action_registry`](action-registry.md) is.

Each annotation covers the nav areas within its radius, binds the actors its filter names
(every actor when it names none), and lasts for its life or until removed. The kinds:
`no_pass` (its areas are closed), `avoid_pass` (a step into them costs `factor` times as
much), `prefer_pass` (divided by `factor`), `must_pass` (a route goes through it).

The map's set is held by the entity [`info_annotator`](info-annotator.md), which also puts
`Annotator`, `FindAt` and `Iterator` on this table. Most code reaches the annotations through
them; a set of its own, made with `New`, is for a test or a planner apart from the map.

How annotations compare with a class's own cost calculator, and when to use which:
[Shaping routes](../guides/route-costs.md).

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nav_notes

<!-- reference: module nav_notes lua/includes/modules/nav_notes.lua -->

A set made apart from the map takes its areas from a port, here a fake that finds two:

```lua
local set = nav_notes.New ({ areasNear = function (pos, radius) return { 1, 2 } end })
local note = set:Drop ({ kind = "avoid_pass", pos = Vector (0, 0, 0), radius = 128, name = "fire" }, CurTime ())
print (set:BriefBot ({ class = "npc_soldier" }).factors [1]) -- 8, AVOID_FACTOR
note:Remove ()
```

<!-- reference: rest nav_notes -->

## On the map's annotator

<!-- reference: methods nav_notes lua/entities/info_annotator.lua -->

These three are put on the table by `info_annotator`'s file, and ask the map's annotator.

### `nav_notes.Annotator ()`

<!-- reference: entry nav_notes.Annotator -->

```lua
-- close the nav areas within 128 units of a point for 30 seconds
nav_notes.Annotator ():Drop ({ kind = "no_pass", pos = Vector (0, 0, 0), radius = 128, life = 30 })
```

### `nav_notes.FindAt (origin, radius)`

<!-- reference: entry nav_notes.FindAt -->

Its found notes' `Filter` takes an actor (an entity, read as the annotator reads one) or an
audience as a filter reads it (`{ class, ent, player, team }`).

```lua
-- is anything keeping this bot out of where it stands?
for note in nav_notes.FindAt (bot:GetPos ()):Filter (bot) do
	print (note.kind, note.name, note.reason)
end
```

### `nav_notes.Iterator ()`

<!-- reference: entry nav_notes.Iterator -->

Do not drop or remove annotations inside a loop over it.

```lua
for _, note in nav_notes.Iterator () do print (note.kind, note.name) end
```

## The set

<!-- reference: class nav_notes.Set lua/includes/modules/nav_notes.lua -->

!!! note "Not yet checked live"
    `Parted` and `set:SetParts` are held by the tests alone. Two live checks are owed: a
    NextBot2 actor walking end to end under parts, and a ladder or drop pair under parts.

<!-- reference: rest nav_notes.Set -->

## An annotation

<!-- reference: class nav_notes.Note lua/includes/modules/nav_notes.lua -->

<!-- reference: rest nav_notes.Note -->

## Found notes

<!-- reference: class nav_notes.Found lua/includes/modules/nav_notes.lua -->

<!-- reference: rest nav_notes.Found -->
