# player_nextsoldier

**Realm:** server · **Source:** `lua/nextbots/player_nextsoldier/init.lua`

NextSoldier's soldier as a bot player: a bot player class deriving from
[`base_nextbot_player`](../nextbot2/base-nextbot-player.md), as
[`base_nextsoldier`](base-nextsoldier.md) is the soldier as an NPC. It reads foundation,
NextBot2 and NextSoldier alone, so any gamemode can field it, and a mode's own soldier bot player
derives from it (`BOT.Base = "player_nextsoldier"`): WetSands' `player_beachbot`, the AI war's bot player,
is one.

Its folder is `init.lua` and four parts it includes by hand, each returning an `Extend (Port)`
that defines its methods on a port class:

| Part | What it gives the port |
|---|---|
| `sv_port.lua` | The [soldier port](behavior.md) whole over a bot player: its enemy and its body's measures, its moves, looks and scope, and what a mode it does not know would answer (no cart, pose, gadget or medic). It walks on the kept move (`FollowPath`, [base_nextbot_player](../nextbot2/base-nextbot-player.md)) |
| `sv_walk.lua` | Its straight walks and hops, swept with its own hull; `Extend (Port, facts)` takes the mode's walk measures |
| `sv_legs.lua` | The legs' port, so NextLegs moves it; the dangers and teammates it senses are its mode's to fill |
| `sv_threats.lua` | How much of a threat its contact is to it and its teammates (`ThreatTier`, `nextsoldier.behavior.danger`) |

A derived class's parts include the same files by their LUA path
(`include ("nextbots/player_nextsoldier/sv_port.lua").Extend (MyPort)`) and then define what is
the mode's, so a reload of the derived class reaches a live bot player's port.

It opts into a vision (`BOT.Vision`), and its port judges threats on it. What it does as a
soldier is its mode's to run: it has no root of its own, and whoever enlists it inserts its
tree and hands it an entry, `{ soldier, intention }`. Nothing in the class looks or steers on
its own, so each look the mode makes three calls (WetSands' `LookAround`, run by its war's
calendar): the port's `Steer (now)`, which lays its kept move toward where its body is sent;
its vision's `Look ()`; and `BOT:TellSight (me, vision:Events ())`, which tells its orders what
the vision saw. A mode that makes none leaves the vision unread and the bot player standing. Two live
checks are owed (the API plan's C5, [`docs/api-authoring-plan.md`](https://github.com/moonexpr/nextsoldier/blob/indev/docs/api-authoring-plan.md)): a full 8v8 match of these bot players, and a
plain `player_nextsoldier` walking on the kept move under a mode that makes these calls.

The contract of each method and field (its description, parameters and returns) is written in the
source beside the code, and the site fills it in below. On GitHub, where nothing is filled in, the
page shows only the overview and the example.

A mode that enlists a bot player inserts its tree, makes its port and hands it the entry; each look it
then makes the three calls:

```lua
local Player = nextbot2.player

local bot = Player.Create ("player_nextsoldier", "Rifleman")
local class = Player.InputController (bot)
local soldier = class:CreateSoldierPort (bot, bot:Team ())
-- intention: the tree the mode inserted for this life
class:Enlisted (bot, { soldier = soldier, intention = intention })

-- each look, from the mode's own schedule
soldier:Steer (CurTime ())
soldier.vision:Look ()
class:TellSight (bot, soldier.vision:Events ())
```

<!-- reference: methods BOT lua/nextbots/player_nextsoldier -->

## Its class

### `BOT.Base`

<!-- reference: entry BOT.Base -->

### `BOT.Vision`

<!-- reference: entry BOT.Vision -->

### `BOT.soldierPort`

<!-- reference: entry BOT.soldierPort -->

### `BOT:GetRootAction (me)`

<!-- reference: entry BOT.GetRootAction -->

### `BOT:GetComponentClass (me, kind)`

<!-- reference: entry BOT.GetComponentClass -->

## Enlisting and its life

### `BOT:Enlisted (me, entry)`

<!-- reference: entry BOT.Enlisted -->

### `BOT:Discharged (me)`

<!-- reference: entry BOT.Discharged -->

### `BOT:Enlistment (me)`

<!-- reference: entry BOT.Enlistment -->

### `BOT:CreateSoldierPort (me, team)`

<!-- reference: entry BOT.CreateSoldierPort -->

### `BOT:EquipKit (me)`

<!-- reference: entry BOT.EquipKit -->

### `BOT:OnHurt (me, attacker, healthLeft, damage)`

<!-- reference: entry BOT.OnHurt -->

### `BOT:TellSight (me, events)`

<!-- reference: entry BOT.TellSight -->

### `BOT:StartCommand (me, cmd)`

<!-- reference: entry BOT.StartCommand -->

### `BOT:DebugSubject (me)`

<!-- reference: entry BOT.DebugSubject -->

<!-- reference: rest BOT -->
