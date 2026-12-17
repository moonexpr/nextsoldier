# info_annotator

**Realm:** server · **Source:** `lua/entities/info_annotator.lua`

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

The controller of the map's [nav annotations](nav-notes.md). A map has
one: its own where a mapper placed it, else one NextBot2 makes as the map loads and again
after a cleanup. Reach it with `nav_notes.Annotator ()`.

```lua
-- close the nav areas within 128 units of a point for 30 seconds
nav_notes.Annotator ():Drop ({ kind = "no_pass", pos = Vector (0, 0, 0), radius = 128, life = 30 })
```

`Drop` takes `{ kind, pos, radius }` and, optionally, `life` (seconds), `factor`, `filter`
(a table with any of `classes`, `entities`, `players`, `teams`), `name`, `reason` and
`areas` (area ids given outright, instead of found by radius). It returns the annotation,
which has `Remove ()`.

For mappers: keyvalues `avoidfactor`, `preferfactor`, `startdisabled`; inputs `Enable`,
`Disable`, `Drop` (`"kind target radius [life]"`), `Remove` (a name), `RemoveAll`; outputs
`OnDropped`, `OnExpired`.

<!-- reference: methods ENT lua/entities/info_annotator.lua -->

| Name | What |
|---|---|
| `ENT.Type` | `"point"` |
| `ENT.Base` | `"base_point"` |
| `ENT:KeyValue (key, value)` | Reads its keyvalues |
| `ENT:Initialize ()` | Makes its annotation set |
| `ENT:Drop (spec)` | Drops an annotation now. Returns the annotation |
| `ENT:SetParts (parts, component)` | Tells every bot the props' parts a host judges (`nav_notes`' `set:SetParts`); `nil, nil` clears them |
| `ENT:RemoveByName (name)` | Removes its annotations of a name, as the `Remove` input does. Returns how many it removed |
| `ENT:BriefBot (bot)` | What binds `bot`: `{ version, closed, factors, must, parts, component }` |
| `ENT:BriefPathCost (bot)` | What the annotations binding `bot` price its path by (closed areas and factors), or `nil` where none does |
| `ENT:FindAt (origin, radius)` | The annotations at `origin` (`nav_notes`' `set:FindAt`), every one held, as found notes; their `Filter` takes a bot or an audience. `nav_notes.FindAt` asks the map's annotator this |
| `ENT:Think ()` | Expires annotations whose life is over |
| `ENT:InputEnable ()` | The `Enable` input |
| `ENT:InputDisable ()` | The `Disable` input |
| `ENT:InputRemove (value)` | The `Remove` input: removes the annotation named |
| `ENT:InputRemoveAll ()` | The `RemoveAll` input |
| `ENT:InputDrop (value)` | The `Drop` input: `"kind target radius [life]"`, at the named entity. A bad one drops nothing and says why |
| `ENT:AcceptInput (name, activator, caller, value)` | Routes an input to its `Input...` method |
