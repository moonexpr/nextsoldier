# A first NPC on base_nextbot2

This page builds a small NPC that wanders: it picks a point nearby, walks there, and picks
another. It shows the three things every NextBot2 entity has: a **profile**, an **action**,
and the **movement tools**.

!!! note "Needs the binary module"
    `base_nextbot2` needs `gmsv_nextbot2` on the server. Without it the entity prints why
    and removes itself. See [How they load](loading.md#the-binary-modules).

## The files

A NextBot2 entity is a folder entity, like any scripted entity:

```
lua/entities/npc_wanderer/
    shared.lua
    init.lua
    cl_init.lua
```

### shared.lua

```lua
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Wanderer"
ENT.Spawnable = true

-- The profile: only the values this class changes. The rest are base_nextbot2's.
ENT.BodyDefaults = { Model = "models/player/kleiner.mdl" }
ENT.LocomotionDefaults = { WalkSpeed = 75 }
```

The profile tables (`NextBotDefaults`, `LocomotionDefaults`, `BodyDefaults`,
`BatteryDefaults`) read through to the base class's, so `RunSpeed`, `ClimbLedges` and the
rest keep their defaults. All of them are listed under
[base_nextbot2](../nextbot2/base-nextbot2.md#the-profile).

### cl_init.lua

```lua
include ("shared.lua")
```

### init.lua

```lua
AddCSLuaFile ("shared.lua")
AddCSLuaFile ("cl_init.lua")
include ("shared.lua")

-- How far away the next point is picked, in units.
local WANDER_RADIUS = 512

-- One behaviour: a class of hooks, registered under a name of its own.
local Wander = Action ("WandererWander", "Action")

function Wander:OnStart (me)
	self.move = nil
	return self:Continue ()
end

function Wander:Update (me, interval)
	if not self.move then
		local offset = Vector (math.Rand (-WANDER_RADIUS, WANDER_RADIUS), math.Rand (-WANDER_RADIUS, WANDER_RADIUS), 0)
		-- Asked once: its locomotion keeps the move, planning, repathing and walking it.
		self.move = me:FollowPath (me:GetPos () + offset)
	end
	return self:Continue ()
end

-- However the move ends, arrived or with no way there, the next update picks another goal.
function Wander:OnMoveToSuccess (me, move)
	if move == self.move then self.move = nil end
	return self:TryContinue ()
end
Wander.OnMoveToFailure = Wander.OnMoveToSuccess

-- The first action the NPC runs, under its root.
function ENT:GetInitialAction () return Wander:New () end
```

Spawn it from the spawn menu, or with `ents.Create ("npc_wanderer")` followed by `Spawn ()`.
The map needs a nav mesh.

## What happened

**The action.** [`Action (name, "Action")`](../nextbot2/action.md#action-name-derived) registers a class of action under `name` and returns
it. The engine calls its hooks with the action as `self` and the NPC as `me`. `OnStart` and
`Update` must return a result: `self:Continue ()` to keep running, or one of the others
(`ChangeTo`, `SuspendFor`, `Done`) to hand over. Action names are global to the server, so
prefix them with your entity's name. [nextbot2.behavior.action](../nextbot2/action.md)
covers every hook and result.

**The root.** You did not write the top of the behaviour. `base_nextbot2` puts a root action
named `"NextBot2"` there, which sets the NPC's pace each update and contains whatever
`ENT:GetInitialAction ()` returns. To do more at the root, register an action deriving from
`"NextBot2"` and name it in `ENT.Behavior`
([base_nextbot2](../nextbot2/base-nextbot2.md#behaviour)).

**Movement.** There is no `MoveToPos`. Ask one of the three intents once, and the NPC's
locomotion keeps the move, walking it every tick:

| Intent | For |
|---|---|
| `me:FollowPath (goal[, how])` | a goal that stays put, or nearly: a point, or an entity where it stands |
| `me:ChasePath (target[, how])` | a moving entity |
| `me:PrecisePath (goal[, how])` | a spot to stand on exactly |

Each returns the move. The action hears how it ended through `OnMoveToSuccess (me, move)` or
`OnMoveToFailure (me, move, reason)`. Asked again for the same goal, an intent answers the move
already under way, so asking on every update is fine. `me:StopMoving ()` ends the move. A bot player answers
the same intents ([the core contract](../nextbot2/contract.md)).

## Reacting to something

An action hears events by defining a hook of the event's name. The engine sends Lua actions
`OnInjured` and `OnStuck` itself. Here the wanderer flees for three seconds when hurt:

```lua
local Flee = Action ("WandererFlee", "Action")

function Flee:OnStart (me)
	self.calmAt = CurTime () + 3
	self.from = me:GetPos ()
	return self:Continue ()
end

function Flee:Update (me, interval)
	if CurTime () >= self.calmAt then return self:Done ("Calm again") end
	local away = (me:GetPos () - self.from):GetNormalized ()
	me:FollowPath (me:GetPos () + away * 256)
	return self:Continue ()
end

-- Calm again, its flight is let go: the wander it resumes asks its own move.
function Flee:OnEnd (me)
	me:StopMoving ()
end

-- An event's hook answers a Try result. SuspendFor keeps Wander underneath, to resume later.
function Wander:OnInjured (me)
	return self:TrySuspendFor (Flee:New (), Action.RESULT_IMPORTANT, "Hurt")
end
```

The NPC's own `ENT:OnInjured (dmg)` (a `NEXTBOT` hook) still fires too, with the damage info,
before the damage is taken.

## Changing how fast it goes

Each update, the root asks the class how fast it wants to go. The default is its walk:

```lua
function ENT:GetDesiredSpeed ()
	local profile = self.LocomotionDefaults
	return self:HasEnemy () and profile.RunSpeed or profile.WalkSpeed
end
```

A speed above `WalkSpeed` is a sprint, which draws on the NPC's
[battery](../nextbot2/behavior.md#nextbot2behaviorbattery) (when the battery is enabled);
an exhausted NPC is held to its walk.

## Next

- [Creating an NPC: a haunted doll](../guides/haunted-doll.md): a complete worked example.
- [base_nextbot2](../nextbot2/base-nextbot2.md): the whole entity.
- [nextbot2.behavior.action](../nextbot2/action.md): writing actions.
