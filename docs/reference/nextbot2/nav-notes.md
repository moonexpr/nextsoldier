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

<!-- reference: module nav_notes lua/includes/modules/nav_notes.lua -->

| Name | What |
|---|---|
| `KINDS` | The set of annotation kinds: `no_pass`, `avoid_pass`, `prefer_pass`, `must_pass` |
| `FILTER_KEYS` | The set of keys a filter may have: `classes`, `entities`, `players`, `teams` |
| `AVOID_FACTOR` | `8`: an `avoid_pass`'s factor when it gives none |
| `PREFER_FACTOR` | `8`: a `prefer_pass`'s factor when it gives none |
| `New (ports)` | Makes an empty, enabled set. `ports` is `{ areasNear (pos, radius) → area ids, defaults = { avoid, prefer } }` |

| Method of the set | What |
|---|---|
| `set:Drop (spec, now)` | Drops an annotation: `spec` is `{ kind, pos, radius, life?, factor?, filter?, name?, reason?, areas? }`. Returns it (it has `Remove ()`), or is refused |
| `set:Remove (note)` | Removes an annotation |
| `set:RemoveByName (name)` | Removes the annotations of a name |
| `set:RemoveAll ()` | Removes every annotation |
| `set:Expire (now)` | Removes those whose life is over |
| `set:SetEnabled (enabled)` | Turns the whole set on or off |
| `set:Count ()` | How many annotations it holds |
| `set:Version ()` | A number that changes whenever the set does |
| `set:Notes ()` | Its annotations, a list |
| `set:BriefBot (who)` | What binds a bot: `{ version, closed, factors, must }` |
