# nextsoldier.squad

**Realm:** server, but for `overlay`, which is shared · **Source:** `lua/nextsoldier/squad/`

The squad above a soldier's legs. A squad has an **order** (a mission: assault a room,
ambush, occupy, fortify, snipe), a **radio** its leader speaks on, a **director** its
leader answers to, and a chain of command when the leader falls. Each kind of order
registers the legs action its members run.

The orders themselves are made by the gamemode hosting the squad and given to its members.
An order is shared by every member of its squad, as the legs' own orders are
([nextsoldier.behavior](behavior.md#the-order)), and each kind of mission below makes its own on
that class.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextsoldier.squad.orders

The seam between the legs and the squad. The legs know three orders of their own (muster,
fall back, assault). A kind the squad adds registers its legs action here, along with its
mission's rules: whether its squad awaits its leader's word, and whether its mission is under
way. The legs look a kind up here when it is none of their own.

<!-- reference: module nextsoldier.squad.orders lua/nextsoldier/squad/orders.lua -->

A new kind makes its class of order, registers its legs action and its rules, and makes its
orders on that class:

```lua
local Orders = nextsoldier.squad.orders

local Watch = Orders.Kind ()
local LegsWatch = nextbot2.behavior.action.Extend ("LegsWatch", "Legs")

Orders.Register ({ kind = "Watch", action = LegsWatch, underway = function (order) return not order.routed end })
local order = Orders.New (Watch, { kind = "Watch", point = { x = 0, y = 0, z = 0 } })
```

<!-- reference: rest nextsoldier.squad.orders -->

## nextsoldier.squad.comms.radio

A squad's radio. Its leader holds the channel: it speaks to its director, to the whole
squad or to one member. A member speaks only to its leader, and the director only to the
leader. Each order has a channel of its own, which keeps every call said on it.

<!-- reference: module nextsoldier.squad.comms.radio lua/nextsoldier/squad/comms/radio.lua -->

The leader calls its squad to stack up, and the channel keeps the call:

```lua
local Radio = nextsoldier.squad.comms.radio

Radio.Say (order, order.leader, Radio.SQUAD, "STACK_UP")
for _, entry in ipairs (Radio.Calls (order)) do
	print (entry.call, entry.text) -- STACK_UP  Stack up, prepare to move.
end
```

<!-- reference: rest nextsoldier.squad.comms.radio -->

## nextsoldier.squad.interactions.director

A squad's director: who its leader answers to, given by the gamemode. Before the squad
leaves a place it holds, its leader asks for clearance and waits for one of four answers.
`VACATE` clears it to go. `DEFEND` holds it where it is, with a plan, and `ATTACK` sends it
to assault the next room, with a target. `STANDBY` stands it down where it is. `DEFEND` and
`ATTACK` are new orders the gamemode then gives the squad, and the leader only acknowledges
them.

The squad is held to its director's word. Its adherence falls while a directive stands unmet, to
nothing after `ADHERENCE_GRACE`. Its battery gains as a directive is met, and loses once as one is
failed wholly.

<!-- reference: module nextsoldier.squad.interactions.director lua/nextsoldier/squad/interactions/director.lua -->

A gamemode gives an order its director, which answers each request it hears:

```lua
local Director = nextsoldier.squad.interactions.director

Director.Set (
	order,
	{
		Request = function (self, order, request)
			Director.Answer (order, "DEFEND", { plan = "PATROL" })
		end
	}
)
```

The tactics engine's `wartactics.bridge.Overwatch` is such a director, which answers by its own
policy.

<!-- reference: rest nextsoldier.squad.interactions.director -->

### The director port's methods

<!-- reference: port nextsoldier.squad.interactions.director.PORT lua/nextsoldier/squad/interactions/director.lua -->

Each is called as a method of the director.

<!-- reference: rest nextsoldier.squad.interactions.director.PORT -->

## nextsoldier.squad.interactions.command

The chain of command. When a squad's leader is killed while its mission is under way, the
first member to hear of it abandons the mission, takes the lead and calls the fall back. A
fortification has no mission under way in this sense, so nobody abandons it.

<!-- reference: module nextsoldier.squad.interactions.command lua/nextsoldier/squad/interactions/command.lua -->

The gamemode tells the chain of command of a casualty before the order forgets its leader, and
each member asks at its update whether it is the one to take over:

```lua
local Command = nextsoldier.squad.interactions.command

Command.Casualty (order, member, at)
order:Casualty (member)

local call = Command.Abandon (order, me)
if call then me:LegsSay (call.text, call) end
```

<!-- reference: rest nextsoldier.squad.interactions.command -->

## nextsoldier.squad.behaviors.member

A squad member's main tree: what it fights, apart from its legs. On a mission its leader
has yet to start, it listens: it holds its fire so that none gives the squad away. The
member reads its order through its legs, `me:LegsOrder ()`.

<!-- reference: module nextsoldier.squad.behaviors.member lua/nextsoldier/squad/behaviors/member.lua -->

The root contains the listening or the fighting action, as the member's order says:

```lua
local Member = nextsoldier.squad.behaviors.member

local first = Member.SquadMember:New ():InitialContainedAction (me)
print (first.name) -- SquadMemberListen on an ambush not yet sprung, SquadMemberCombat on a muster
```

<!-- reference: rest nextsoldier.squad.behaviors.member -->

## nextsoldier.squad.behaviors.legs

What the squad's own legs actions share: a call said over the radio and aloud, the orders
heard as the legs' own actions hear them, and where on a room's floor the members are placed.
A mission's `Places` builds on the last four.

<!-- reference: module nextsoldier.squad.behaviors.legs lua/nextsoldier/squad/behaviors/legs.lua -->

A mission's legs action hears its orders first each update, and goes on only where they let it:

```lua
local Legs = nextsoldier.squad.behaviors.legs

function LegsWatch:Update (me)
	local result = Legs.OnOrders (self, me)
	if result.type ~= nextbot2.behavior.action.CONTINUE then return result end
	return Legs.Evacuating (self) or self:Continue ()
end
```

<!-- reference: rest nextsoldier.squad.behaviors.legs -->

## nextsoldier.squad.behaviors.assault

The legs' own assault as a squad mission: it awaits its leader's signal and is under way
until the room is called clear or the squad falls back. The module registers the kind and
exports nothing, and its legs action is the legs' own `LegsAssault`.

<!-- reference: module nextsoldier.squad.behaviors.assault lua/nextsoldier/squad/behaviors/assault.lua -->

Once the module has loaded, an assault's order answers the squad's rules:

```lua
local Orders = nextsoldier.squad.orders

local order = nextsoldier.behavior.group_identity.Assault (room)
print (Orders.Awaiting (order)) -- true, until its leader signals
```

<!-- reference: rest nextsoldier.squad.behaviors.assault -->

## nextsoldier.squad.behaviors.ambush

A squad lies in wait inside a room, beside the entrance most of the enemy comes in by,
where one walking up does not see. Its leader springs it once one of them sees an enemy near
the entrance or is hurt. Until then the mission awaits its leader's word, and its members
hold their fire.

<!-- reference: module nextsoldier.squad.behaviors.ambush lua/nextsoldier/squad/behaviors/ambush.lua -->

A gamemode makes the order on a room it knows the enemy's flow through, and places its
members:

```lua
local Ambush = nextsoldier.squad.behaviors.ambush

local order = Ambush.Ambush (room)
local places = order:Places (members, 64)
```

<!-- reference: rest nextsoldier.squad.behaviors.ambush -->

### The ambush's order

<!-- reference: class nextsoldier.squad.behaviors.ambush.Ambush lua/nextsoldier/squad/behaviors/ambush.lua -->

An ambush's order has the legs' order's methods, and these of its own.

<!-- reference: rest nextsoldier.squad.behaviors.ambush.Ambush -->

## nextsoldier.squad.behaviors.occupy

A squad holds a room: guards walk a loop outside it, and the rest hold inside. The leader asks
each guard for a status report at intervals. A guard that stays silent is missing, and the
squad stacks up by the exit nearest where it was last heard from. Before it leaves the room,
the leader asks its director for clearance and does as it answers. Stacked up, the mission
awaits its leader's word.

<!-- reference: module nextsoldier.squad.behaviors.occupy lua/nextsoldier/squad/behaviors/occupy.lua -->

An occupation's places need the map's word on the ground outside the room, for the loop:

```lua
local Occupy = nextsoldier.squad.behaviors.occupy

local order = Occupy.Occupy (room)
local places = order:Places (members, 64, admit, admitAt)
```

<!-- reference: rest nextsoldier.squad.behaviors.occupy -->

### The occupation's order

<!-- reference: class nextsoldier.squad.behaviors.occupy.Occupy lua/nextsoldier/squad/behaviors/occupy.lua -->

An occupation's order has the legs' order's methods, and these of its own. Its legs action keeps
the guards' reports and the alarm on it.

<!-- reference: rest nextsoldier.squad.behaviors.occupy.Occupy -->

## nextsoldier.squad.behaviors.fortify

A squad sets up works in a room in TF2's engineer's order (a teleporter entrance, sentries,
a dispenser, a teleporter exit), its support members building and the rest mustered round
them. Its members fight as any soldier does, since the mission never awaits its leader.

The legs action asks more of the soldier than the soldier port does, and the gamemode hosting
the soldier answers them. `LegsBuilds (kind)` answers whether the member can build a kind of
work. `LegsBuild (kind, at, facing)` sets one down and answers what stands, or nil where the map
refused it. `LegsStands (handle)` answers whether it still stands, and `LegsOwns (handle)` whether
it is the member's own. `LegsTend ()` answers where the team's building that needs the member most
stands, or nil, and `LegsWrench ()` answers whether it is within the member's wrench's reach,
swinging the wrench where it is.

<!-- reference: module nextsoldier.squad.behaviors.fortify lua/nextsoldier/squad/behaviors/fortify.lua -->

The works are laid out as the members are placed, and read back from the order:

```lua
local Fortify = nextsoldier.squad.behaviors.fortify

local order = Fortify.Fortify (room, home)
local places = order:Places (members, 64, admit, admitAt)
for _, work in ipairs (order:WorksOf (Fortify.SENTRY)) do
	print (work.id, work.at, order:Built (work.id))
end
```

<!-- reference: rest nextsoldier.squad.behaviors.fortify -->

### The fortification's order

<!-- reference: class nextsoldier.squad.behaviors.fortify.Fortify lua/nextsoldier/squad/behaviors/fortify.lua -->

A fortification's order has the legs' order's methods, and these of its own.

<!-- reference: rest nextsoldier.squad.behaviors.fortify.Fortify -->

## nextsoldier.squad.behaviors.snipe

A sniper's mission, a squad order of one. Its legs action draws which mission it is on by
the order's odds: *dominate* (holds over an open zone), *roam* (walks between the zone's
spots) or *objective* (holds over the scenario's objective).

<!-- reference: module nextsoldier.squad.behaviors.snipe lua/nextsoldier/squad/behaviors/snipe.lua -->

Wetsands makes a sniper's order as it enlists the sniper, and offers it its missions again as
the field changes:

```lua
local Snipe = nextsoldier.squad.behaviors.snipe

local order = Snipe.Snipe ({ point = { x = 0, y = 0, z = 0 }, claims = world.lease.New () })
order:Offer ({ dominate = { spots = spots } }, { dominate = 2, roam = 1 })
```

<!-- reference: rest nextsoldier.squad.behaviors.snipe -->

### The sniper's order

<!-- reference: class nextsoldier.squad.behaviors.snipe.Snipe lua/nextsoldier/squad/behaviors/snipe.lua -->

A sniper's order has the legs' order's methods, and these of its own. Its main tree reads
`Holding`, `Home` and `Mission` to scope and fire.

<!-- reference: rest nextsoldier.squad.behaviors.snipe.Snipe -->

## nextsoldier.squad.overlay

NextSoldier's layer of the `nb2_debug` overlays (see [nextbot2.debug](../nextbot2/debug.md)). As it
loads, NextSoldier claims the first vacant addon slot, `ADDON1` where nothing came before it. While
a superadmin shows that slot, the server sends them the squads its soldiers make up, and their
client draws a ring at each leader's feet, a line from each member to its leader, the order's
point, and above the leader its order, its legs' mode and its strength. This module decides what
is drawn; both realms load it, and only the server calls `Squads`.

<!-- reference: module nextsoldier.squad.overlay lua/nextsoldier/squad/overlay.lua -->

The server gathers its soldiers' legs and asks which squads they make up:

```lua
local squads = nextsoldier.squad.overlay.Squads ({ { me = me, at = me:LegsAt (), index = ent:EntIndex () } })
for _, squad in ipairs (squads) do
	print (squad.kind, squad.mode, #squad.members)
end
```

<!-- reference: rest nextsoldier.squad.overlay -->
