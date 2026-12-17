# base_nextsoldier

**Realm:** shared entity; almost all of its methods are server only ·
**Source:** `lua/entities/base_nextsoldier/`

The soldier, on [`base_nextbot2`](../nextbot2/base-nextbot2.md). The base it derives from is
the bot (its life, locomotion, body, vision and root action); this adds what a soldier is:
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

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

<!-- reference: methods ENT lua/entities/base_nextsoldier -->

## Class fields and profile

| Name | What |
|---|---|
| `ENT.Base` | `"base_nextbot2"` |
| `ENT.Type` | `"nextbot"` |
| `ENT.PrintName` | `"NextSoldier"` |
| `ENT.Spawnable` | `false` |
| `ENT.IsNextSoldier` | `true`. Marks an entity as on this base |
| `ENT.Behavior` | `"NextSoldier"`: its root action, deriving from `"NextBot2"` |
| `ENT.NextBotDefaults` | `SpawnHealth = 100`, `RagdollOnDeath = true`, `Factions = {}` (the factions it joins as it is made; it hates each one's enemy), `DefaultRelationship = D_NU` |
| `ENT.LocomotionDefaults` | `WalkSpeed = 90`, `RunSpeed = 220`, `DeathDropHeight = 200` |
| `ENT.BodyDefaults` | `Model`, `Weapons = {}` (weapon classes; it is given one at random as it spawns). Unset by default: `BloodColor`, `CollisionBounds`, `IdleAnimation`, `WalkAnimation`, `RunAnimation`, `OnDamageSounds`, `OnDeathSounds` |
| `ENT.IntentionDefaults` | `ReachEnemyRange = 600` (farther than this, it chases), `AvoidEnemyRange = 0` (nearer than this, it backs away), `RangeAttackRange = 1500`, `MeleeAttackRange = 60` |
| `ENT.ProfileTables` | `base_nextbot2`'s four and `IntentionDefaults` |

## Hooks a class defines

| Name | What |
|---|---|
| `ENT:CustomInitialize ()` | Called at the end of `Initialize`. Empty by default |
| `ENT:CustomThink ()` | Called every update while alive, before its intention. Empty by default |
| `ENT:OnIdle ()` | Called each update it has no enemy |
| `ENT:OnChaseEnemy (enemy)` | Its enemy is beyond its reach. Return `true` to handle it; else the base chases, a step each update (its locomotion's `Chase`) |
| `ENT:OnAvoidEnemy (enemy)` | Its enemy is nearer than its avoid range. Return `true` to handle it; else the base backs away |
| `ENT:OnIdleEnemy (enemy)` | Its enemy is in between. Return `true` to handle it; else the base faces it |
| `ENT:OnRangeAttack (enemy)` | Its enemy is in sight and in gun range. Return `true` to handle it; else the base fires (`RangeAttack`) |
| `ENT:OnMeleeAttack (enemy, weapon)` | Its enemy is in melee reach and it holds a melee weapon. Return `true` to handle it; the base has no strike of its own |
| `ENT:OnWeaponChange (old, new)` | Its active weapon changed. Empty by default |
| `ENT:OnAnimEvent (event, ...)` | Empty by default. What calls it was not determined |
| `ENT:OnTakeDamage (dmg, hitgroup)` | Returns `nil` by default. What calls it was not determined |
| `ENT:OnTraceAttack (dmg, dir, trace)` | A default hook; what calls it was not determined |
| `ENT:OnDealtDamage (victim, dmg)` | A default hook; what calls it was not determined |
| `ENT:GetDesiredSpeed ()` | How fast it wants to go: its run while closing in on its enemy, else its walk. A class weighs its own state |

## Setup and update

| Name | What |
|---|---|
| `ENT:Initialize ()` | The bot (`base_nextbot2`'s), then the soldier: its weapons' and aim's state, its intention and ranges, a weapon from its profile, and `CustomInitialize` |
| `ENT:NeededComponents ()` | All four: a soldier has every component, and a class on it that turns one off is refused at its spawn |
| `ENT:NetworkedFields ()` | The base's fields, and `fighting` and `enemy` |
| `ENT:SetupCache ()` | The base's, and each gun's muzzle attachment |
| `ENT:ShouldWorry (now)` | The base's factors, with its squad's adherence to its director |
| `ENT:Team ()` | The team it fights for: its NW2 integer `ws_team`, set by the gamemode; `TEAM_UNASSIGNED` when unset |
| `ENT:MayAct ()` | Whether an action may steer its body: alive, not climbing, AI not switched off |
| `ENT:IntentionUpdate (interval)` | One update of its intention. Its root calls it |
| `ENT:SetAIDisabled (disabled)` | Switches its intention off or on |
| `ENT:IsAIDisabled ()` | Whether its intention is switched off |
| `ENT:ReadRanges ()` | Reads its profile's ranges again; call it after changing `self.IntentionDefaults` |
| `ENT:Draw ()` | *Client.* Turns its head (the host's `GazeUpdate`), then draws it |

## Weapons and aim

| Name | What |
|---|---|
| `ENT:GiveWeapon (class)` | Gives it a weapon of a class. Returns the weapon |
| `ENT:GetWeapons ()` | Its weapons, by class |
| `ENT:GetActiveWeapon ()` | The weapon it holds |
| `ENT:SelectWeapon (weapon)` | Makes a weapon the one it holds |
| `ENT:RemoveWeapon (class)` | Takes a weapon away |
| `ENT:IsMeleeWeapon (weapon)` | Whether a weapon is a melee weapon |
| `ENT:ProjectileOf (weapon)` | A gun's projectile stats, or `nil` for a gun of bullets or none |
| `ENT:RangeAttack (enemy, weapon)` | Fires one shot of its gun when its magazine is ready and its aim is on the enemy. Returns `true` when a shot left the gun. Only guns in [`nextsoldier.body.weapons.STATS`](body.md#nextsoldierbodyweapons) are fired |
| `ENT:MeleeAttack (enemy, weapon)` | Nothing of the base's own: a melee strike is the class's (`OnMeleeAttack`) |
| `ENT:LineOfFire (src, enemy, weapon)` | Whether a shot from `src` reaches the enemy before anything else; a wall or a teammate in the way holds the shot |
| `ENT:Shoot (stats, src, enemy, weapon)` | Fires a gun's bullets along its aim, within its spread |
| `ENT:Throw (stats, src, enemy)` | Fires a gun's projectile along its aim, leading the enemy |
| `ENT:GetHoldType ()` | The hold type it carries its weapon in; calm with no enemy |
| `ENT:OnBodyAim (now)` | Aims its upper body at the enemy in sight, panned as a hand pans (the host's `Marksmanship ()`); with none, straight ahead |
| `ENT:AimedFrom (src)` | Where its gun, at `src`, points |

## Notes

- Everything of [`base_nextbot2`](../nextbot2/base-nextbot2.md) applies: movement, vision,
  relationships, the battery, networked fields.
- While its battery is exhausted, a soldier with an enemy backs off 300 units whatever the
  range.
