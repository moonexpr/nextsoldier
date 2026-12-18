-- What the AI war's soldiers bring to the response rules (this addon's
-- lua/includes/modules/responserules.lua): their criteria set. The rules
-- and lines are data in this addon (scripts/responserules/), by the speaker
-- model's affiliation, not its team, as a team may wear either side's models.
module ("nextsoldier.body.responserules")

--- The values of TF2's `teamrole` criterion. The cart's own team is on offense.
OFFENSE, DEFENSE = "offense", "defense"

--- Spoken by a soldier settling into its battle stance where it rests in setup, to say it is ready.
--- It is NextSoldier's own concept, which TF2 has none of.
CONCEPT_BATTLE_STANCE = "TLK_NS_BATTLE_STANCE"

--- Spoken by a soldier greeting a teammate player passing it, heard by that player alone, and calling
--- out an enemy it has just spotted, heard by all near.
CONCEPT_PLAYER_PASSING = "TLK_NS_PLAYER_PASSING"
CONCEPT_ENEMY_SPOTTED = "TLK_NS_ENEMY_SPOTTED"

--- Spoken by a hurt soldier calling for a medic, heard by all near.
-- features.aiwar.ns_behaviors' CallMedic
CONCEPT_CALL_MEDIC = "TLK_NS_CALL_MEDIC"

--- Spoken by a hurt soldier as it falls back to cover, and as it leaves cover or its post for a health
--- kit, heard by all near.
-- features.aiwar.ns_behaviors' RetreatToCover and FindHealth
CONCEPT_RETREAT_TO_COVER = "TLK_NS_RETREAT_TO_COVER"
CONCEPT_GET_HEALTH = "TLK_NS_GET_HEALTH"

--- Spoken by a squad leader calling its squad out on its mission as its wait ends, heard by all near.
-- features.aiwar.ns_behaviors' Muster
CONCEPT_MOVE_OUT = "TLK_NS_MOVE_OUT"
--- Spoken by a squad leader calling its squad together to a hiding spot as its mission goes wrong, by
--- heavy casualties or no progress, heard by all near.
CONCEPT_REGROUP = "TLK_NS_REGROUP"
--- Spoken by a soldier taunting, a celebration or a greeting played whole and standing, with a long line
--- to go with it, heard by all near.
-- features/aiwar/sv_gestures.lua
CONCEPT_TAUNT = "TLK_NS_TAUNT"
--- Plays the sound of a soldier's gesture, TF2's, heard by all near: a dance's music, a flex's chest
--- thump, the zombie's skeleton laugh. Any occasion's act speaks it, `nextsoldier.body.gestures.Name`
--- giving the gesture criterion, and a gesture with no sound plays nothing.
CONCEPT_GESTURE = "TLK_NS_GESTURE"

--- Squad chatter, heard by all near: a soldier that killed an enemy says so, the nearest soldier to a
--- teammate falling within `ALLY_DOWN_RANGE` of it calls the loss, a soldier whose last enemy slipped
--- out of sight alive says it lost contact, and between fights, every `IDLE_INTERVAL`, one soldier of
--- each team not fighting talks on the radio.
CONCEPT_ENEMY_KILLED = "TLK_NS_ENEMY_KILLED"
CONCEPT_ALLY_DOWN = "TLK_NS_ALLY_DOWN"
CONCEPT_CONTACT_LOST = "TLK_NS_CONTACT_LOST"
CONCEPT_IDLE = "TLK_NS_IDLE"
--- Spoken by an actor hurt, and by an actor killed, heard by all near.
-- base_nextbot2's speech; HL2's NPCs' PainSound and DeathSound: scripts/responserules/hl2_npcs.txt
CONCEPT_PAIN = "TLK_NS_PAIN"
CONCEPT_DEATH = "TLK_NS_DEATH"
--- Spoken by an actor warning someone off, heard by all near.
-- HL2's metrocop's AnnounceHarrassment
CONCEPT_WARN = "TLK_NS_WARN"
--- How near, in units, a teammate must fall for a soldier to call the loss.
ALLY_DOWN_RANGE = 1500
--- The seconds between one team's idle radio chatter.
IDLE_INTERVAL = 5

--- Whether a soldier calls the loss of a teammate that fell this far from it.
---@param distance number How far the teammate fell from the soldier, in units.
---@return boolean witnesses True within `ALLY_DOWN_RANGE`.
function WitnessesFall (distance)
	return distance <= ALLY_DOWN_RANGE
end

--- How near, in units, a player must pass a soldier to be greeted, and the least speed that counts as
--- passing, a walk's. A player standing about beside the soldier is not passing it.
GREET_RANGE, PASS_SPEED = 128, 90

--- Whether a player is passing a soldier.
---@param distance number How far the player is from the soldier, in units.
---@param speed number The player's speed.
---@return boolean passes True within `GREET_RANGE` at `PASS_SPEED` or faster.
function Passes (distance, speed)
	return distance <= GREET_RANGE and speed >= PASS_SPEED
end

--- A soldier's criteria set, which the response rules score each rule against.
-- the voices are ws.voices'
---@param voice table Its voice, `{ affiliation, name }`. The rules go by the speaker model's
--- affiliation, which may differ from its team, since a team may wear either side's models.
---@param role string Its team's role, `OFFENSE` or `DEFENSE`.
---@param randomnum number A random draw from 0 to 100, TF2's `randomnum`.
---@param blocked boolean? Whether the enemy holds the cart. Nil counts as false.
---@param gesture? string The gesture it plays, by `nextsoldier.body.gestures.Name`, or nil.
---@return table criteria `{ affiliation, voice, teamrole, randomnum, cartblocked, gesture }`, with
--- `cartblocked` 1 or 0.
function Criteria (voice, role, randomnum, blocked, gesture)
	return
	{
		affiliation = voice.affiliation,
		voice = voice.name,
		teamrole = role,
		randomnum = randomnum,
		cartblocked = blocked and 1 or 0,
		gesture = gesture
	}
end
