# linux64-addon-live

**Question:** Do the addons themselves (foundation's and NextSoldier's Lua on their linux64 binaries) run on a live linux64 server: do bots on `base_nextbot2` plan, walk, climb and fly there?

## Run

    .workbench/experiments/linux64-addon-live/run.sh SERVER FOUNDATION [SECONDS]

`SERVER` is a linux64 dedicated server (the x86-64 branch of app 4020), `FOUNDATION` a checkout
of moonexpr/foundation. It builds the three binaries, links both addons into the server, installs
`ns_addon.lua`, runs `gm_construct` in sandbox until the addon says done, and leaves
`results/addon.txt` (what the addon said) and `results/console_errors.txt`.

## Status: answered (2026-12-13, build 27328237, gm_construct, sandbox, one run)

**They run.** foundation's modules were its native twins, `nextbot2.engine` and
`nextsoldier.engine` bound with nothing refused, ComputePath and the direct path cost among them.

| `npc_pathfollower` | straight line | outcome | seconds | paths planned | recoveries, failures, nudges |
|---|---|---|---|---|---|
| across the map (35 ground links, one drop) | 8062 | arrived | 39.1 | 14 | 0 |
| near | 922 | arrived | 4.5 | 2 | 0 |
| up the map's ladder | 211 | arrived | 1.8 | 1 | 0 |

Every one of the bots' own 20 searches went to `engine.ComputePath` and found its goal. A
`nextbot_cscanner` flew 5924 units in 100 seconds and was in the world at the end. No Lua
error, no panic caught, nothing in the console.

**Not answered:** a gamemode over the addons (Wetsands, its host, the tactics engine), a bot
player, a soldier in a fight, clients. One map, one run, and the scanner only watched for
moving, not for what it did.
