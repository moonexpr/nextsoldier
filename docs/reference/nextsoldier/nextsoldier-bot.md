# nextsoldier_bot

**Realm:** server · **Source:** `lua/nextbots/nextsoldier_bot/init.lua`

NextSoldier's soldier as a bot player: a bot player class deriving from
[`base_nextbot_player`](../nextbot2/base-nextbot-player.md), as
[`base_nextsoldier`](base-nextsoldier.md) is the soldier as an NPC. It reads foundation,
NextBot2 and NextSoldier alone, so any gamemode can field it, and a mode's own soldier bot
derives from it (`BOT.Base = "nextsoldier_bot"`): WetSands' `ws_bot_soldier`, the AI war's bot,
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
(`include ("nextbots/nextsoldier_bot/sv_port.lua").Extend (MyPort)`) and then define what is
the mode's, so a reload of the derived class reaches a live bot's port.

It opts into a vision (`BOT.Vision`), and its port judges threats on it. What it does as a
soldier is its mode's to run: it has no root of its own, and whoever enlists it inserts its
tree and hands it an entry, `{ soldier, intention }`. Nothing in the class looks or steers on
its own, so each look the mode makes three calls (WetSands' `LookAround`, run by its war's
calendar): the port's `Steer (now)`, which lays its kept move toward where its body is sent;
its vision's `Look ()`; and `BOT:TellSight (me, vision:Events ())`, which tells its orders what
the vision saw. A mode that makes none leaves the vision unread and the bot standing. Two live
checks are owed (the API plan's C5, `docs/api-authoring-plan.md`): a full 8v8 match of these bots, and a
plain `nextsoldier_bot` walking on the kept move under a mode that makes these calls.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

<!-- reference: methods BOT lua/nextbots/nextsoldier_bot -->

## Its class

| Name | What |
|---|---|
| `BOT.Base` | `"base_nextbot_player"` |
| `BOT.Vision` | A soldier's vision, the one it opts into: 4000 units across 90 degrees, noticing an enemy within 256 whichever way it faces |
| `BOT.soldierPort` | Its port class, `nextsoldier.behavior.PORT` whole, filled again in place on a reload |
| `BOT:GetRootAction (me)` | None: whoever enlists it inserts each life's tree |
| `BOT:ComponentClass (me, kind)` | None: its components are the engine's own |

## Enlisting and its life

| Name | What |
|---|---|
| `BOT:Enlisted (me, entry)` | Keeps the entry it was enlisted with, `{ soldier, intention }` |
| `BOT:Discharged (me)` | Lets its entry go |
| `BOT:Enlistment (me)` | The entry it was enlisted with, or `nil` |
| `BOT:CreateSoldierPort (me, team)` | Its port over the player: its vision, the host's marksmanship |
| `BOT:EquipKit (me)` | Armed anew by the player's own class (`SetModel`, `Loadout`) |
| `BOT:OnHurt (me, attacker, healthLeft, damage)` | Enlisted, its vision notices the attacker and its orders hear `OnInjured` |
| `BOT:TellSight (me, events)` | Tells its orders what its vision saw, and the response rules its contacts |
| `BOT:StartCommand (me, cmd)` | Enlisted and alive, its command is left as its drive made it; else it presses nothing |
| `BOT:DebugSubject (me)` | Its subject for the `nb2_debug` layer while it is enlisted |
