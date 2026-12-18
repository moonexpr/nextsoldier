-- The legs' port (nextsoldier.behavior.gib_behaviors) over a soldier bot player, so NextLegs, the tree
-- beside its main one, moves it as L4D2's SurvivorLegs move a survivor, at the pace its situation
-- says (LegsPace). Returns its Extend (Port), which gives a port class the legs' port. Its legs head
-- it somewhere (LegsHeadFor) over its orders' move target and under a bench's pin (Driving, Gait),
-- until they let it go (LegsRelease); stuck on their way, or finding no route, the trees hear it
-- (WalkStalled, RouteFailed: OnStuck and OnMoveToFailure, as the engine tells a NextBot's). The way
-- from a danger is the retreat search's over GMod's mesh (LegsWayFrom). The dangers near it and its
-- teammates are its mode's to sense (SenseDangers, SenseTeammates, each look): none here.
local GIB = nextsoldier.behavior.gib_behaviors
local RetreatSearch = nextbot2.locomotion.retreat_search
local NavmeshPort = nextbot2.world.navmesh_port
local Geometry = math.geometry
local GAIT = GIB.GAIT

-- Resting, a member within this of its spot stands.
local REST_REACH = 24
-- How far from a spot the mesh's area under it is looked for (the walker's AREA_REACH).
local AREA_REACH = 200
-- A seat is a hiding spot of an area found within this step of the place (navmesh.Find's).
local SEAT_STEP = 64
-- Hurt this recently is hurt (LegsHurt).
local HURT_RECENT = 3
-- The legs' gaits as the body's (the port's MoveTo takes "walk" or "run").
local GAITS = { [GAIT.WALK] = "walk", [GAIT.RUN] = "run", [GAIT.REST] = "walk" }

local function Point (v) return { x = v.x, y = v.y, z = v.z } end
local function ToVector (p) return Vector (p.x, p.y, p.z) end

-- The trees hear what the engine tells a NextBot's actions of its path: its walk stalled, no route.
local function TellTrees (self, event, ...)
	local engine = nextbot2.engine
	if engine and engine.Event then engine.Event (self.ent, event, ...) end
end

local Part = {}

--- Gives a port class the legs' port.
---@param Port table The port class.
---@return table Port The port class.
function Part.Extend (Port)
	-- Where its body is sent now: a bench's pin, else its legs' goal while they drive (resting
	-- within REST_REACH of it, nowhere: it stands), else its orders' move target.
	function Port:Driving ()
		if self.pin then return self.pin end
		local legs = self.legsGoal
		if not legs then return self.moveTarget end
		if self.legsGait == GAIT.REST and Geometry.Distance2D (self:LegsAt (), legs) <= REST_REACH then return nil end
		return legs
	end

	-- How fast it goes there: its legs' gait while they drive, else its orders'.
	function Port:Gait ()
		if self.pin or not self.legsGoal then return self.gait end
		return GAITS [self.legsGait]
	end

	function Port:WalkStalled ()
		if self.legsGoal then TellTrees (self, "OnStuck") end
	end

	function Port:RouteFailed ()
		if self.legsGoal then TellTrees (self, "OnMoveToFailure", nil, GIB.FAIL_NO_PATH_EXISTS) end
	end

	-- Each look: the danger it keeps clear of, or none. A mode with dangers senses its own.
	function Port:SenseDangers ()
		self.legsThreat = nil
	end

	-- Each look: its teammates as its legs read them, `{ at, visible, ent }` each. A mode with
	-- squads senses its own.
	function Port:SenseTeammates ()
		self.legsTeammates = {}
	end

	-- GMod's mesh as the Lua planners read it, made once.
	function Port:LegsMesh ()
		self.legsMesh = self.legsMesh or NavmeshPort.MeshPort (navmesh, Vector, AREA_REACH)
		return self.legsMesh
	end

	-- The legs' port --------------------------------------------------------------------

	function Port:LegsOrder () return self.legsOrder end
	function Port:LegsPlace () return self.legsPlace end
	function Port:LegsSense () end
	function Port:LegsDanger () return nil end
	function Port:LegsAt () return Point (self.ent:GetPos ()) end
	function Port:LegsDraw () return math.random () end
	function Port:LegsThreat () return self.legsThreat end
	function Port:LegsTeammates () return self.legsTeammates or {} end
	function Port:LegsContact () return self:HasEnemy () end
	function Port:LegsEnemyAt () return self:EnemyPosition () end
	function Port:LegsHurt () return self:HurtSince (self:Now () - HURT_RECENT) end
	function Port:LegsRepath () self:Repath () end

	-- Its situation as its pace is chosen from (nextsoldier.behavior.pace): told to hurry by its
	-- orders (hurry, each look), moving against its view, its reaction; it leads no group and is
	-- exposed to nothing it counts yet (a player has no area exposure), with no buddy.
	function Port:LegsPace ()
		local velocity = self.ent:GetVelocity ()
		return
		{
			hurry = self.hurry == true,
			movingBackward = velocity:Length2D () > 0 and velocity:Dot (self.ent:EyeAngles ():Forward ()) < 0,
			leading = false,
			exposedArea = 0,
			buddyRange = nil,
			reaction = self.reaction
		}
	end
	function Port:LegsSay (line) self.ent:Say (line, true) end

	function Port:LegsNameOf (other)
		return IsValid (other.ent) and other.ent:Nick () or "?"
	end

	-- The legs head it for spot at gait: their goal, over its orders', until they let it go. The
	-- ground they keep out of (keepOut, nav area ids) its route search does not read yet:
	-- TODO(Claude) price those areas impassable in its route's spec while the legs drive.
	function Port:LegsHeadFor (spot, gait)
		self.legsGoal, self.legsGait = spot, gait
	end

	function Port:LegsRelease ()
		self.legsGoal, self.legsGait = nil, nil
	end

	-- The map's word on a spot: the point of the nearest area within AREA_REACH of it, or nil.
	function Port:LegsAdmit ()
		return function (spot)
			local v = ToVector (spot)
			local area = navmesh.GetNearestNavArea (v, false, AREA_REACH, false, true)
			if not area then return nil end
			return Point (area:GetClosestPointOnArea (v))
		end
	end

	-- Where it could rest near place: the hiding spots of the areas within radius of it.
	function Port:LegsSeats (place, radius)
		local v, seats = ToVector (place), {}
		for _, area in ipairs (navmesh.Find (v, radius, SEAT_STEP, SEAT_STEP)) do
			for _, spot in ipairs (area:GetHidingSpots ()) do
				if spot:Distance (v) <= radius then seats [#seats + 1] = Point (spot) end
			end
		end
		return seats
	end

	-- Where the mesh lets it retreat to from at, within range: the retreat search's, or nil.
	function Port:LegsWayFrom (at, range)
		local goal = RetreatSearch.PlanRetreat (self:LegsMesh (), self:LegsAt (), at, range, self:ClimbLimits ())
		return goal and Point (goal) or nil
	end

	return Port
end

return Part
