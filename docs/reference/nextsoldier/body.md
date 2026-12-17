# nextsoldier.body

**Realm:** server · **Source:** `lua/nextsoldier/body/`, `lua/includes/modules/responserules*.lua`

What a soldier's body does beyond a plain bot's: the gestures it plays, the guns it fires,
and what it says. Speech uses *response rules*, the system TF2's characters speak by: a
speaker asked to speak a concept gathers its criteria, every rule is scored by the criteria
it matches, and the best rule's response says one of its lines. The rules are data, in
`scripts/responserules/`.

!!! warning "Stub"
    This page lists every exported name with its signature and a one-line description from
    the source. Parameters, returns and examples are not written yet.

## nextsoldier.body.gestures

The gesture an occasion plays (GMod's player-model activities, by name), how fast, and how
long before the same occasion moves the soldier again; and the canned death a critical hit
plays.

<!-- reference: module nextsoldier.body.gestures lua/nextsoldier/body/gestures.lua -->

| Name | What |
|---|---|
| `AGREE` | An occasion: witnessing a teammate's kill or capture |
| `CELEBRATE` | An occasion: a squad wiped out with time to spare |
| `GREET` | An occasion: greeting a teammate player, or lining up in a battle stance |
| `GRENADE_ROLL` | An occasion: a grenade rolled near |
| `GRENADE_THROW` | An occasion: a grenade thrown far |
| `SIGNAL_FORWARD` | An occasion: a squad commander's signal |
| `SIGNAL_GROUP` | An occasion: a squad commander's signal |
| `SIGNAL_HALT` | An occasion: a squad commander's signal |
| `FAST` | A playback rate used by some gestures (read from its name) |
| `MODERATE_COOLDOWN` | A cooldown used by some gestures (read from its name) |
| `LONG_COOLDOWN` | A cooldown used by some gestures (read from its name) |
| `GESTURES` | By occasion: `{ acts = { activity name, ... }, rate, cooldown }` |
| `SQUAD_KILLS` | How many kills in one fight count as a squad wiped out |
| `DOWNTIME` | The calm after the last kill that ends a fight |
| `Memory ()` | Makes a soldier's own gesture memory: `Play (occasion, now, randomInt)` → an activity name and its rate, or `nil` while the occasion cools down; `Killed (now)`; `Calm (now)` |
| `Still (act)` | Whether an activity is a taunt, played standing still, and not a gesture on the move |
| `Name (act)` | A gesture's own name for the response rules: lower case, the player model's prefixes left off (`ACT_GMOD_TAUNT_DANCE` is `dance`) |
| `ROLL_RANGE` | Grenades within this range are rolled underhand; farther ones are thrown |
| `Throw (distance)` | `GRENADE_ROLL` within `ROLL_RANGE`, else `GRENADE_THROW` |
| `DEATHS` | The canned death sequences a critical hit plays |
| `Death (critical, randomInt)` | A critical hit's canned death (a player model's sequence name), or `nil` for any other death |

## nextsoldier.body.weapons

A soldier's own guns, fired by the bot's body. A gun's state is its magazine: it fires at
its interval, empties, and reloads for its reload time.

<!-- reference: module nextsoldier.body.weapons lua/nextsoldier/body/weapons.lua -->

| Name | What |
|---|---|
| `Stat (stats, key)` | Reads one value of a gun's stats. Its exact rule was not determined |
| `Stats (spec)` | Makes a gun's stats from `{ damage, bullets, interval, clip, reload, sound, tracer, hold, spread, projectile }` |
| `STATS` | By weapon class: the stats of the guns soldiers carry (HL2's and CS:S's) |
| `Lead (from, target, velocity, speed)` | Where to aim a projectile of `speed` so that it meets a target moving at `velocity` |
| `Magazine (stats)` | Makes a magazine: `Ready (now)`, `Fire (now)` (an error when not ready), `Reloading (now)`, `Rounds ()` |

## nextsoldier.body.responserules

The criteria a soldier brings to the response rules, and the concepts it speaks.

<!-- reference: module nextsoldier.body.responserules lua/nextsoldier/body/responserules.lua -->

| Name | What |
|---|---|
| `OFFENSE` | A value of TF2's `teamrole` criterion |
| `DEFENSE` | A value of TF2's `teamrole` criterion |
| `CONCEPT_BATTLE_STANCE` | Spoken as a soldier settles into its battle stance |
| `CONCEPT_PLAYER_PASSING` | Spoken to greet a teammate player passing by |
| `CONCEPT_ENEMY_SPOTTED` | Spoken on spotting an enemy |
| `CONCEPT_CALL_MEDIC` | Spoken by a hurt soldier calling for a medic |
| `CONCEPT_RETREAT_TO_COVER` | Spoken as a hurt soldier falls back to cover |
| `CONCEPT_GET_HEALTH` | Spoken as it leaves cover for a health kit |
| `CONCEPT_MOVE_OUT` | Spoken by a squad leader calling its squad out on its mission |
| `CONCEPT_REGROUP` | Spoken by a squad leader calling its squad together, its mission gone wrong |
| `CONCEPT_TAUNT` | Spoken with a taunt |
| `CONCEPT_GESTURE` | Plays a gesture's own sound |
| `CONCEPT_ENEMY_KILLED` | Spoken by a soldier that killed an enemy |
| `CONCEPT_ALLY_DOWN` | Spoken by the nearest soldier to a teammate that fell |
| `CONCEPT_CONTACT_LOST` | Spoken when its last enemy slipped out of sight |
| `CONCEPT_IDLE` | Radio chatter between fights |
| `CONCEPT_PAIN` | Spoken when hurt |
| `CONCEPT_DEATH` | Spoken when killed |
| `CONCEPT_WARN` | Spoken to warn someone off |
| `ALLY_DOWN_RANGE` | How near a falling teammate must be for a soldier to call the loss |
| `IDLE_INTERVAL` | The seconds between idle radio chatter |
| `WitnessesFall (distance)` | Whether a soldier `distance` from a falling teammate calls the loss |
| `GREET_RANGE` | How near a player must pass to be greeted |
| `PASS_SPEED` | The least speed that counts as passing by |
| `Passes (distance, speed)` | Whether a player at `distance` moving at `speed` is passing a soldier |
| `Criteria (voice, role, randomnum, blocked, gesture)` | A soldier's criteria set: its voice's affiliation and name, its team's role, a random draw from 0 to 100, and more |

## responserules

**Source:** `lua/includes/modules/responserules.lua`. A global module, loaded with
`require ("responserules")`. The response rule engine itself, with no game in it: the
content comes from script files and what a line does is the caller's.

<!-- reference: module responserules lua/includes/modules/responserules.lua -->

| Name | What |
|---|---|
| `CONCEPT_WEIGHT` | The weight of the concept in a speaker's criteria: a rule that matches it outranks one that only matches other criteria |
| `KINDS` | The kinds of line a response group holds: a sound to speak, a sentence group, text to print, another group by name |
| `SOUND_LEVELS` | Sound levels by Source's names |
| `SoundLevel (name)` | A sound level by name, or `nil` |
| `Criterion (key, value, options, enumerations)` | Makes a match of `key` against `value`, with a weight and whether it is required |
| `Context (text)` | Parses a rule's context: `"key:value"` or `"key:value:seconds"` |
| `ContextList (text)` | Parses a rule's contexts, comma separated |
| `Contexts ()` | Makes a speaker's contexts |
| `Memory ()` | Makes what a set of speakers remembers of the response groups; speakers sharing a memory share their groups' repeats |
| `System (defs)` | Builds the rules once from definitions (as `responserules_script.Load` gives them), refusing a definition that names something it lacks. Its `Speak (speaker, concept, criteria, random, now)` returns `{ rule, response = { kind, value }, delay, soundLevel }` or `nil` |

A bot on `base_nextbot2` speaks through [`ENT:SpeakConcept`](../nextbot2/base-nextbot2.md#speech).

## responserules_script

**Source:** `lua/includes/modules/responserules_script.lua`. Reads TF2's talker script
files into the definitions `responserules.System` takes. Stricter than Source: whatever
cannot be played here, an unknown option, a second definition of a name or an unreadable
file is refused, naming the file and line.

<!-- reference: module responserules_script lua/includes/modules/responserules_script.lua -->

| Name | What |
|---|---|
| `DEFAULT_DELAY` | The default delay after a line, Source's |
| `Load (path, read)` | Loads a script and what it includes into definitions. `read (path)` returns a file's text, or `nil`; paths are relative to the scripts folder |
