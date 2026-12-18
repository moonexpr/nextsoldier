# gmod-nextbot-players

**Question:** In Lua on the server, how is a player made by GMod's own `player.CreateNextBot (name)`
told apart from an engine bot (`player.CreateBot`, or the `bot` console command) and from a bot
player NextBot2 drives (`player.CreateNextBot2`, which `nextbot2.player.Of (ply)` knows)?

Plan decision B16 of `docs/api-authoring-plan.md`, answered on the live linux64 server.

## Run

    [CHECKOUT=DIR] .workbench/experiments/gmod-nextbot-players/run.sh SERVER [SECONDS]

`SERVER` is GMod's linux64 dedicated server (`/home/user/.gmod/linux`). `run.sh` links
`players_smoke.lua` into `.workbench/bin/srcds_smoke/` for the run (and unlinks it after) and
runs it through `run_srcds_smoke_linux.sh` (both modules built with `probe`, this addon and
foundation linked) on gm_construct for SECONDS (default 40; a run takes about 12). `CHECKOUT`
names the checkout built and run, default this one: while the tree is being edited, a clean
`git worktree add --detach DIR COMMIT`. What the smoke said goes to `results/<time>.txt`.

Three seconds after the map is up the smoke makes `ns_gmod_nextbot` (`player.CreateNextBot`),
`ns_nextbot2` (`player.CreateNextBot2`, a `nextbot_walker`) and an engine bot (`bot`; and
`player.CreateBot` where GMod has it). Two seconds later it asks each: `IsBot`, `IsPlayer`,
`IsNextBot`, `GetClass`, `IsFlagSet (FL_FAKECLIENT)`, its ids, every Entity or Player method with
`Bot` in its name that only reads, five internal variables, the keys its save table has that the
engine bot's lacks and the reverse (`world.sets`), the binary's `nextbot2.engine` readers
(`IsNextBotPlayer`, `IsNextBot2`, `Stack`, `GroupStack`, `VInputsReport`, `PathOutcome`) and
`nextbot2.player.Of`, each in a `pcall`. Then it asks each `FindPlayerKind` (the method below) and
lists `player.GetNextBots (false)` and `(true)`, kicks GMod's NextBot player (the state broken on
purpose) and asks again.

## Status: answered (2026-12-17, engine build 27328237, linux64, gm_construct; the reader 2026-12-18)

The addon was at `d8bb2e5`, run from a clean worktree, as the working tree was being edited (a
run of the edited tree, `results/20261217-231121-edited-tree.txt`, could not make a
`nextbot_walker`). Three runs of the final smoke (`results/20261217-231419.txt`, `-231501`,
`-231543`, runs 1 to 3) are the same line for line, but for function addresses; no Lua error and no panic
(`engine.DrainPanicPool` empty).

The runs were made before R-03 renamed the binary's engine names (B15). This README names each
reader as it is named now, and the smoke asks them by those names.

GMod has **no `player.CreateBot`** (nil on this build): the `bot` command is the only engine bot.

| Candidate | engine bot (`bot`) | GMod `CreateNextBot` | NextBot2 (`CreateNextBot2`) |
|---|---|---|---|
| `IsBot ()` | true | true | true |
| `IsPlayer ()` | true | true | true |
| `IsNextBot ()` (Entity's) | false | false | false |
| `GetClass ()` | player | player | player |
| `IsFlagSet (FL_FAKECLIENT)` | true | true | true |
| `SteamID ()` | BOT | BOT | BOT |
| `SteamID64 ()`, `AccountID ()` | the order made, nothing else | same | same |
| `IPAddress ()` | Error! | Error! | Error! |
| `IsFullyAuthenticated ()`, `IsListenServerHost ()` | false | false | false |
| Entity/Player methods with `Bot` in the name | `IsBot`, `IsNextBot` only (no `GetNextBot`, `GetNextBotPlayer` or other accessor) | | |
| `GetInternalVariable ("classname")` | player | player | player |
| `GetInternalVariable ("m_fFlags")` | 769 | **775** (`FL_DUCKING`, `FL_ANIMDUCKING` more) | 769 |
| `Crouching ()` | false | **true** | false |
| `GetSaveTable (true)` keys | 256 | 256, none more or fewer | 256, none more or fewer |
| `engine.IsNextBotPlayer (ply)` (run 4) | false | **true** | **true** |
| `engine.IsNextBot2 (ply)` | error: not a CLuaNextBot | same | same |
| `engine.Stack (ply)` | error: **entity N is not a CLuaNextBot or a NextSoldier** | error: **player N was not made with player.CreateNextBot2** | its frames (1) |
| `engine.GroupStack (ply)` | {} | {} | {} |
| `engine.VInputsReport (ply)`, `engine.PathOutcome (ply)` | error: **entity N is not a NextBot player** | error: **player N was not made with player.CreateNextBot2** | nil (no VInputs dispatched, no path) |
| `nextbot2.player.Of (ply)` | nil | nil | nextbot_walker |
| `FindPlayerKind (ply)` | engine_bot | gmod_nextbot | nextbot2 |
| after GMod's bot is kicked | engine_bot | error: NULL entity | nextbot2 |
| `player.GetNextBots (false)` (run 4) | not listed | not listed | listed |
| `player.GetNextBots (true)` (run 4) | not listed | listed; not after the kick | listed |

### The answer

- **GMod's Lua alone cannot tell them apart.** Every GMod answer is the same for an engine bot and
  a `CreateNextBot` player. The one difference seen, the crouch (`m_fFlags` 775, `Crouching`
  true), is what GMod's NextBot player was doing (crouched, both times it was asked, 3 s apart), not
  what it is: an engine bot can crouch, and a player's crouch follows its keys. It is no method.
- **The binary tells them apart**, by the player's C++ class (`NextBotPlayer<CGMOD_Player>`'s
  vtable, the check `create_next_bot2` and `soldier_at` already make). The first three runs saw it
  only in the text of its refusals (`PathOutcome`, `VInputsReport` and `Stack` refuse GMod's own
  NextBot player as "not made with player.CreateNextBot2" and an engine bot as "not a NextBot
  player"). An error string is no interface, so R-03 gave the binary a reader,
  `engine.IsNextBotPlayer (ply)` (`native/src/nb_player/kind.rs`, registered in
  `native/src/engine/binding.rs`). Run 4 (`results/20261218-000401.txt`, the addon's working tree
  of R-03 on `f3b5ddc`) saw it answer false for the engine bot and true for both NextBot players,
  and `FindPlayerKind` is now this:

      if not ply:IsBot () then return "human" end
      if nextbot2.player.Of (ply) then return "nextbot2" end
      if nextbot2.engine.IsNextBotPlayer (ply) then return "gmod_nextbot" end
      return "engine_bot"

  It classified the three as the error text did, and `player.GetNextBots` (B16) listed NextBot2's
  bot player alone with `false`, and GMod's beside it with `true`. No Lua error and no panic.
- NextBot2's bot player is GMod's `CreateNextBot` player with its intention replaced
  (`create_next_bot2`, `main_nextbotplayer.rs`), so nothing of GMod's tells those two apart
  either; `nextbot2.player.Of` (a class) or the binary's readers answering do.

**Not answered:** no human was on the server (no client in this environment); win64 not run live
(the reader's vtables are held to both binaries by `nb_player::kind`'s test); run 4 was made once; a
`CreateNextBot` player given keys or a behaviour was not tried, so whether it ever stands
uncrouched is inferred, not seen. B16 is decided and built on the reader; nothing reads this
folder once R-03 is merged, so delete it then.
