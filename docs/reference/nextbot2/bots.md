# nextbot2.bots

**Realm:** server (the table exists on clients too, and stays empty there) ·
**Source:** `lua/nextbot2/sh_init.lua`, `lua/nextbot2/iterators.lua`

The live bots on `base_nextbot2`. A bot adds itself as it spawns and removes itself as it is
removed. NextBot2 uses the set to find who a noise reaches; use it to visit every NextBot2
entity without scanning `ents.GetAll ()`.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

<!-- reference: methods nextbot2 lua/nextbot2/sh_init.lua -->

## The set: `nextbot2.bots`

<!-- reference: entry nextbot2.bots -->

```lua
for _, bot in nextbot2.NPCIterator () do
	if bot:IsAlive () then print (bot, bot:GetEnemy ()) end
end
```

Bot players are not in it: list those with
[`player.GetNextBots ()`](player.md#playergetnextbots-bincluderegularnextbots), or walk them
with [`nextbot2.BotIterator ()`](#nextbot2botiterator).

`nextbot2.bots.ACTIVE_TARGET` is `32`: how many bots active at once NextBot2 is built and
measured for. It is a reference figure for budgets, and nothing is refused past it.

<!-- reference: class nextbot2.bots lua/nextbot2/iterators.lua -->

### Adding and removing

`base_nextbot2` calls these as a bot spawns and as it is removed. Do not set keys yourself: a
key set by hand is not seen by the iterators until an entity is made or removed. A bot whose
spawn was refused (no binary module, a component refused) is never added.

<!-- reference: rest nextbot2.bots -->

## Iterators

The live bots, walked as GMod's `player.Iterator` and `ents.Iterator` walk theirs:
`for i, value in nextbot2.NPCIterator () do`. Each iterator returns `ipairs` over an array
that is kept until its set changes, so a loop builds no table. Because `nextbot2.bots` is a weak
set, which can lose an entry without notice, the kept arrays are also dropped on the hooks
`OnEntityCreated` and `EntityRemoved`, and the second takes a removed entity out of the set,
so an iterator never hands out a removed entity. Every iterator is the server's alone. Do
not change an array an iterator returns, and do not add or remove bots inside a loop over one.

<!-- reference: methods nextbot2 lua/nextbot2/iterators.lua -->

### `nextbot2.NPCIterator ()`

<!-- reference: entry nextbot2.NPCIterator -->

### `nextbot2.BotIterator ()`

<!-- reference: entry nextbot2.BotIterator -->

Its array is [`nextbot2.player.Driven ()`](player.md#nextbot2playerdriven).

### `nextbot2.Iterator ()`

<!-- reference: entry nextbot2.Iterator -->

```lua
for _, bot in nextbot2.Iterator () do
	if bot:IsPlayer () then print ("player", bot:Nick ()) else print ("npc", bot) end
end
```
