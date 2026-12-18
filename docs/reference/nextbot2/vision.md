# nextbot2.vision

**Realm:** server · **Source:** `lua/nextbot2/vision.lua`

What an actor perceives, named after NextBot's `IVision`: its vision, the bodies it looks at, and
gunfire heard.

The contract of each export (its description, parameters and returns) is written in the source
beside the code, and the site fills it in under each section. On GitHub, where nothing is
filled in, the page shows only the overview and the examples.

## nextbot2.vision

An actor's vision component, made by the binary module, and the world it looks at. The vision
looks, remembers, ranks and reports, and never calls into Lua: an actor's class sets it up and
reads what changed from its events. [`base_nextbot2`](base-nextbot2.md#vision-and-enemies)
wraps it in the entity's own methods, which is where most code should reach it. The methods of
the handle `Vision` returns are the binary's, and no page lists them yet.

The bodies a vision may look at are kept by this module as they come and go: every player,
and every NPC, NextBot or body its mode marks `Combatant` whose `FL_NOTARGET` flag is unset.
Each body is judged once, the tick after it is created, and a flag set or cleared later does not
change it. Nothing needs to register them.

An actor also hears gunfire, as TF2's bot players do: one that hears a shot within earshot turns to look,
and its vision does the rest.

<!-- reference: module nextbot2.vision lua/nextbot2/vision.lua -->

A gamemode that tells its actors of a shot asks each listener where it looks:

```lua
local Vision = nextbot2.vision

local listener = { team = 2, pos = { x = 0, y = 0, z = 0 } }
local shot = { team = 3, pos = { x = 500, y = 0, z = 0 }, dir = { x = -1, y = 0, z = 0 } }
local look = Vision.HeardLookAt (listener, shot) -- the shooter, at { x = 500, y = 0, z = 0 }
```

<!-- reference: rest nextbot2.vision -->
