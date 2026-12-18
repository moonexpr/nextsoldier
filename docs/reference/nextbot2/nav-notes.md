# nav_notes

**Realm:** server · **Source:** `lua/includes/modules/nav_notes.lua`

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

Annotations dropped on the nav mesh at run time to guide bots. It is a global module, loaded
with `require ("nav_notes")` by NextBot2 on the server, as
[`action_registry`](action-registry.md) is.

Each annotation covers the nav areas within its radius, binds the bots its filter names
(every bot when it names none), and lasts for its life or until removed. The kinds:
`no_pass` (its areas are closed), `avoid_pass` (a step into them costs `factor` times as
much), `prefer_pass` (divided by `factor`), `must_pass` (a route goes through it).

The map's set is held by the entity [`info_annotator`](info-annotator.md) and reached
through `nav_notes.Annotator ()`, which that entity's file puts on this table: it returns
the map's annotator, making it if there is none.

How annotations compare with a class's own cost calculator, and when to use which:
[Shaping routes](../guides/route-costs.md).

```lua
-- close the nav areas within 128 units of a point for 30 seconds
nav_notes.Annotator ():Drop ({ kind = "no_pass", pos = Vector (0, 0, 0), radius = 128, life = 30 })
```

`nav_notes.FindAt (origin, radius)`, which that entity's file also puts on this table, asks
the map's set which annotations are at a point, `radius` defaulting to `FIND_RADIUS`. It
returns every annotation held there, nearest first, as found notes: iterate them with
`for note in found do`, and narrow them with `found:Filter (audience)`, `audience` a bot (an
entity, read as the annotator reads one) or an audience as a filter reads it
(`{ class, ent, player, team }`), or `found:Where (keep)`. Each filter returns new found notes,
so they chain, and leaves what it filtered whole.

```lua
-- is anything keeping this bot out of where it stands?
for note in nav_notes.FindAt (bot:GetPos ()):Filter (bot) do
	print (note.kind, note.name, note.reason)
end
```

`nav_notes.Iterator ()`, which the entity's file also puts on this table, walks the map's
annotations in drop order, as GMod's `player.Iterator` walks the players:
`for i, note in nav_notes.Iterator () do`. It is `ipairs` over the annotator's own list, so a
loop builds no table, and a drop or a removal is seen by the next loop. With no annotator on
the map, the walk is empty and none is made. It is the server's alone. Do not drop or remove
annotations inside a loop over it.

```lua
for _, note in nav_notes.Iterator () do print (note.kind, note.name) end
```

<!-- reference: module nav_notes lua/includes/modules/nav_notes.lua -->

| Name | What |
|---|---|
| `KINDS` | The set of annotation kinds: `no_pass`, `avoid_pass`, `prefer_pass`, `must_pass` |
| `FILTER_KEYS` | The set of keys a filter may have: `classes`, `entities`, `players`, `teams` |
| `AVOID_FACTOR` | `8`: an `avoid_pass`'s factor when it gives none |
| `PREFER_FACTOR` | `8`: a `prefer_pass`'s factor when it gives none |
| `FIND_RADIUS` | `32`: how far round a point `FindAt` looks when it is given no radius |
| `Parted (told, start, startPos, goal, goalPos)` | What a compute's path cost takes of a told's parts: `{ parts, start, from, goal, to, refused }`, the components `graph.meshsearch.ANY` where an area is not judged; `nil` where the told has none |
| `New (ports)` | Makes an empty, enabled set. `ports` is `{ areasNear (pos, radius) → area ids, audienceOf (bot) → audience?, defaults = { avoid, prefer } }`; `audienceOf` reads what `Filter` is handed, and with none `Filter` is handed an audience |

| Method of the set | What |
|---|---|
| `set:Drop (spec, now)` | Drops an annotation: `spec` is `{ kind, pos, radius, life?, factor?, filter?, name?, reason?, areas? }`. Returns it (it has `Remove ()`), or is refused |
| `set:Remove (note)` | Removes an annotation |
| `set:RemoveByName (name)` | Removes the annotations of a name |
| `set:RemoveAll ()` | Removes every annotation |
| `set:Expire (now)` | Removes those whose life is over |
| `set:SetEnabled (enabled)` | Turns the whole set on or off |
| `set:SetParts (parts, component)` | Tells every bot the props' parts its host judges, enabled or not: `parts` as `graph.meshsearch`'s `told.parts`, `component (id, pos)` the component a position in a judged area takes. `nil, nil` clears them |
| `set:Count ()` | How many annotations it holds |
| `set:Version ()` | A number that changes whenever the set does |
| `set:Notes ()` | Its annotations, a list |
| `set:BriefBot (who)` | What binds a bot: `{ version, closed, factors, must, parts, component }` |
| `set:FindAt (origin, radius)` | The annotations whose sphere (`pos`, `radius`) comes within `radius` (`FIND_RADIUS`) of `origin`, in three dimensions, nearest first: every one held, as found notes |

!!! note "Not yet checked live"
    `Parted` and `set:SetParts` are held by the tests alone. Two live checks are owed: a
    NextBot2 bot walking end to end under parts, and a ladder or drop pair under parts.

| Found notes | What |
|---|---|
| `for note in found do` | Each in order; a loop starts again from the first, and loops over the same found notes nest |
| `found:Filter (audience)` | Those binding `audience` (read by the set's `audienceOf`); none in a disabled set, which binds no bot |
| `found:Where (keep)` | Those `keep (note)` keeps |
| `found:Count ()` | How many |
| `found:List ()` | The annotations, a fresh list |
