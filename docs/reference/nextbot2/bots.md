# nextbot2.bots

**Realm:** server (the table exists on clients too, and stays empty there) ·
**Source:** `lua/nextbot2/sh_init.lua`

The live bots on `base_nextbot2`: a set, keyed by entity, with weak keys. A bot adds itself
as it spawns and removes itself as it is removed. NextBot2 uses it to find who a noise
reaches; use it to visit every NextBot2 entity without scanning `ents.GetAll ()`.

```lua
for _, bot in nextbot2.NPCIterator () do
	if bot:IsAlive () then print (bot, bot:GetEnemy ()) end
end
```

Bot players are not in it: list those with
[`player.GetNextBots ()`](player.md#playergetnextbots-bincluderegularnextbots), or walk them
with [`nextbot2.BotIterator ()`](#nextbot2botiterator).

## Iterators

**Source:** `lua/nextbot2/iterators.lua`

The live bots, walked as GMod's `player.Iterator` and `ents.Iterator` walk theirs:
`for i, value in nextbot2.NPCIterator () do`. Each iterator returns `ipairs` over an array
that is kept until its set changes, so a loop builds no table. Because `nextbot2.bots` is a weak
set, which can lose an entry without notice, the kept arrays are also dropped on the hooks
`OnEntityCreated` and `EntityRemoved`, and the second takes a removed entity out of the set,
so an iterator never hands out a removed entity. Every iterator is the server's alone. Do
not change an array an iterator returns, and do not add or remove bots inside a loop over one.

### `nextbot2.NPCIterator ()`

Walks the live NextBot2 NPCs, the `base_nextbot2` entities in `nextbot2.bots`, in no
particular order.

### `nextbot2.BotIterator ()`

Walks the bot players NextBot2 drives, the players `player.GetNextBots ()` lists, in no
particular order. Its array is [`nextbot2.player.Driven ()`](player.md#nextbot2playerdriven).

### `nextbot2.Iterator ()`

Walks the live NextBot2 NPCs first, then the bot players NextBot2 drives. A loop that needs
one kind asks `IsPlayer`.

```lua
for _, bot in nextbot2.Iterator () do
	if bot:IsPlayer () then print ("player", bot:Nick ()) else print ("npc", bot) end
end
```

## `nextbot2.bots:Add (bot)` and `nextbot2.bots:Remove (bot)`

Add a bot to the set and take one out of it, dropping the iterators' kept array.
`base_nextbot2` calls them as a bot spawns and as it is removed. They are read through the
table's metatable, so they are not keys among the bots.

## `nextbot2.bots.ACTIVE_TARGET`

`32`: how many bots active at once NextBot2 is built and measured for. It is a reference
figure for budgets, read through the table's metatable so that it is not a key among the
bots. Nothing is refused past it.

## Notes

- Do not set keys yourself: `base_nextbot2` keeps the set through `Add` and `Remove`, which
  the iterators rely on to see a change.
- A bot whose spawn was refused (no binary module, a component refused) is not added.
