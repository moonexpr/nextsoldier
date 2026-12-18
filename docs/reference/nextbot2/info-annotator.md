# info_annotator

**Realm:** server · **Source:** `lua/entities/info_annotator.lua`

The controller of the map's [nav annotations](nav-notes.md). A map has
one: its own where a mapper placed it, else one NextBot2 makes as the map loads and again
after a cleanup. Reach it with `nav_notes.Annotator ()`.

```lua
-- close the nav areas within 128 units of a point for 30 seconds
nav_notes.Annotator ():Drop ({ kind = "no_pass", pos = Vector (0, 0, 0), radius = 128, life = 30 })
```

For mappers: keyvalues `avoidfactor`, `preferfactor`, `startdisabled`; inputs `Enable`,
`Disable`, `Drop` (`"kind target radius [life]"`), `Remove` (a name), `RemoveAll`; outputs
`OnDropped`, `OnExpired`, each with the annotation's name as its parameter.

The contract of each method (its description, parameters and returns) is written in the source
beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the page
shows only the overview and the example.

<!-- reference: methods ENT lua/entities/info_annotator.lua -->

## `ENT.Type`

<!-- reference: entry ENT.Type -->

## `ENT.Base`

<!-- reference: entry ENT.Base -->

<!-- reference: rest ENT -->
