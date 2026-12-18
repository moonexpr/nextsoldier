-- The core contract both bodies answer: base_nextbot2's entity (ENT) and base_nextbot_player's
-- input controller (BOT), whose every method takes the player first (me), so a behaviour written
-- against these names runs on either. Beyond them each body has its own: an entity's other
-- methods are an NPC's alone (docs/reference/nextbot2/base-nextbot2.md), and a bot player's user
-- command, components and paths are a player's. tests/nextbot2_body_contract_test.lua (jaycemod) holds
-- both bodies to it.
local Port = core.port
module ("nextbot2.contract")

--- The methods both bodies answer, as a `core.port` named `"NextBot2 body"`, whose `Check (value)`
--- refuses a value lacking one, naming each it lacks: the move intents (FollowPath, ChasePath and
--- PrecisePath keep one move, nextbot2.locomotion.move's; GetMove, StopMoving, IsMoving,
--- HasArrivedAt, DistanceTo, FaceTowards), enemies and sight (GetEnemy, HasEnemy, CanSeeEntity),
--- relations (JoinFaction, LeaveFaction, GetFactions, GetDisposition) and the spatial queries
--- (CanReach, GetTravelDistance, GetReachableAreas, GetNearestReachableArea, GetTravelSpec,
--- GetPaths). A bot player's method takes the player first.
---@type table
CORE = Port.New (
	"NextBot2 body",
	{
		"FollowPath", "ChasePath", "PrecisePath", "GetMove", "StopMoving", "IsMoving", "HasArrivedAt",
		"DistanceTo", "FaceTowards",
		"GetEnemy", "HasEnemy", "CanSeeEntity",
		"JoinFaction", "LeaveFaction", "GetFactions", "GetDisposition",
		"CanReach", "GetTravelDistance", "GetReachableAreas", "GetNearestReachableArea", "GetTravelSpec",
		"GetPaths"
	}
)

--- The class fields both bodies read, each nil until a class sets it: `Vision`, the class's own
--- vision, the keys its vision is made with (`ENT.Vision`, `BOT.Vision`).
---@type table
FIELDS = { "Vision" }
