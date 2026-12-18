-- What a soldier's body says without words: the gesture an occasion plays
-- (GMod's player-model acts, by name, so this needs no GMod), how fast,
-- and how long before the same occasion moves the soldier again; the
-- celebration a squad wiped out earns; whether a grenade is rolled or
-- thrown; and the canned death a crit plays.
local error, setmetatable, tostring, sub, lower, ipairs = error, setmetatable, tostring, string.sub, string.lower, ipairs
module ("nextsoldier.body.gestures")

--- The occasions of agreement, celebration and greeting: witnessing a teammate's kill or capture, a
--- squad wiped out with time to spare, and greeting a teammate player or lining up in a battle stance.
AGREE, CELEBRATE, GREET = "agree", "celebrate", "greet"
--- The occasions of a grenade, rolled near or thrown far.
GRENADE_ROLL, GRENADE_THROW = "grenade_roll", "grenade_throw"
--- The occasions of a squad commander's signals: forward, group up and halt.
SIGNAL_FORWARD, SIGNAL_GROUP, SIGNAL_HALT = "signal_forward", "signal_group", "signal_halt"

--- The playback rate of a quick gesture, twice its natural rate.
FAST = 2
--- The seconds before the same occasion moves a soldier again, for agreement and celebration and for a
--- greeting.
MODERATE_COOLDOWN, LONG_COOLDOWN = 20, 60

--- Each occasion's gesture, by occasion: `{ acts = { act name, ... }, rate, cooldown }`. An act is
--- one of GMod's player-model activities by name, one drawn at random each time the occasion plays.
---@type table
GESTURES =
{
	[AGREE] = { acts = { "ACT_GMOD_GESTURE_AGREE" }, rate = FAST, cooldown = MODERATE_COOLDOWN },
	[CELEBRATE] =
	{
		acts = { "ACT_GMOD_GESTURE_BOW", "ACT_GMOD_TAUNT_DANCE", "ACT_GMOD_TAUNT_LAUGH", "ACT_GMOD_GESTURE_TAUNT_ZOMBIE" },
		rate = FAST, cooldown = MODERATE_COOLDOWN
	},
	[GREET] =
	{
		acts = { "ACT_GMOD_GESTURE_WAVE", "ACT_GMOD_TAUNT_ROBOT", "ACT_GMOD_TAUNT_DANCE", "ACT_GMOD_TAUNT_MUSCLE" },
		rate = FAST, cooldown = LONG_COOLDOWN
	},
	[GRENADE_ROLL] = { acts = { "ACT_GMOD_GESTURE_ITEM_DROP" }, rate = FAST, cooldown = 0 },
	[GRENADE_THROW] = { acts = { "ACT_GMOD_GESTURE_ITEM_THROW" }, rate = FAST, cooldown = 0 },
	[SIGNAL_FORWARD] = { acts = { "ACT_SIGNAL_FORWARD" }, rate = FAST, cooldown = 0 },
	[SIGNAL_GROUP] = { acts = { "ACT_SIGNAL_GROUP" }, rate = FAST, cooldown = 0 },
	[SIGNAL_HALT] = { acts = { "ACT_SIGNAL_HALT" }, rate = 1, cooldown = 0 }
}

--- How many kills in one fight count as a squad wiped out, and the seconds of calm after the last kill
--- that end the fight.
SQUAD_KILLS, DOWNTIME = 3, 4

--- A soldier's own memory of its gestures: when each occasion may play again, and the kills of the
--- fight it is in.
---@class nextsoldier.body.gestures.Memory
local Memory_ = {}
Memory_.__index = Memory_

--- Makes a soldier's gesture memory, with every occasion ready and no fight under way.
---@return nextsoldier.body.gestures.Memory memory The memory.
function Memory ()
	return setmetatable ({ readyAt = {}, kills = 0, lastKill = nil }, Memory_)
end

--- Plays an occasion's gesture: an act drawn from the occasion's, and its rate. While the occasion
--- cools down it plays nothing. An occasion with no gesture is our bug, raised as an error.
---@param occasion string One of the occasions, `AGREE` to `SIGNAL_HALT`.
---@param now number The time, in seconds.
---@param randomInt function The caller's draw, `randomInt (low, high)`, a whole number from low to high.
---@return string? act The act's name, or nil while the occasion cools down.
---@return number? rate Its playback rate.
function Memory_:Play (occasion, now, randomInt)
	local gesture = GESTURES [occasion]
	if not gesture then error ("no gesture for the occasion " .. tostring (occasion), 2) end
	if now < (self.readyAt [occasion] or now) then return nil end
	self.readyAt [occasion] = now + gesture.cooldown
	return gesture.acts [randomInt (1, #gesture.acts)], gesture.rate
end

--- Counts a kill in the fight the soldier is in.
---@param now number The time, in seconds.
---@return nil
function Memory_:Killed (now)
	self.kills, self.lastKill = self.kills + 1, now
end

--- Whether the soldier wiped out a squad: out of the fight, `DOWNTIME` after its last kill, with
--- `SQUAD_KILLS` or more kills in it. Out of the fight, its count ends either way.
---@param now number The time, in seconds.
---@return boolean wiped True once, as a fight of enough kills ends.
function Memory_:Calm (now)
	if not self.lastKill or now - self.lastKill < DOWNTIME then return false end
	local wiped = self.kills >= SQUAD_KILLS
	self.kills, self.lastKill = 0, nil
	return wiped
end

local TAUNT_PREFIX = "ACT_GMOD_TAUNT_"

--- Whether an act is a taunt, one of GMod's `ACT_GMOD_TAUNT_*`, which moves the whole body and is
--- played standing still. Any other act is a gesture played on the move.
---@param act string The act's name.
---@return boolean still True for a taunt.
function Still (act)
	return sub (act, 1, #TAUNT_PREFIX) == TAUNT_PREFIX
end

-- the longest first
local NAME_PREFIXES = { "ACT_GMOD_GESTURE_TAUNT_", "ACT_GMOD_GESTURE_", TAUNT_PREFIX, "ACT_" }

--- A gesture's own name, for the response rules' gesture criterion: lower case, with the player model's
--- prefixes left off. `ACT_GMOD_TAUNT_DANCE` is `dance`, and `ACT_GMOD_GESTURE_TAUNT_ZOMBIE` is `zombie`.
---@param act string The act's name.
---@return string name The gesture's name.
function Name (act)
	for _, prefix in ipairs (NAME_PREFIXES) do
		if sub (act, 1, #prefix) == prefix then return lower (sub (act, #prefix + 1)) end
	end
	return lower (act)
end

--- The range, in units, within which a grenade is rolled underhand. A farther one is thrown.
ROLL_RANGE = 400

--- The occasion a grenade's throw plays, by how far it goes.
---@param distance number How far the grenade goes, in units.
---@return string occasion `GRENADE_ROLL` within `ROLL_RANGE`, else `GRENADE_THROW`.
function Throw (distance)
	return distance <= ROLL_RANGE and GRENADE_ROLL or GRENADE_THROW
end

--- The canned deaths a critical hit plays, a player model's sequences by name.
---@type table
DEATHS = { "death_01", "death_02", "death_03", "death_04" }

--- A critical hit's canned death, one of `DEATHS` drawn at random.
---@param critical boolean Whether the killing blow was a critical hit.
---@param randomInt function The caller's draw, `randomInt (low, high)`.
---@return string? sequence The death's sequence name, or nil for any other death.
function Death (critical, randomInt)
	if not critical then return nil end
	return DEATHS [randomInt (1, #DEATHS)]
end
