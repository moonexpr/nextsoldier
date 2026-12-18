# nextbot2.engine

**Realm:** server, and only where the binary module `gmsv_nextbot2` is installed and bound ·
**Source:** `native/src/engine/` (Rust)

The functions the binary module publishes for Lua. They are what the bases are built on:
`base_nextbot2` and `base_nextbot_player` call them for you, and most bot classes never
need to. Reach for them when you drive behaviour yourself: sending an event to a bot's
actions, asking them a query, or walking a bot player along a path.

Always check that the engine is bound before calling it:

```lua
local engine = nextbot2.engine
if not (engine and engine.Insert) then
	print ("nextbot2.engine is not bound: " .. (engine and engine.refused or "gmsv_nextbot2 is not installed"))
	return
end
```

`nextbot2.engine.refused` is a string saying why the engine did not bind; when it is set,
the functions below are absent. The binary binds win64 and linux64 (GMod's x86-64 branch)
servers; on any other it loads and is refused.

!!! warning "Stub"
    This page lists every function with its signature and a one-line description from the
    Rust source's own comments. Parameters, returns and examples are not written yet, and
    a function marked "undocumented in the source" has no comment there to read.

<!-- reference: rust engine FUNCTIONS native/src/engine/binding.rs -->

In the tables below `engine` is `nextbot2.engine`.

## Running actions

| Name | What |
|---|---|
| `engine.SetupNextBot2 (bot, action[, me])` | Puts `action` at the root of a NextBot's behaviour, in place of GMod's own, running from its next update. Its hooks are given `me` (the bot by default). The bot's `NEXTBOT` hooks keep firing |
| `engine.IsNextBot2 (bot)` | Whether the NextBot's root is still one put there by `SetupNextBot2`; `false` once its intention was reset |
| `engine.Insert (bot, action[, me])` | Makes `action` run from the bot's next update: under its root on a NextBot, or as the root on a bot player made by `player.CreateNextBot2` |
| `engine.InsertGroup (bot, action[, me])` | Gives the bot its legs: a second tree run on the bot's turn after its main one, hearing the engine's events after it. Refused on a bot that already has one |
| `engine.EndGroup (bot)` | Ends the legs tree while the bot is whole, so `InsertGroup` may give it another. Never call it from inside that tree's own hooks |
| `engine.End (bot)` | Runs its actions' `OnEnd` now, while the bot is whole. An adopted root is not ended, only what it holds |
| `engine.Event (bot, name, ...)` | Sends an event: each running action with a hook called `name` is called with these arguments, and its Try result is applied at the next update |
| `engine.Query (bot, name, ...)` | Asks a query: the first answer from the innermost action outward, or `nil` |
| `engine.Command (bot, text)` | Sends the bot a command string, as the console's `nb_command` does |
| `engine.SetManualUpdate (bot)` | Takes the bot's main tree off the engine's schedule: it runs when `Update` says. Its legs stay on the engine's |
| `engine.Update (bot, interval)` | Runs a paced bot's main tree now, as the engine's own update would |
| `engine.SetDefaultHooks (hooks)` | Tells the engine the default hooks every action inherits, so a class that defines none of its own costs no call into Lua. Called once by `nextbot2.behavior.action`. Undocumented in the source |
| `engine.Stack (bot)` | The actions the engine holds for the bot, read from its own objects, outermost first: frames `{ name, depth, started, suspended, action }`, `action` the action's own Lua table (`nil` for the engine's) |
| `engine.GroupStack (bot)` | The actions of its legs tree; none on a bot without one |
| `engine.ShouldHurry (bot)` | The engine's own answer to `ShouldHurry`, walked from the innermost action out |
| `engine.GetActionCount ()` | How many Lua-backed actions the engine holds, the whole engine's count across every bot. It takes no bot |
| `engine.DrainPanicPool ()` | The Rust panics the binary's hooks caught since last asked (each `"hook: message"`, oldest first), and how many more were caught and not kept. The pool is emptied as it is read, so a second reader sees only what came after. These are faults of the binary; a soldier's panic is NextLegs' `MODE.PANIC` |
| `engine.SetActionObserver (fn)` | Has `fn (me, event, name, reason, other)` told each action's start, end, suspension and resumption; `engine.SetActionObserver (nil)` stops it |

## A bot's group

| Name | What |
|---|---|
| `engine.GroupPush (bot)` | `x, y`: which way its group pushes it apart from teammates, 0 to 1 long; none on a bot without a legs tree |
| `engine.GroupSpacing ()` | How near a teammate pushes |
| `engine.Separation (me, others, tie)` | `x, y`: the same push for a point `me` among a list of points `others`, for whoever has no tree of the engine's to run it |

## The head

| Name | What |
|---|---|
| `engine.SetupLook (bot, config)` | Hands the bot's head to the binary: `config` is `{ settle, steady_rate, turn_rate, interval, sources = { { kind, priority, reason, seconds[, range, every] }, ... } }`. Configured once; Lua is asked nothing after |
| `engine.LookWatch (bot, on)` | Whether its head logs, for the debug layer's `LOOK_AT` |
| `engine.LookClock (bot)` | The head's own clock |
| `engine.LookLines (bot, name, now)` | The `LOOK_AT` layer's lines |

## Components: vision, body, flight

| Name | What |
|---|---|
| `engine.SetupVision (bot, host)` | Makes the bot's vision and returns its handle. `host` is `{ cullByPVS, track = { alpha, beta, gamma }, ... }`. [`nextbot2.vision.Vision`](vision.md#nextbot2vision) wraps it |
| `engine.SetupBody (bot, host)` | Makes the bot's body and returns its handle. `host` is `{ body = {...}, mins, maxs, crouchHeight, solidMask }` |
| `engine.SetupFlight (bot, config)` | Replaces the bot's ground locomotion with a flyer's, which leaves its body to its physics object, and returns its handle. [`nextbot2.locomotion.flight`](locomotion.md#nextbot2locomotionflight) wraps it |
| `engine.NodeRoutes (graph, medium, hull)` | A body's routes over a decoded node graph through `"air"`; `"water"` is refused as not implemented |
| `engine.SetFactions (ent, factions)` | Sets the factions `ent` is in (a list, or `nil` for none), as every vision reads them. For anything that is not itself a bot with a vision |
| `engine.SetCullByPVS (cull)` | Whether every bot's looks may skip tracing what their PVS leaves out. Server-wide; the convar `nextbot2_vision_pvs` sets it |
| `engine.AddVisibleBody (entity, eyes, center, team)` | Keeps `entity` as a body every bot's vision may look at, with its eyes, centre and team, or brings it up to date |
| `engine.RemoveVisibleBody (entity)` | `entity` is a body no more |
| `engine.TraceLine (from, to[, ignore[, mask]])` | The engine's own line trace for what stops a bullet: `fraction, entity, startSolid, endPos, contents` |
| `engine.InPVS (from, to)` | Whether the point `to` is in the PVS of the one `from` stands in |

## Bot players

| Name | What |
|---|---|
| `engine.IsNextBotPlayer (ply)` | Whether the entity is a NextBot player, read from its class: `true` for one GMod's `player.CreateNextBot` made and for one `player.CreateNextBot2` made, `false` for an engine bot (the `bot` command), a human, any other entity and `NULL`. Nothing in GMod's own Lua tells the first from an engine bot. [`player.GetNextBots`](player.md#playergetnextbots-bincluderegularnextbots) lists them |
| `engine.OverrideComponent (ply, kind, table)` | Has the bot player's component of `kind` (`"locomotion"`, `"body"`, `"vision"`) answer from `table`, whose methods are called `(table, ply, ...)`. Returns the names it took. Only the methods the table defines now are taken |
| `engine.RestoreComponent (ply, kind)` | The component answers for itself again. Returns whether a table answered for it |
| `engine.OverriddenComponents (ply)` | `{ locomotion = { names }, ... }`: what each overridden component answers from Lua |
| `engine.SetBodyMeasures (ply, measures)` | Tells the binary the bot player's legs and hull ([`BOT:GetBodyMeasures`](base-nextbot-player.md#paths)). Given once a life |
| `engine.Drive (ply, orders)` | Has the bot player drive itself every tick by these orders until the next: `now`, `interval`, `speed`, `target`, `look`, `pan`, `path` and more. With `path`, it follows that path with the engine's follower. A ladder the path takes, it climbs: the drive starts the climb itself once its feet are within 32 units of the ladder's point, since GMod's follower passes that point without asking `ClimbLadder` or `DescendLadder`. It crouches up into a top area marked `NAV_MESH_CROUCH`, and jumps off forward where a ceiling over the top keeps it held on the ladder. Going down, it looks down over the top as it walks off it, since GMod's movement takes a player onto a ladder below it only along where the player looks. Its feet are measured under its eyes by its hull as the game has it, crouched or standing. Held on a ladder it uses none of, it jumps off. A path it is stuck on for 3 s it gives up, as `"stuck"` |
| `engine.StopDriving (ply)` | Its keys are its own again. A bot player the game holds on a ladder, or is moving onto one, presses jump in the ticks after until the ladder lets it go: GMod's ladders hold a player for as long as its ladder is set, and only the jump key clears it. Returns whether it was driven |
| `engine.LettingGoOfLadder (ply)` | Whether the bot player jumps off a ladder this tick: its drive ended by the ladder, and the ladder holds it now. A command written in Lua takes the place of the keys the binary presses, so `base_nextbot_player`'s `StartCommand` presses jump while this is true |
| `engine.DriveReport (ply)` | `{ following, updates, counts }`, or `nil` for a bot not driven |
| `engine.PathOutcome (ply)` | How the path its orders named ended: `"arrived"`, `"failed"` (let go short of its end), or `"stuck"` (given up after the bot was stuck on the way for 3 s); `nil` while under way, with no path ordered, or for a bot not driven. Kept until the path is computed again |
| `engine.SetButtonScale (ply, forward, right)` | How far its move buttons push it, each -1 to 1, for the next 0.01 s; a mover sets it every tick |

## Debug builds only

| Name | What |
|---|---|
| `engine.ProbeResponder (bot, event)` | Present only in a binary built with its `probe` feature: sends `"OnSound"` or `"OnWeaponFired"` through the bot's own responder slot. Never in a shipped build |
| `engine.ProbeQuery (bot, name, subject)` | Present only in a `probe` build: asks the bot's own intention `"ShouldPickUp"` about the item `subject`, or `"ShouldAttack"` about what its vision knows of `subject` (refused when it knows nothing of it), through the query's slot, as the engine's code would. Returns the answer: 0 no, 1 yes, 2 no opinion |
| `engine.ProbeComponent (ply, kind, null)` | Present only in a `probe` build: installs a test component written in Rust as the bot player's `kind` through `NextBot2Components001`, found in the registry as another binary finds it. It answers only `Update`. With `null` true, a null table goes in its place. Returns the names it took; raises the reason `install` refused it with |
| `engine.ProbeComponentTally ()` | Present only in a `probe` build: `{ locomotion, body, vision, released }`, each kind's `Update` calls the test components answered and how many of them were released |
| `engine.ProbeComponentsRelease ()` | Present only in a `probe` build: lets every test component go through `release_components`, as a binary does when it closes |

<!-- reference: none -->

## Also on the engine table

These are put on the table outside the function list above, so the check does not cover
them.

| Function | What |
|---|---|
| `engine.ComputePath (path, bot, goal, spec)` | Computes a path with the engine's own search, priced by `spec` without calling Lua for each link. Returns whether it found the goal, and, where `spec.fit` asked for the path to be laid to fit a bot player, how many points that moved or why none was. The search starts from the bot's last known area. For a bot player whose last known area is gone, or more than 100 units from its feet (in water, or carried off the mesh), it starts from the area nearest the bot within 500 units, and the last known area is put back after, even where the search raises an error |
| `engine.Components (bot[, sees])` | Sets up a bot's body, vision and intention handles. `sees` false leaves its vision unmade |
| `engine.FreePathClocks ([on])` | Returns the timings of the binary's path work and frees them: the call returns the readings it frees, each span a table `{ calls, ms, worst }`, and counting begins afresh. `on` (a boolean) starts or stops counting |
| `engine.Press<X>Button (ply)` and `engine.Release<X>Button (ply)` | Presses or releases one of a bot player's buttons, for `X` in `Fire`, `AltFire`, `Melee`, `Use`, `Reload`, `Forward`, `Backward`, `Left`, `Right`, `Jump`, `Crouch`, `Walk`. Their exact arguments were not determined |
| `engine.refused` | Why the engine did not bind (a string), when it did not |
| `engine.OverrideComponentRefused` | By component kind, why this binary cannot override that kind |
| `engine.DrivePathRefused` | Why `engine.Drive` takes no `path` (a string), when it takes none: GMod's `Path:Update`, or on linux64 a path's layout, was not found in the running server as the binary expects it. `nil` where it follows paths. While it is set no bot player is made ([`nextbot2.player.Refused`](player.md#nextbot2playerrefused)) |
| `engine.ComputePathRefused` | Why there is no `engine.ComputePath` (a string), when there is none |
| `engine.HullClearance (mins, maxs, mask[, crouchHeight[, climb]])` | Where a hull fits the nav mesh: a handle a path's `spec.clearance` takes, with `clearance:Area (area)` and `clearance:Link (from, to)`, each `fits, measured`, and `clearance:IsWarm ()`. The same measures give the same clearance. [`nextbot2.locomotion.clearance`](locomotion.md#nextbot2locomotionclearance) makes it for an entity and keeps the four below in step with the map: use that |
| `engine.ReadNavAreas (areas)` | Takes the mesh as it is now, `navmesh.GetAllNavAreas ()`. The verdicts of what is as it was are kept |
| `engine.MeasureClearances (seconds)` | Measures for as long as `seconds` last, what searches met unmeasured first. Returns how many areas and links are left, and whether a search met a link the mesh as read lacks |
| `engine.ForgetClearances ()` | Drops every verdict |
| `engine.HullClearanceRefused` | Why there are none of these five (a string), when there are none. While it is set no bot player is made |

`engine.CreateBotPlayer (name)` makes a bot player of no class, whose behaviour the engine
runs once you [`Insert`](#also-on-the-engine-table) one. For a bot of a class use
[`player.CreateNextBot2`](player.md#playercreatenextbot2-botname-class). The binary also
publishes the native
[`nextbot2.body.attention`](body.md#nextbot2bodyattention) and
[`nextbot2.locomotion.path_cost`](locomotion.md#nextbot2locomotionpath_cost).

## Notes

- In this page's signatures `bot` is a `base_nextbot2` entity or a bot player unless the
  description says otherwise. The Rust comments call a bot player a
  "soldier".
- The engine delivers `OnInjured`, `OnStuck`, `OnCommandString`, `OnMoveToSuccess`,
  `OnMoveToFailure`, `OnPickUp` and `OnDrop` to Lua actions itself, and asks them
  `ShouldPickUp`, `ShouldHurry`, `ShouldRetreat`, `ShouldAttack` and `IsHindrance`. Everything
  else goes through `Event` and `Query`. See [nextbot2.behavior.action](action.md#events).
- `ShouldAttack` and `ShouldPickUp` were seen asked by the engine on linux64
  (`.workbench/bin/srcds_smoke/query_smoke.lua`). The same check on win64 is still owed.
