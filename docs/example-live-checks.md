# Live checks the example addons still need

The two examples' rules are tested under LuaJIT and their files compile. Neither has been run in
Garry's Mod. This is the list to go through when one is; strike a line once it has been seen to
hold. It is kept here and not on the reference site.

## The TTT bot: `examples/nextbot2_troublebot/`

- The class loads from `lua/nextbots/` and `troublebot_add` puts a bot in the game; on a
  server without the binary module it makes none and says why.
- TTT gives the bot a role and spawns it each round; `BOT:Role` reads it.
- Wander: a path is found and the engine walks the bot; `PathOutcome` reports arrival and
  failure; a new spot is picked after each; the per-tick budget's `nil` is retried.
- FetchGun: it reaches a gun, TTT lets it pick the gun up by touch, and `use` draws it.
- Fight: it turns to its target, closes in, fires (automatic and non-automatic guns),
  reloads on an empty clip, and gives up after losing sight.
- Witnessing: a kill in its view makes the killer a suspect; a kill behind it does not.
- Traitor: it leaves a watched player alone, attacks an isolated one, never a fellow
  traitor.
- Being hurt: it turns on its attacker promptly.
- Round changes, the bot's own death and respawn, and removing the bot mid-walk.

## The haunted doll: `examples/nextbot2_haunted_doll/`

It needs a server with artificial lag (`net_fakelag`) and two clients.

- The entity spawns, with its vision cut, without errors; the model stands on the ground
  with the hull given.
- Stalking: it lands in the band, out of sight; a sound from `ambient/chatter/` plays and
  fades when looked at; watched, it holds and vanishes after the cooldown; looked away
  from, it relocates; unnoticed for 8 seconds, it approaches.
- Approaching: it moves at speed while unseen, stops dead when looked at (no slide), and
  the footstep sound plays every few seconds only while it moves.
- The critical step: looked at inside 100 units, it retreats; reaching 50 unnoticed, it
  strikes for half the player's current health with both sounds.
- Retreating: it leaves unseen when possible, rests, and stalks again.
- Latency: with `net_fakelag` at several values and two clients, no client ever sees the
  doll change position while it is on screen, including at the screen's edges and
  corners; the rewind puts it back where the watcher saw it, within a step; two watchers agree.
- Look away from an approaching doll and back to where it was: it is drawn where it is now,
  never at the place it left.
- Watched for its whole cooldown, it disappears from the watcher's screen at once, also when
  its new place is close enough for the client still to be sent it.
- A player facing the doll through a wall neither freezes it nor puts it back.
- A client that sends no reports, and one that sends false ones, change nothing for other
  players.
- `nav` maps without hiding spots, maps with no nav mesh, a server with no players, and a
  player dying or disconnecting mid-phase.
