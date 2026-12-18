# func_nav_prerequisite

**Realm:** server · **Source:** `lua/entities/func_nav_prerequisite.lua`

TF2's brush entity: one `must_pass` annotation over the nav areas in its volume, so an actor's
route goes through it first. The annotation is held by the map's
[`info_annotator`](info-annotator.md), and an actor counts it visited once it stands within the
brush's larger half-width of its centre. `TeamNum` (2 or 3) binds that team's actors alone;
otherwise every team's. `StartDisabled`, `Enable` and `Disable` work as TF2's. TF2's `Task`,
`Entity` and `Value` keys are not kept, so the brush asks an actor only to pass through it.

The contract of each method (its description, parameters and returns) is written in the source
beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the page
shows only the overview.

<!-- reference: methods ENT lua/entities/func_nav_prerequisite.lua -->

## `ENT.Type`

<!-- reference: entry ENT.Type -->

## `ENT.Base`

<!-- reference: entry ENT.Base -->

<!-- reference: rest ENT -->
