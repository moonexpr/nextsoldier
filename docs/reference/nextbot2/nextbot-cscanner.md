# nextbot_cscanner

**Realm:** shared entity; its methods are server only · **Source:** `lua/entities/nextbot_cscanner/`

Half-Life 2's city scanner on [`base_nextbot2`](base-nextbot2.md): a flying bot that
patrols, follows and photographs people, and blinds enemies with its flash. It is the worked
example of two things: a bot that **flies**
([`nextbot2.locomotion.flight`](locomotion.md#nextbot2locomotionflight), given through
`ENT.NextBotOverrideComponents.locomotion`), and a **family of actions** with required responders
([`action_registry.Responders`](action-registry.md#action_registryresponders-name-events-owner)).

Its behaviour, in `behavior.lua`:

```
NextBot2 > ScannerMonitor > ScannerPatrol
ScannerFollow, ScannerAttack or ScannerEvacuate, suspending the monitor and its patrol
```

The actions are a family, `Scanner`, whose responders are three questions: `ShouldFollow`,
`ShouldEvacuate` and `ShouldAttack`. Each action answers all three itself. The monitor asks
them of what is running and suspends for the first answered yes.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

<!-- reference: methods ENT lua/entities/nextbot_cscanner -->

## Class fields

| Name | What |
|---|---|
| `ENT.Base` | `"base_nextbot2"` |
| `ENT.Type` | `"nextbot"` |
| `ENT.PrintName` | Its name in the spawn menu |
| `ENT.Category` | Its spawn menu category |
| `ENT.Spawnable` | Whether it is in the spawn menu |
| `ENT.AdminOnly` | Whether only admins may spawn it |
| `ENT.NextBotDefaults` | Its profile: health and death |
| `ENT.LocomotionDefaults` | Its profile: speeds |
| `ENT.BodyDefaults` | Its profile: model and hull |
| `ENT.HULL_MINS` | `Vector (-8, -8, -4)`: its hull's lower corner |
| `ENT.HULL_MAXS` | `Vector (8, 8, 4)`: its hull's upper corner |
| `ENT.CrouchHeight` | A crouch height inside its small hull: a flyer never crouches, but the body component still needs one |
| `ENT.NextBotOverrideComponents` | Gives its own locomotion: the physics flyer |
| `ENT.Vision` | Its vision, HL2's scanner's: its look distance and field of view; whom it sees it fights at once |

## Setup and hooks

| Name | What |
|---|---|
| `ENT:OnProfile ()` | Sets this scanner's profile before it is built |
| `ENT:Initialize ()` | The base's, then the scanner's own state |
| `ENT:GetInitialAction ()` | Its first action: its monitor over a patrol |
| `ENT:ShouldWorry (now)` | Has it look as often as its vision can, calm or not |
| `ENT:Think ()` | Sets HL2's class relationships on its vision at intervals, then thinks as its base does |
| `ENT:OnInjured (dmg)` | The base's, and remembers when and where from it was hurt |
| `ENT:OnDeath ()` | It bursts |

## What its actions ask of it

The port its actions drive it by. Positions are plain `{ x, y, z }` tables.

| Name | What |
|---|---|
| `ENT:Now ()` | The time |
| `ENT:Random ()` | A draw from 0 to 1 |
| `ENT:MaxHealth ()` | Its full health |
| `ENT:Position ()` | Where it is |
| `ENT:Speed ()` | How fast its physics box flies |
| `ENT:YawTo (p)` | Degrees its facing is off the way to `p`, across the ground |
| `ENT:HurtSince (t)` | Whether it was hurt since time `t` |
| `ENT:HurtFrom ()` | Where its last hurt came from, or `nil` |
| `ENT:Enemy ()` | Whom it fights, or `nil` |
| `ENT:EnemyPosition ()` | Where its enemy is, or `nil` |
| `ENT:EnemyInSuit ()` | Whether its enemy is a player wearing the HEV suit, whom it attacks from nearer |
| `ENT:Target ()` | Whom it inspects, kept from when its actions looked until they let them go |
| `ENT:TargetPosition ()` | Where the one it inspects is, or `nil` |
| `ENT:Inspect ()` | Looks for someone to inspect and keeps them; `nil` when there is no one |
| `ENT:Release ()` | Lets go of whom it inspects |
| `ENT:FindTarget ()` | The nearest it sees in range that it does not like |
| `ENT:CanSeeEntity (who)` | Whether nothing opaque lies between it and `who` |
| `ENT:Ask (query)` | Its behaviour's answer to a query, from the innermost action out (`nextbot2.engine.Query`) |
| `ENT:PatrolSpot ()` | A spot to fly to, or `nil` |
| `ENT:FlyTo (p)` | Orders its locomotion to fly to `p` |
| `ENT:Hover ()` | Orders its locomotion to hold where it is |
| `ENT:Blind (who)` | Whites out a player facing it with nothing between, by how squarely they face it |
| `ENT:Photograph (who)` | Takes a photograph: its flash and sound |
| `ENT:PreFlash ()` | Its attack's red warning |
| `ENT:Flash (who)` | Its attack's flash |

## Notes

- `ENT:CanSeeEntity (who)` here takes over the base's method of the same name with a different
  meaning (a line-of-sight trace, not the vision's memory).
