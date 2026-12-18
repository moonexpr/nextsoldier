# nextbot2.npc

**Realm:** server (the table exists on clients too, and stays empty there) ·
**Source:** `lua/nextbot2/sh_init.lua`, `lua/nextbot2/npc.lua`

The live NPCs on `base_nextbot2`: a set, keyed by entity, with weak keys. An NPC adds itself
as it spawns and removes itself as it is removed. NextBot2 uses it to find who a noise
reaches; use it to visit every NextBot2 entity without scanning `ents.GetAll ()`.

```lua
for _, bot in nextbot2.npc.Iterator () do
	if bot:IsAlive () then print (bot, bot:GetEnemy ()) end
end
```

Bot players are not in it. They are the collection [`nextbot2.player`](player.md): list them
with [`player.GetNextBots ()`](player.md#playergetnextbots-bincluderegularnextbots), or walk
them with [`nextbot2.player.Iterator ()`](player.md#nextbot2playeriterator).

## Iterators

**Source:** `lua/nextbot2/npc.lua`

The live NPCs, walked as GMod's `player.Iterator` and `ents.Iterator` walk theirs:
`for i, value in nextbot2.npc.Iterator () do`. Each iterator returns `ipairs` over an array
that is kept until its set changes, so a loop builds no table. Because `nextbot2.npc` is a weak
set, which can lose an entry without notice, the kept arrays are also dropped on the hooks
`OnEntityCreated` and `EntityRemoved`, and the second takes a removed entity out of the set,
so an iterator never hands out a removed entity. Every iterator is the server's alone. Do
not change an array an iterator returns, and do not add or remove NPCs inside a loop over one.

### `nextbot2.npc.Iterator ()`

Walks the live NextBot2 NPCs, the `base_nextbot2` entities in `nextbot2.npc`, in no
particular order. It is read through the table's metatable, so it is not a key among the NPCs.

### `nextbot2.Iterator ()`

Walks the live NextBot2 NPCs first, then the bot players NextBot2 drives, those
[`nextbot2.player.Iterator ()`](player.md#nextbot2playeriterator) walks. A loop that needs
one kind asks `IsPlayer`.

```lua
for _, bot in nextbot2.Iterator () do
	if bot:IsPlayer () then print ("player", bot:Nick ()) else print ("npc", bot) end
end
```

## `nextbot2.npc:Add (bot)` and `nextbot2.npc:Remove (bot)`

Add an NPC to the set and take one out of it, dropping the iterators' kept array.
`base_nextbot2` calls them as an NPC spawns and as it is removed. They are read through the
table's metatable, so they are not keys among the NPCs.

## `nextbot2.npc.ACTIVE_TARGET`

`32`: how many agents active at once NextBot2 is built and measured for. It is a reference
figure for budgets, read through the table's metatable so that it is not a key among the
NPCs. Nothing is refused past it.

## Notes

- Do not set keys yourself: `base_nextbot2` keeps the set through `Add` and `Remove`, which
  the iterators rely on to see a change.
- An NPC whose spawn was refused (no binary module, a component refused) is not added.
