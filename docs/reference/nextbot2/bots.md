# nextbot2.bots

**Realm:** server (the table exists on clients too, and stays empty there) ·
**Source:** `lua/nextbot2/sh_init.lua`

The live bots on `base_nextbot2`: a set, keyed by entity, with weak keys. A bot adds itself
as it spawns and removes itself as it is removed. NextBot2 uses it to find who a noise
reaches; use it to visit every NextBot2 entity without scanning `ents.GetAll ()`.

```lua
for bot in pairs (nextbot2.bots) do
	if bot:IsAlive () then print (bot, bot:GetEnemy ()) end
end
```

Bot players are not in it: list those with
[`nextbot2.player.All ()`](player.md#nextbot2playerall).

## `nextbot2.bots.ACTIVE_TARGET`

`32`: how many bots active at once NextBot2 is built and measured for. It is a reference
figure for budgets, read through the table's metatable so that it is not a key among the
bots. Nothing is refused past it.

## Notes

- Do not add or remove keys yourself; `base_nextbot2` keeps the set.
- A bot whose spawn was refused (no binary module, a component refused) is not added.
