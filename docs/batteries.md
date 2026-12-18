# Batteries: what an actor, a squad and a team have left to spend

A battery is at once fatigue in play and the budget of costly work: an agent
that has spent itself slows down, and a crowd of tired agents costs the
server less. There are three, one a level. They share one structure,
`nextbot2.behavior.battery`. It recharges by time, so nothing ticks it. It
is exhausted at `empty` and stays so until it recovers past `recovered`, so
what it forces ends once rather than flapping at the line.

**Off by default.** `nextbot2.behavior.battery.Enable(true)` turns every
battery on at once; until then each spends and recharges nothing and is never
exhausted, so nothing in the last column below happens, at any level. The
costs and rewards stay in the code as calls that do nothing. Batteries are a
layer of behaviour on work not yet proven live (the owner's call, 2026-11-19),
so they stay off until that work is.

| Level | Holds it | Measures | Drawn by | Recharged by | Spent, it forces |
|---|---|---|---|---|---|
| **Actor** | `base_nextbot2` (`state.battery`, `ENT:GetBattery()`) | its tactical monitor's means | sprinting (a second above its walk), each look (`ScanCost × (0.2 s / interval)^ScanCurve`: at the default curve 5 a second looking every 0.2 s, 0.2 a second every 1 s, so long looks cost 25 times less), each path computed, each climb, each sprint jump | time; a manoeuvre made unseen (a climb, hop, vault, ledge or ladder finished with no stress on it); an ambush it springs on sight | its walk, no sprint jump (it holds at the take-off and recharges), its slowest look (1 s), `ShouldRetreat` answered yes by its root (asked last, so what it runs answers first), and a soldier backs off its enemy (300 u) while still fighting |
| **Squad** | its order (`group_identity`'s `order.battery`) | its effectiveness | each casualty; a director's command left unmet past its grace (once) | time; a director's command met (`Director.Met`); an ambush sprung on sight | it musters: its mode `CLOSE` until it recovers, and `order:Mustering()` says so, for the mode hosting it to give it a `Muster` to recharge at |
| **Team** | the mode hosting the soldiers (below) | its mission's performance | (the mode's) | (the mode's) | (the mode's) |

Costs and rewards are tunable. An actor's are its profile's
`BatteryDefaults` (`Capacity`, `Recharge`, `Empty`, `Recovered`,
`SprintCost`, `ScanCost`, `ScanCurve`, `RepathCost`, `ClimbCost`,
`SprintJumpCost`, `ManeuverReward`,
`AmbushReward`), which a class overrides like its paces. A squad's are
`group_identity.SQUAD_BATTERY` and `CASUALTY_COST`,
`Director.MET_REWARD` and `FAILED_COST`, and `ambush.AMBUSH_REWARD`.

## The team's, for the mode

A team's battery is its mission's performance. That is the mode's to keep
(the AI war, or wartactics): NextSoldier holds no team and no mission, and no
wartactics sits at its level. What the mode needs is the same structure, one
battery per team:

- **Drawn by** objectives lost, the team's casualties, and its squads
  mustering (`order:Mustering()`) or failing their director
  (`Director.Adherence` at 0).
- **Recharged by** objectives taken and held, ambushes sprung on sight, and
  time.
- **Spent, it forces** what a mission can: a more defensive stance, fewer
  squads sent at once, a scenario's `GetAmbientStress` raised so its soldiers
  look the harder, or a regroup of the whole team.

## What is not settled

- **The numbers are first guesses.** An actor sprinting with urgent looks
  spends about 15 a second against a recharge of 8, so it can sprint and
  look hard for about 13 s from full before it must rest. Tune them live.
- **A squad's muster is only `CLOSE` on gather orders.** A mission order's
  own actions (an assault, an ambush, an occupation) ignore the mode, so
  until the mode answers `Mustering()` with a `Muster` order, a spent squad
  on a mission keeps going.
- **Bot players have an actor battery of their own.** `base_nextbot_player`
  gives each life a full one from `BOT.BatteryDefaults` (`GetBattery`,
  `IsExhausted`, `SpendBattery`, `RewardBattery`, as `base_nextbot2` has
  them), and a kept move spends `SprintCost` while it runs. What else of a
  bot player's work should spend it is not settled.
