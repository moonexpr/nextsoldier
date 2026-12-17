# func_nav_prerequisite

**Realm:** server · **Source:** `lua/entities/func_nav_prerequisite.lua`

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

TF2's brush entity: one `must_pass` annotation over the nav areas in its volume, so a bot's
route goes through it first. `TeamNum` (2 or 3) binds that team's bots alone; otherwise
every team's. `StartDisabled`, `Enable` and `Disable` work as TF2's. TF2's `Task`, `Entity`
and `Value` keys are not kept.

<!-- reference: methods ENT lua/entities/func_nav_prerequisite.lua -->

| Name | What |
|---|---|
| `ENT.Type` | `"brush"` |
| `ENT.Base` | `"base_brush"` |
| `ENT:KeyValue (key, value)` | Reads its keyvalues |
| `ENT:Initialize ()` | Sets it up, enabled unless it starts disabled |
| `ENT:InputEnable ()` | Drops its `must_pass` annotation, once |
| `ENT:InputDisable ()` | Removes its annotation |
| `ENT:AcceptInput (name, activator, caller, value)` | Routes an input to its `Input...` method |
| `ENT:OnRemove ()` | Removes its annotation |
