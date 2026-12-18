# nextsoldier.body

**Realm:** server · **Source:** `lua/nextsoldier/body/`, `lua/includes/modules/responserules*.lua`

What a soldier's body does beyond a plain NPC's: the gestures it plays, the guns it fires,
and what it says. Speech uses *response rules*, the system TF2's characters speak by: a
speaker asked to speak a concept gathers its criteria, every rule is scored by the criteria
it matches, and the best rule's response says one of its lines. The rules are data, in
`scripts/responserules/`.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextsoldier.body.gestures

The gesture an occasion plays (GMod's player-model activities, by name), how fast, and how
long before the same occasion moves the soldier again; and the canned death a critical hit
plays. The module needs nothing of GMod, so its rules run in a test as they run in the game.

<!-- reference: module nextsoldier.body.gestures lua/nextsoldier/body/gestures.lua -->

Each soldier keeps a memory of its own, so one soldier's greeting does not cool down another's:

```lua
local Gestures = nextsoldier.body.gestures

local memory = Gestures.Memory ()
local act, rate = memory:Play (Gestures.GREET, CurTime (), math.random)
if act and Gestures.Still (act) then print ("a taunt, played standing", Gestures.Name (act), rate) end
```

<!-- reference: rest nextsoldier.body.gestures -->

### The memory

<!-- reference: class nextsoldier.body.gestures.Memory lua/nextsoldier/body/gestures.lua -->

<!-- reference: rest nextsoldier.body.gestures.Memory -->

## nextsoldier.body.weapons

A soldier's own guns, fired by the actor's body. A gun's state is its magazine: it fires at
its interval, empties, and reloads for its reload time.

<!-- reference: module nextsoldier.body.weapons lua/nextsoldier/body/weapons.lua -->

`base_nextsoldier`'s [`RangeAttack`](base-nextsoldier.md) fires a gun of `STATS` this way:

```lua
local Weapons = nextsoldier.body.weapons

local magazine = Weapons.Magazine (Weapons.STATS.weapon_smg1)
if magazine:Ready (CurTime ()) then magazine:Fire (CurTime ()) end
print (magazine:Rounds (), Weapons.Stat (Weapons.STATS.weapon_smg1, "damage"))
```

<!-- reference: rest nextsoldier.body.weapons -->

### The magazine

<!-- reference: class nextsoldier.body.weapons.Magazine lua/nextsoldier/body/weapons.lua -->

<!-- reference: rest nextsoldier.body.weapons.Magazine -->

## nextsoldier.body.responserules

The criteria a soldier brings to the response rules, and the concepts it speaks. The rules and
their lines go by the speaker model's affiliation, not its team.

<!-- reference: module nextsoldier.body.responserules lua/nextsoldier/body/responserules.lua -->

```lua
local Rules = nextsoldier.body.responserules

local criteria = Rules.Criteria ({ affiliation = "rebels", name = "male07" }, Rules.OFFENSE, math.random (0, 100), false)
if Rules.Passes (100, 120) then print ("greet with", Rules.CONCEPT_PLAYER_PASSING, criteria.teamrole) end
```

<!-- reference: rest nextsoldier.body.responserules -->

## responserules

**Source:** `lua/includes/modules/responserules.lua`. A global module, loaded with
`require ("responserules")`. The response rule engine itself, with no game in it: the
content comes from script files and what a line does is the caller's.

<!-- reference: module responserules lua/includes/modules/responserules.lua -->

A speaker is a memory and its contexts. Speakers that share a memory share their groups'
repeats:

```lua
require ("responserules")

local system = responserules.System (defs)
local speaker = { memory = responserules.Memory (), contexts = responserules.Contexts () }
local said = system:Speak (speaker, "TLK_NS_ENEMY_SPOTTED", { teamrole = "offense" }, math.random, CurTime ())
if said then print (said.rule, said.response.kind, said.response.value) end
```

<!-- reference: rest responserules -->

### The criterion

<!-- reference: class responserules.Criterion lua/includes/modules/responserules.lua -->

<!-- reference: rest responserules.Criterion -->

### The contexts

<!-- reference: class responserules.Contexts lua/includes/modules/responserules.lua -->

<!-- reference: rest responserules.Contexts -->

### The system

<!-- reference: class responserules.System lua/includes/modules/responserules.lua -->

<!-- reference: rest responserules.System -->

An NPC on `base_nextbot2` speaks through [`ENT:SpeakConcept`](../nextbot2/base-nextbot2.md#speech).

## responserules_script

**Source:** `lua/includes/modules/responserules_script.lua`. Reads TF2's talker script
files into the definitions `responserules.System` takes. It is stricter than Source, which
warns and goes on.

<!-- reference: module responserules_script lua/includes/modules/responserules_script.lua -->

```lua
require ("responserules_script")

local defs = responserules_script.Load ("responserules/response_rules.txt", function (path)
	return file.Read ("scripts/" .. path, "GAME")
end)
local system = responserules.System (defs)
```

<!-- reference: rest responserules_script -->
