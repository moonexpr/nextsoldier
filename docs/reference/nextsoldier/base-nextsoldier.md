# base_nextsoldier

**Realm:** shared entity; almost all of its methods are server only ·
**Source:** `lua/entities/base_nextsoldier/`

The soldier, on [`base_nextbot2`](../nextbot2/base-nextbot2.md). The base it derives from is
the NPC (its life, locomotion, body, vision and root action); this adds what a soldier is:
its **factions**, whom it fights and how (its **intention**), what **weapons** it holds, and
where it **aims**.

A soldier class sets `ENT.Base = "base_nextsoldier"`, the profile values it changes, and the
hooks it wants:

```lua
ENT.Base = "base_nextsoldier"
ENT.Type = "nextbot"
ENT.PrintName = "Rifleman"
ENT.Spawnable = true

ENT.NextBotDefaults = { SpawnHealth = 150, Factions = { "rebels" } }
ENT.BodyDefaults = { Model = "models/player/group03/male_07.mdl", Weapons = { "weapon_smg1" } }
ENT.IntentionDefaults = { ReachEnemyRange = 900, RangeAttackRange = 1800 }
```

It needs a host that answers the soldier's part
([`nextsoldier.host`](host.md)): the default host does, with no factions.

Each update while alive, the root action `"NextSoldier"` runs the class's `CustomThink`,
then (unless climbing or switched off) sets its pace and runs its intention: it looks; with
no enemy it calls `OnIdle`; with one it chases, backs away or faces it by distance, then
attacks if the enemy is in sight and in range. Each step first offers the class a hook; the
base acts only when the hook returns `false` or `nil`.

The contract of each method and field (its description, parameters and returns) is written in the
source beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the
page shows only the overview and the example.

<!-- reference: methods ENT lua/entities/base_nextsoldier -->

## Class fields and profile

A class sets only the profile values it changes, in a table of the same name. Each soldier reads its own
copy under that name, which only it changes.

### `ENT.Base`

<!-- reference: entry ENT.Base -->

### `ENT.Type`

<!-- reference: entry ENT.Type -->

### `ENT.PrintName`

<!-- reference: entry ENT.PrintName -->

### `ENT.Spawnable`

<!-- reference: entry ENT.Spawnable -->

### `ENT.IsNextSoldier`

<!-- reference: entry ENT.IsNextSoldier -->

### `ENT.Behavior`

<!-- reference: entry ENT.Behavior -->

### `ENT.NextBotDefaults`

<!-- reference: entry ENT.NextBotDefaults -->

### `ENT.LocomotionDefaults`

<!-- reference: entry ENT.LocomotionDefaults -->

### `ENT.BodyDefaults`

<!-- reference: entry ENT.BodyDefaults -->

### `ENT.IntentionDefaults`

<!-- reference: entry ENT.IntentionDefaults -->

### `ENT.ProfileTables`

<!-- reference: entry ENT.ProfileTables -->

## Hooks a class defines

The base or the engine calls these, and the base keeps a default for each, so a class defines only
the hooks it wants and may call a default through. A hook of the fight's steps returns `true` to say
it handled the step; the base acts only when it returns `false` or `nil`.

### `ENT:CustomInitialize ()`

<!-- reference: entry ENT.CustomInitialize -->

### `ENT:CustomThink ()`

<!-- reference: entry ENT.CustomThink -->

### `ENT:OnIdle ()`

<!-- reference: entry ENT.OnIdle -->

### `ENT:OnChaseEnemy (enemy)`

<!-- reference: entry ENT.OnChaseEnemy -->

### `ENT:OnAvoidEnemy (enemy)`

<!-- reference: entry ENT.OnAvoidEnemy -->

### `ENT:OnIdleEnemy (enemy)`

<!-- reference: entry ENT.OnIdleEnemy -->

### `ENT:OnRangeAttack (enemy)`

<!-- reference: entry ENT.OnRangeAttack -->

### `ENT:OnMeleeAttack (enemy, weapon)`

<!-- reference: entry ENT.OnMeleeAttack -->

### `ENT:OnWeaponChange (old, new)`

<!-- reference: entry ENT.OnWeaponChange -->

### `ENT:OnAnimEvent (event, ...)`

<!-- reference: entry ENT.OnAnimEvent -->

### `ENT:OnTakeDamage (dmg, hitgroup)`

<!-- reference: entry ENT.OnTakeDamage -->

### `ENT:OnTraceAttack (dmg, dir, trace)`

<!-- reference: entry ENT.OnTraceAttack -->

### `ENT:OnDealtDamage (victim, dmg)`

<!-- reference: entry ENT.OnDealtDamage -->

### `ENT:GetDesiredSpeed ()`

<!-- reference: entry ENT.GetDesiredSpeed -->

## Setup and update

### `ENT:Initialize ()`

<!-- reference: entry ENT.Initialize -->

### `ENT:NeededComponents ()`

<!-- reference: entry ENT.NeededComponents -->

### `ENT:NetworkedFields ()`

<!-- reference: entry ENT.NetworkedFields -->

### `ENT:SetupCache ()`

<!-- reference: entry ENT.SetupCache -->

### `ENT:ShouldWorry (now)`

<!-- reference: entry ENT.ShouldWorry -->

### `ENT:Team ()`

<!-- reference: entry ENT.Team -->

### `ENT:MayAct ()`

<!-- reference: entry ENT.MayAct -->

### `ENT:IntentionUpdate (interval)`

<!-- reference: entry ENT.IntentionUpdate -->

### `ENT:SetAIDisabled (disabled)`

<!-- reference: entry ENT.SetAIDisabled -->

### `ENT:IsAIDisabled ()`

<!-- reference: entry ENT.IsAIDisabled -->

### `ENT:ReadRanges ()`

<!-- reference: entry ENT.ReadRanges -->

### `ENT:Draw ()`

<!-- reference: entry ENT.Draw -->

## Weapons and aim

The intention decides when to fire, and the body fires, as TF2 splits them. Only guns in
[`nextsoldier.body.weapons.STATS`](body.md#nextsoldierbodyweapons), or CS:S weapons carrying a
soldier's stats, are fired.

### `ENT:GiveWeapon (class)`

<!-- reference: entry ENT.GiveWeapon -->

### `ENT:GetWeapons ()`

<!-- reference: entry ENT.GetWeapons -->

### `ENT:GetActiveWeapon ()`

<!-- reference: entry ENT.GetActiveWeapon -->

### `ENT:SelectWeapon (weapon)`

<!-- reference: entry ENT.SelectWeapon -->

### `ENT:RemoveWeapon (class)`

<!-- reference: entry ENT.RemoveWeapon -->

### `ENT:IsMeleeWeapon (weapon)`

<!-- reference: entry ENT.IsMeleeWeapon -->

### `ENT:ProjectileOf (weapon)`

<!-- reference: entry ENT.ProjectileOf -->

### `ENT:RangeAttack (enemy, weapon)`

<!-- reference: entry ENT.RangeAttack -->

### `ENT:MeleeAttack (enemy, weapon)`

<!-- reference: entry ENT.MeleeAttack -->

### `ENT:LineOfFire (src, enemy, weapon)`

<!-- reference: entry ENT.LineOfFire -->

### `ENT:Shoot (stats, src, enemy, weapon)`

<!-- reference: entry ENT.Shoot -->

### `ENT:Throw (stats, src, enemy)`

<!-- reference: entry ENT.Throw -->

### `ENT:GetHoldType ()`

<!-- reference: entry ENT.GetHoldType -->

### `ENT:OnBodyAim (now)`

<!-- reference: entry ENT.OnBodyAim -->

### `ENT:AimedFrom (src)`

<!-- reference: entry ENT.AimedFrom -->

<!-- reference: rest ENT -->

## Notes

- Everything of [`base_nextbot2`](../nextbot2/base-nextbot2.md) applies: movement, vision,
  relationships, the battery, networked fields.
- While its battery is exhausted, a soldier with an enemy backs off 300 units whatever the
  range.
