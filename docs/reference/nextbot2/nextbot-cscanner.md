# nextbot_cscanner

**Realm:** shared entity; its methods are server only · **Source:** `lua/entities/nextbot_cscanner/`

Half-Life 2's city scanner on [`base_nextbot2`](base-nextbot2.md): a flying NPC that
patrols, follows and photographs people, and blinds enemies with its flash. It is the worked
example of two things: an NPC that **flies**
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

```lua
-- a scanner over the player's head, patrolling until it sees someone to inspect
local scanner = ents.Create ("nextbot_cscanner")
scanner:SetPos (Entity (1):GetPos () + Vector (0, 0, 128))
scanner:Spawn ()
```

The contract of each method and field (its description, parameters and returns) is written in the
source beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the
page shows only the overview and the example.

<!-- reference: methods ENT lua/entities/nextbot_cscanner -->

## Class fields

### `ENT.Base`

<!-- reference: entry ENT.Base -->

### `ENT.Type`

<!-- reference: entry ENT.Type -->

### `ENT.PrintName`

<!-- reference: entry ENT.PrintName -->

### `ENT.Category`

<!-- reference: entry ENT.Category -->

### `ENT.Spawnable`

<!-- reference: entry ENT.Spawnable -->

### `ENT.AdminOnly`

<!-- reference: entry ENT.AdminOnly -->

### `ENT.NextBotDefaults`

<!-- reference: entry ENT.NextBotDefaults -->

### `ENT.LocomotionDefaults`

<!-- reference: entry ENT.LocomotionDefaults -->

### `ENT.BodyDefaults`

<!-- reference: entry ENT.BodyDefaults -->

### `ENT.HULL_MINS`

<!-- reference: entry ENT.HULL_MINS -->

### `ENT.HULL_MAXS`

<!-- reference: entry ENT.HULL_MAXS -->

### `ENT.CrouchHeight`

<!-- reference: entry ENT.CrouchHeight -->

### `ENT.NextBotOverrideComponents`

<!-- reference: entry ENT.NextBotOverrideComponents -->

The flyer is the scanner's whole locomotion: a physics box pushed toward the velocity it wants, at
least 72 units over the ground beneath its goal. Its routes are the map's air nodes, read once a
map from `maps/graphs/<map>.ain`, by the links its tiny hull flies. It flies straight at its goal
where the map has no air nodes, and where nothing stands between it and the goal. A binary that
cannot set up its flight has its spawn refused, saying why.

### `ENT.Vision`

<!-- reference: entry ENT.Vision -->

Its relations are HL2's, set on its vision by class. It hates players, player allies (a GMod
citizen), rebels, antlions, conscripts, vortigaunts and hacked rollermines, likes the Combine, and
is neutral to the rest. While `ai_ignoreplayers` is on, it is neutral to every player.

## Setup and hooks

### `ENT:OnProfile ()`

<!-- reference: entry ENT.OnProfile -->

### `ENT:Initialize ()`

<!-- reference: entry ENT.Initialize -->

### `ENT:GetInitialAction ()`

<!-- reference: entry ENT.GetInitialAction -->

### `ENT:Think ()`

<!-- reference: entry ENT.Think -->

### `ENT:ShouldWorry (now)`

<!-- reference: entry ENT.ShouldWorry -->

### `ENT:OnInjured (dmg)`

<!-- reference: entry ENT.OnInjured -->

### `ENT:OnDeath ()`

<!-- reference: entry ENT.OnDeath -->

## What its actions ask of it

Its actions (`behavior.lua`) drive it by a port, which `Initialize` holds it to. These are the
port's methods, apart from `Health`, which is the entity's own. Positions are `Vector`s, and the
actions read them as `{ x, y, z }`.

### `ENT:Now ()`

<!-- reference: entry ENT.Now -->

### `ENT:Random ()`

<!-- reference: entry ENT.Random -->

### `ENT:MaxHealth ()`

<!-- reference: entry ENT.MaxHealth -->

### `ENT:Position ()`

<!-- reference: entry ENT.Position -->

### `ENT:Speed ()`

<!-- reference: entry ENT.Speed -->

### `ENT:YawTo (p)`

<!-- reference: entry ENT.YawTo -->

### `ENT:Target ()`

<!-- reference: entry ENT.Target -->

### `ENT:TargetPosition ()`

<!-- reference: entry ENT.TargetPosition -->

### `ENT:Inspect ()`

<!-- reference: entry ENT.Inspect -->

### `ENT:Release ()`

<!-- reference: entry ENT.Release -->

### `ENT:CanSeeEntity (who)`

<!-- reference: entry ENT.CanSeeEntity -->

Its actions ask it before a photograph, as HL2's scanner traces before one.

### `ENT:Enemy ()`

<!-- reference: entry ENT.Enemy -->

### `ENT:EnemyPosition ()`

<!-- reference: entry ENT.EnemyPosition -->

### `ENT:EnemyInSuit ()`

<!-- reference: entry ENT.EnemyInSuit -->

### `ENT:HurtSince (t)`

<!-- reference: entry ENT.HurtSince -->

### `ENT:HurtFrom ()`

<!-- reference: entry ENT.HurtFrom -->

### `ENT:PatrolSpot ()`

<!-- reference: entry ENT.PatrolSpot -->

### `ENT:FlyTo (p)`

<!-- reference: entry ENT.FlyTo -->

### `ENT:Hover ()`

<!-- reference: entry ENT.Hover -->

### `ENT:Photograph (who)`

<!-- reference: entry ENT.Photograph -->

### `ENT:PreFlash ()`

<!-- reference: entry ENT.PreFlash -->

### `ENT:Flash (who)`

<!-- reference: entry ENT.Flash -->

### `ENT:Ask (query)`

<!-- reference: entry ENT.Ask -->

## What its methods call

Two helpers stand behind the port's methods: `Inspect` looks for its target by `FindTarget`, and
`Photograph` and `Flash` each end in `Blind`.

### `ENT:FindTarget ()`

<!-- reference: entry ENT.FindTarget -->

### `ENT:Blind (who)`

<!-- reference: entry ENT.Blind -->

<!-- reference: rest ENT -->
