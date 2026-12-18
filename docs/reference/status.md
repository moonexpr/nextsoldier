# Status

This page says what has been checked on a running server, and lists the pages. The tests and
`.workbench/bin/reference_check.py` hold the rest; the lists below are made as the site is built,
from what `reference_check.py --report` counts of each page.

## Checked live

- **Bot players need the binary module.** None is made without it
  ([`nextbot2.player.Refused`](nextbot2/player.md#nextbot2playerrefused)).
- **One map on linux64.** On a linux64 server, a bot player's components have answered the
  engine from Lua and its keys have been pressed. Bot players have walked the engine's paths on two maps:
  an 8v8 war on `ctf_2fort`, and the scripted moves of `gm_construct` (ladders, hops, vaults and
  sprint jumps). The offsets the binding reads were taken from one build of the server
  (27328237), and the smoke run has used that build alone.
- **Windows.** An adopted root has run on srcds under Wine.
- **Not yet checked live.** A page says so in a note where a part is held by the tests alone:
  [`nav_notes.Set`](nextbot2/nav-notes.md) and
  [`ENT:GetPricedAnnotations`](nextbot2/base-nextbot2.md) under parts.

## Pages

<!-- reference: pages -->

## Complete examples

Each guide is built round an example addon in the repository's `examples/` folder and quotes its
files. The check fails when a quoted listing no longer matches its file.

<!-- reference: guides -->
