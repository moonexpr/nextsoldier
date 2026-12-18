# luals-examples

**Question:** Does lua-language-server, given the meta the reference tool writes, check the pages' examples well enough to join CI, and at what cost?

Status: answered (2026-12-17, at the commit that adds this folder): not yet. LuaLS is cheap and
its checks against the meta are sound, so the cost is no obstacle. It stays out of CI because two
kinds of false finding would fail the job on correct code: GMod's own globals, which no
definitions library here declares, and the modules the meta does not hold yet, which are every
section the batches of phase 4 have not contracted. Section "When it joins" says what removes
each.

## How LuaLS was had

The GitHub release (`LuaLS/lua-language-server`, `linux-x64.tar.gz`) could not be downloaded in
this session: the egress proxy refuses `github.com` (403). It was taken from nixpkgs' binary cache
instead, version 3.19.4, in 19.6 seconds:

    nix --extra-experimental-features 'nix-command flakes' build --no-link --print-out-paths nixpkgs#lua-language-server

A GitHub Actions runner can download the release tarball directly, which is the usual way to
install it in a workflow.

## How to run

    python3 .workbench/experiments/luals-examples/probe.py --luals PATH/TO/lua-language-server

`--luals` may be left out where `lua-language-server` is on the path or `$LUALS` names it. The
probe writes the meta with `reference_tool.py --meta` into `results/meta/open/`, and a second copy
whose module tables are each declared a `---@class` of their own name into `results/meta/classed/`.
The meta is a library outside the workspace, so LuaLS does not diagnose it. The workspace
(`results/ws/`) holds the 14 fenced `lua` blocks of the four pilot pages (`nextbot2/world.md`,
`behavior.md`, `host.md` and `nextsoldier/engine.md`), one file each, a copy of `examples/` (11
files) and `seeded.lua`, nine lines each holding one known fault. The probe checks the workspace
under three configurations at `--checklevel=Information` and writes `results/summary.txt`, with a
`diagnostics-<configuration>.txt` file for each configuration.

| Configuration | Meta | Diagnostics | Seeded faults caught | Time |
|---|---|---|---|---|
| `bare`, LuaLS as it comes | open | 252: 237 `undefined-global`, 8 others outside `seeded`, 7 in `seeded` | 7 of 9 | 0.4 s |
| `quiet`, `undefined-global` and `lowercase-global` disabled | open | 15: 8 outside `seeded`, 7 in `seeded` | 7 of 9 | 0.4 s |
| `quiet-classed` | classed | 25: 16 outside `seeded`, 9 in `seeded` | 9 of 9 | 0.4 s |

## Findings

1. **The checks against the meta are sound.** Every check LuaLS can make from a contract fired on
   its seeded fault: too many arguments (`redundant-parameter`), too few (`missing-parameter`), a
   string where a number is typed (`param-type-mismatch`, on a module function and on a method of
   a returned class, `Battery:Level`), an unknown method of a returned class (`undefined-field` on
   `Responder:Ask`), and a string assigned to a local holding a number (`cast-local-type`). Under
   `quiet`, the 14 pilot blocks drew one finding, the gap of finding 5.
2. **An open module table hides misspelt names.** The tool writes each module as a plain table
   (`nextbot2.world.doors = {}`), and LuaLS reports no unknown field on such a table. So
   `nextbot2.world.doors.IsFlor` and `nextbot2.locomotion.move.Mover` pass. With each module table
   declared a `---@class`, both are caught (9 of 9).
3. **A classed meta also refuses every module that is not contracted yet.** Under `quiet-classed`,
   `nextbot2.locomotion` (`world.md`'s fifth block), `nextbot2.engine` (`engine.md`'s first) and
   `nextbot2.player` (six lines of `examples/nextbot2_troublebot`) are unknown fields. Each such
   finding is true of the meta and false of the code, and the count falls only as the batches of
   phase 4 contract their sections.
4. **GMod's globals drown everything else.** 237 of the 252 findings in `bare` are
   `undefined-global`, all of them GMod's names: `ENT` (78), `BOT` (23), `CurTime` (17), `IsValid`
   (14), `Action` (12), `net`, `hook`, `navmesh` and others. GMod's extensions of Lua's own
   libraries survive even with that diagnostic off: `math.Rand` (three findings) and `table.Count`
   (two) are `undefined-field`, and `ENT:GetInitialAction`, defined by two entities, is a
   `duplicate-set-field`, because LuaLS sees every entity's `ENT` as one global table.
5. **The meta has one gap of its own.** A port is declared as a class of its methods alone, so
   `nextbot2.host.NEXTBOT:Methods ()` (`host.md`'s first block) is an unknown field: the methods
   every `core.port` interface has (`Methods`, `Check`, `Facade`, `Name`) are foundation's, and
   nothing declares them.
6. **The meta's types name GMod's classes, which nothing declares.** `Entity`, `Vector` and
   `CNavArea` are undefined types to LuaLS (13 `undefined-doc-name` findings in the meta when it is
   checked as workspace code), so a parameter typed with one accepts any value.
7. **The cost is small.** One check of the 26 files takes 0.4 seconds, cold. Installing LuaLS took
   19.6 seconds from nixpkgs; the release tarball is the alternative in a workflow.

## When it joins

LuaLS joins the reference workflow, after the strict build and over the pages' blocks and
`examples/`, once each false finding above has a cause removed:

- GMod's globals and classes are declared, by a definitions library vendored or downloaded in the
  workflow (a generated GMod API annotation set), or by a short meta of the names the examples use.
- The module tables are classed in the meta (finding 2). That is sound only once every section the
  examples reach is contracted, which is the end of phase 4 (D-14), or C-04 for the whole tree.
- A port's class derives from a class declaring `core.port`'s methods (finding 5).

Until then, an author can use the meta in an editor (`site/meta/` of the built site, or
`reference_tool.py --meta DIR`), where a finding is advice and fails nothing.

Delete this folder once LuaLS has joined the workflow and nothing reads it.
