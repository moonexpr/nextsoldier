# A `NextBotPlayer<CGMOD_Player>` consumer to match `CTFBot`

**The question.** Can NextSoldier assemble a consumer of GMod's bot player
that matches TF2's `CTFBot` (a `NextBotPlayer<CTFPlayer>` with its own
locomotion, body, vision and intention)? It should keep today's way of
pressing a bot's buttons through Lua hook overrides (`StartCommand`,
`body/player_body.lua`), and let Lua actor the bot's body, behaviour, vision
and locomotion.

**The short answer.** Yes. The binary already has the two things it needs: a
live button interface, and component objects whose vtables can be replaced,
as the intention's already is. What it lacks is the `PlayerLocomotion` and
`PlayerBody` that TF2's bots derive from, and NextSoldier would have to
supply both. That is a large but bounded piece of work, and nothing in it
needs a hook into engine code.

Everything below was read from GMod's x64 `server.dll`, Steam build 25375525
(file version 2026.09.16), with the scripts kept under the session's scratch
`re/`. Statements marked *inference* were read from code shape, not run.

## What GMod's bot player is made of

| | GMod (`NextBotPlayer<CGMOD_Player>`) | TF2 (`CTFBot`) |
|---|---|---|
| Class | `.?AV?$NextBotPlayer@VCGMOD_Player@@@@`, what `player.CreateNextBot` makes | `CTFBot : NextBotPlayer<CTFPlayer>` |
| `INextBot` | at `+0x32c0`, 80 slots (`PLAYER_INEXTBOT_OFFSET`) | the same template |
| `INextBotPlayerInput` | at `+0x3348` (win64; `+0x33a0` on linux64, each slot a thunk to a function on the whole player), 25 slots, **live** (below) | the same |
| Locomotion | **no `PlayerLocomotion` in the binary.** `ILocomotion`'s vtable (103 slots) is referenced only by its own constructor. *Inference:* the bot has `INextBot`'s base `ILocomotion`, which moves nothing | `CTFBotLocomotion : PlayerLocomotion`, which moves the bot by pressing its buttons |
| Body | **no `PlayerBody`.** `IBody`'s vtable (82 slots) is referenced only by its constructor. *Inference:* the base `IBody`, a stub that aims no head | `CTFBotBody : PlayerBody`: aims the head, sets eye angles |
| Vision | the base `IVision` (73 slots), which does real work: known entities, recognition, memory | `CTFBotVision`, which adds TF2's rules (cloaked, disguised) |
| Intention | the plain `IIntention`, no behaviour; NextSoldier swaps its vtable (`main_nextsoldier`) | `CTFBotIntention`, `CTFBotMainAction` |

**The button interface is live.** Its slots are the SDK's. `PressFireButton`
ORs `IN_ATTACK` (bit 1) into a button word at the subobject's `+8` (the
player's `+0x3350`) and starts a duration timer at `+0x10`. `Release` clears
it and invalidates the timer. `0x800` is `IN_ATTACK2`, and slot 24 is
`SetButtonScale(forward, right)` at `+0x74`/`+0x78`. A consumer at
`0x180162230` reads the word back: it ORs `IN_ATTACK`, `IN_JUMP`, `IN_DUCK`,
`IN_FORWARD`, `IN_BACK`, `IN_USE`, the strafes, `IN_ATTACK2` and `IN_RELOAD`
for each live timer, multiplies the move by the forward and right scales,
and calls into the player's move. That is the SDK's
`NextBotPlayer::PhysicsSimulate`. Slot 22 of the player's vtable resets the
word and the scales. *Inference:* the consumer is reached from the player's
`PhysicsSimulate` (it is not itself a vtable slot and has no direct callers),
so it runs each tick before `PlayerRunCommand`, whose `StartCommand` hook
still lets Lua override the command it built.

## What a CTFBot-like consumer would be

One binding, per bot player, on top of what `player.CreateNextSoldier`
already does. The same pattern every time: the engine's own component object
stays in place and its vtable pointer is swapped for a copy (§1 of
ARCHITECTURE: one pointer per object, no engine code written, restored at
unload).

1. **Locomotion: a `PlayerLocomotion` of NextSoldier's.** An `ILocomotion`
   vtable (103 slots, read and checked against the binary as the intention's
   is) whose `Approach`, `FaceTowards`, `Jump`, `Run`/`Walk`/`Stop`,
   `ClimbLadder`, `IsStuck`, `GetGroundSpeed` and the rest act through
   `INextBotPlayerInput`. Moving presses forward and strafe with
   `SetButtonScale`; facing sets eye angles (`reach.rs` already calls
   `SetEyeAngles`); a jump presses `IN_JUMP`. This is the SDK's
   `PlayerLocomotion`, about 600 lines of C++, in Rust. Once it exists, GMod's
   own `PathFollower` drives bot players as it drives NPCs, because
   `PathFollower::Update` speaks only to `ILocomotion`. The repath guards,
   ladders and climbs of `base_nextbot2`'s `Loco` then work for both.
2. **Body: `IBody` swapped.** `AimHeadTowards`, `IsHeadAimingOnTarget` and
   `IsHeadSteady` answered by `body/look.rs`, which already turns a bot
   player's head in `Upkeep`; posture and hull from the player's own.
3. **Vision: as it is.** The base `IVision` works. `actor.vision` (upstream
   `f8d43b2`) already hands Lua the engine's known set. TF2's extra rules,
   if wanted, are a vtable swap of `IsAbleToSee`/`IsIgnored`.
4. **Intention: as it is.** `main_nextsoldier` already gives the bot a main
   `Behavior` and the legs beside it.
5. **Lua actors.** `actor_bind.rs` already attaches `actor.body`,
   `actor.vision` and `actor.intention` to a NextSoldier bot player. Add
   `actor.locomotion`, the same surface GMod gives an NPC's `loco`, over item
   1. Behaviour is the engine's `Behavior`, which Lua writes as registered
   actions (`action_registry`).
6. **Buttons through hook overrides, kept.** The native input builds the
   command; `StartCommand` runs after it and may change anything, as
   `player_body.lua` does today. Lua that presses keys keeps working
   unchanged, and Lua that does not lets the native locomotion drive.

## What is not known yet, and how to settle it

- **Settled live: the input consumer runs for `player.CreateNextBot`'s bots.**
  `engine.PressFireButton(ply, seconds)` calls slot 0 on the bot's `+0x3348`
  (held to the binary at bind by `player_input.rs`: the vtable at that offset,
  25 slots, slot 0 ORing `IN_ATTACK` into `+8`, slot 1 clearing it), and
  `engine.ReleaseFireButton(ply)` slot 1; each answers the button word. On
  srcds_win64 under Wine, a plain bot with a pistol: the word read 1 after the
  press and 0 after the release; its commands carried `IN_ATTACK` for the
  press's second and none after, and it fired (clip 18 to 15). Within the
  second the button reached the weapon once every 25 commands: Wetsands'
  `ws_weapon_balance` takes `IN_ATTACK` off a command between the shots its
  fire rate allows, as it does a human's held trigger, so a `PlayerLocomotion`
  pressing buttons meets the mode's rules as a player does.
- **`ILocomotion`'s slot order.** Read from the binary and held by a test
  (`layout::LOCOMOTION_METHODS`, 103 slots; `fc1fafc`).
- **Cost.** A native `PlayerLocomotion` moves path following for bot players
  from Lua keys to C++/Rust. It should be measured against today's
  `player_body.lua` path before the Lua one is retired.

## Order of work

1. ~~The live probe of `INextBotPlayerInput`~~: done; the consumer runs (above).
2. ~~`ILocomotion`'s layout and a `PlayerLocomotion` in Rust~~: done. The
   slots are read and tested, and a bot player's locomotion is NextBot2's
   `PlayerLocomotion`, in Rust, on a copy of the component's vtable
   (`engine.OverrideComponent`; ARCHITECTURE §1.1).
3. ~~The engine's `PathFollower` driving a bot player~~: done.
   `engine.DispatchVInputs`' `commands.path` runs the follower on the bot
   each tick and `engine.PathOutcome` says how the path ended; nothing of the
   walk runs in Lua. No `actor.locomotion` object was built: the `"locomotion"` actor kind
   and the kept move took its place. The `"body"` actor answers `IBody` from
   Lua (`engine.Actor`); whether `look.rs` should answer it natively is not
   decided.
4. Open: `body/player_body.lua`'s key path is still loaded, and
   `base_nextbot_player` and `base_nextsoldier` still read it. Retiring it
   keeps `StartCommand` overrides as the escape hatch.
