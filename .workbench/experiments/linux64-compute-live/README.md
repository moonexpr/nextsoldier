# linux64-compute-live

**Question:** On a live linux64 server, is GMod's path cost slot put back when the module closes, does `engine.ComputePath` price every kind of spec as `Path:Compute` with the native cost does, and is it faster?

## Run

    .workbench/experiments/linux64-compute-live/run.sh SERVER [SECONDS]

`SERVER` is a linux64 dedicated server (the x86-64 branch of app 4020). It builds both modules,
installs them with `ns_compute.lua`, runs `gm_construct` through one level change, and leaves
`results/compute.txt` (what the addon said) and `results/slot.txt` (`slot.py`: whose code the
slot pointed at, each time it changed). The slot's address is build 27328237's.

## Status: answered (2026-12-13, build 27328237, gm_construct, 2271 areas)

**The slot is put back.** Over three runs it read GMod's operator (`server.so+0x10dac50`) before
the module loaded, ours while it was open, GMod's again for four to five seconds across the level
change, then ours at the module's next address. GMod unloads the module at a level change and
loads it elsewhere (once of three runs at the same address), so a slot left ours would point
at unmapped code. After the change ComputePath bound again and searched as before.

**Every spec run agrees** with `Path:Compute` asking the native cost of the same spec (found,
length, segments): the base rule, a link budget, a closed area, a factored area, a laid sprint
link the bot refuses and one it takes (its `sprintJump` asked), a clearance refusing an area,
and a ladder link (one ladder on the map, climbed in one segment). No panics.

**It is about four times faster** than `Path:Compute` asking the native cost through Lua, and
level with GMod's own default cost:

| ms a search | ComputePath | Path:Compute, native cost | Path:Compute, Lua cost | Path:Compute, no generator |
|---|---|---|---|---|
| goal in reach (37 segments), 200 searches | 0.226 | 0.920 | 1.058 | 0.246 |
| goal out of reach (the whole mesh), 50 searches | 0.701 | 2.883 | 3.333 | 0.751 |

**`passBeside` bites, on the win64 build.** gm_construct has no rise past the jump toward either
goal, so it agreed there but changed no route. On a win64 dev server (ctf_2fort, 896 areas, a
bot player, the addon at b4efaaf) a search to each of the 18 areas above a link rising past the
jump, with and without `passBeside` 40 on those areas: 17 routes changed (one goal out of reach
without it was found with it), and ComputePath agreed with `Path:Compute` asking the native cost
on all 18, both ways. The pricing (`price`, `rise_extra`) is the same code in both builds; the
linux64 build itself has not run it on a map where it bites.

**Not answered:** the slot at the server's exit was not read (the process is gone). One map,
one build, one bot, an idle server for the linux64 runs.
