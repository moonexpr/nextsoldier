-- npc_pathfollower: NextSoldier's pathing bench on base_nextbot2, fighting no one.
-- The ns_pathfollower stool spawns followers that stand idle or travel to the point
-- it is clicked at, and stay to be sent again; the stool draws their path and the
-- way they are heading. A console's follower (ns_pathfollower_send) is given a task:
-- sent from one point to another, it reports its route when it arrives or its time
-- is out, and goes.
--
-- Its parts: behavior/sv_behavior (its actions: PathIdle, PathTravel, PathTask),
-- behavior/sv_task (a task's rules), vision/cl_vision (what a client draws).
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Path Follower"
ENT.Category = "NextSoldier"
ENT.Spawnable = false

ENT.NextBotDefaults =
{
	RagdollOnDeath = false
}
ENT.BodyDefaults =
{
	Model = "models/player/combine_soldier.mdl"
}

-- The yes-or-no queries the stool's boxes answer for it.
ENT.Queries = nextsoldier.behavior.YES_NO_QUERIES

-- base_nextbot2's table as it registered (its fields are not yet this one's while it loads).
local Base = scripted_ents.GetStored ("base_nextbot2").t
local Field = Base.NetworkedField

-- What the clients are told beside the base's: whether it shows the bench's overlay (a
-- tool's follower), what it does ("Idle" or "Travel"), where it travels to, the way it
-- heads now (flat, of unit length, or none), and what it answers each query.
local FIELDS =
{
	overlay = Field ("Bool", "PathFollowerOverlay", false),
	behavior = Field ("String", "PathFollowerBehavior", "Idle"),
	goal = Field ("Vector", "PathFollowerGoal", vector_origin),
	heading = Field ("Vector", "PathFollowerHeading", vector_origin)
}
for _, name in ipairs (ENT.Queries) do
	FIELDS ["query" .. name] = Field ("Bool", "PathFollowerQuery" .. name, false)
end

local fields

function ENT:NetworkedFields ()
	if not fields then
		fields = {}
		for name, field in pairs (Base.NetworkedFields (self)) do fields [name] = field end
		for name, field in pairs (FIELDS) do fields [name] = field end
	end
	return fields
end

-- The net message a server sends its path's points in, for its overlay.
ENT.PathMessage = "nextsoldier.pathfollower.path"
-- The most points sent (the count's bits: 11).
ENT.MaxPathPoints = 2047
