# a13-bot-class-census

**Question:** Which names does WetSands' `ws_bot_soldier` folder define, and how many callers does
each have across sandcastle, this addon, wartactics and jaycemod's tests, before A-13 lifts its
generic half into `lua/nextbots/player_nextsoldier/`?

Run: `python3 census.py > results/census.txt` (reads the checkouts under `/home/user`).

Status: answered on indev (2026-12-17), before the lift: 97 names in the folder's five files. The
names the lift moved keep their callers (the war reaches the bot through
`nextbot2.player.InputController (ply)` and the port class, both unchanged). Nothing reads this
script; delete the folder once A-13 is merged.
