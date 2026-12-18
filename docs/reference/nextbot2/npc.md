# nextbot2.npc

**Realm:** server (the table exists on clients too, and stays empty there) ·
**Source:** `lua/nextbot2/sh_init.lua`, `lua/nextbot2/npc.lua`

The live NPCs on `base_nextbot2`. An NPC adds itself as it spawns and removes itself as it is
removed. NextBot2 uses the set to find who a noise reaches; use it to visit every NextBot2
entity without scanning `ents.GetAll ()`.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: methods nextbot2 lua/nextbot2/sh_init.lua -->

## The set: `nextbot2.npc`

<!-- reference: entry nextbot2.npc -->

```lua
for _, bot in nextbot2.npc.Iterator () do
	if bot:IsAlive () then print (bot, bot:GetEnemy ()) end
end
```

Bot players are not in it. They are the collection [`nextbot2.player`](player.md): list them
with [`player.GetNextBots ()`](player.md#playergetnextbots-bincluderegularnextbots), or walk
them with [`nextbot2.player.Iterator ()`](player.md#nextbot2playeriterator).

`nextbot2.npc.ACTIVE_TARGET` is `32`: how many agents active at once NextBot2 is built and
measured for. It is a reference figure for budgets, and nothing is refused past it.

<!-- reference: class nextbot2.npc lua/nextbot2/npc.lua -->

### Adding and removing

`base_nextbot2` calls `Add` and `Remove` as an NPC spawns and as it is removed. Do not set keys
yourself: a key set by hand is not seen by the iterator until an entity is made or removed. An
NPC whose spawn was refused (no binary module, a component refused) is never added.

<!-- reference: rest nextbot2.npc -->

### `nextbot2.npc.Iterator ()`

<!-- reference: entry nextbot2.npc.Iterator -->

The live NPCs are walked as GMod's `player.Iterator` and `ents.Iterator` walk theirs:
`for i, value in nextbot2.npc.Iterator () do`. The iterator returns `ipairs` over an array
that is kept until its set changes, so a loop builds no table. Because `nextbot2.npc` is a weak
set, which can lose an entry without notice, the kept array is also dropped on the hooks
`OnEntityCreated` and `EntityRemoved`, and the second takes a removed entity out of the set,
so the iterator never hands out a removed entity. Do not change the array the iterator returns,
and do not add or remove NPCs inside a loop over it.

## Both collections

<!-- reference: methods nextbot2 lua/nextbot2/npc.lua -->

### `nextbot2.Iterator ()`

<!-- reference: entry nextbot2.Iterator -->

Its NPCs are those `nextbot2.npc.Iterator ()` walks, and its bot players those
[`nextbot2.player.Iterator ()`](player.md#nextbot2playeriterator) walks.

```lua
for _, bot in nextbot2.Iterator () do
	if bot:IsPlayer () then print ("player", bot:Nick ()) else print ("npc", bot) end
end
```
