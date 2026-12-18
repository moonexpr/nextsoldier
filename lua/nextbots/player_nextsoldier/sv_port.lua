-- player_nextsoldier's half of the soldier port (nextsoldier.behavior.PORT) over a bot player, beside
-- base_nextsoldier's over a NextBot. Returns its Extend (Port), which defines the port's methods on a
-- port class: player_nextsoldier's own (init.lua), and a derived class's, whose own methods, defined
-- after, replace these. It sees through the vision its class opted into (BOT.Vision), walks on
-- base_nextbot_player's kept move (Steer: FollowPath, its outcome told its trees by the engine as
-- OnMoveToSuccess and OnMoveToFailure), and answers what a mode it does not know would (a cart, a
-- pose, a gadget, a medic) as a soldier with none.
local Player = nextbot2.player
local Geometry = math.geometry
local InputController = Player.InputController

-- What a player's body climbs and falls (GetBodyMeasures): a stair step, the fall it survives
-- unhurt.
local STEP_HEIGHT, SAFE_DROP = 18, 300
-- A goal kept is laid again once it moves on farther than this (Steer).
local REPLAN_MOVE = 64

local function Point (v) return { x = v.x, y = v.y, z = v.z } end
local function ToVector (p) return Vector (p.x, p.y, p.z) end

-- How high ply's crouch jump reaches, from its own jump power, gravity and hulls: a jump's apex,
-- and the feet tucked by the standing hull over the crouching one (TF2's body, 72; GMod's, 69).
local function JumpReachOf (ply)
	local _, stand = ply:GetHull ()
	local _, duck = ply:GetHullDuck ()
	local scale = ply:GetGravity ()
	local gravity = GetConVarNumber ("sv_gravity") * (scale ~= 0 and scale or 1)
	local power = ply:GetJumpPower ()
	return power * power / (2 * gravity) + stand.z - duck.z
end

local Part = {}

--- Defines the soldier port's methods on a port class, its `__index` itself.
---@param Port table The port class.
---@return table Port The port class.
function Part.Extend (Port)
	Port.__index = Port

	--- How urgently a bot player looks, whatever it does: in a hurry, at full adherence, its
	--- battery never spent.
	---@type table
	Port.URGENCY = { hurry = 1, stress = 0, adherence = 1, exhausted = false }

	--- A port over a bot player.
	---@param ent Player The bot player.
	---@param team number The team it fights for.
	---@param vision table? Its vision, or nil for a soldier that sees nothing.
	---@param skill table Its marksmanship: `track`, `pan`, `reaction`.
	---@return table soldier The port.
	function Port.New (ent, team, vision, skill)
		local soldier = setmetatable (
			{
				ent = ent,
				team = team,
				vision = vision,
				skill = skill,
				reaction = skill.reaction,
				hopUntil = 0,
				hurry = false,
				mayFire = false,
				aimLift = 0
			}, Port)
		if vision then vision:SetUrgency (Port.URGENCY) end
		return soldier
	end

	function Port:Now () return CurTime () end
	function Port:IsAlive () return IsValid (self.ent) and self.ent:Alive () end
	function Port:IsDisarmed () return false end
	function Port:Health () return self.ent:Health () end
	function Port:MaxHealth () return self.ent:GetMaxHealth () end
	function Port:Position () return Point (self.ent:GetPos ()) end
	function Port:RangeTo (p) return self.ent:GetPos ():Distance (ToVector (p)) end
	function Port:HurtSince (t) return self.hurtAt ~= nil and self.hurtAt > (t or 0) end
	function Port:IsBurning () return self.ent:IsOnFire () end

	-- A soldier of no mode's: no cart, no pose, no gadget, no medic, no voice of its own.
	function Port:Sit () return false end
	function Port:Stand () end
	function Port:IsSeated () return false end
	function Port:Pose () return nil end
	function Port:Unpose () end
	function Port:FollowCart () return false end
	function Port:Unfollow () end
	function Port:UseGadget () return nil end
	function Port:Heal () end
	function Port:FindHealthKits () return {} end
	function Port:CallMedic () end
	function Port:Announce () end
	function Port:Gesture () end
	function Port:Mark () end
	function Port:PassBlocker () return false end
	function Port:Detour () return nil end
	function Port:WanderSpot () return nil end
	function Port:PatrolSpot () return nil end
	function Port:CoverSpot () return nil end
	function Port:DoorToOpen () return nil end

	-- Holds where it stands: no move.
	function Port:Hold () self:Release () end

	-- The threat its orders keep to (their ThreatToKeep), pinned on its vision, which ranks it first;
	-- an answer that is no body lets go.
	function Port:KeepThreat (threat)
		if not self.vision then return end
		self.vision:Pin (isentity (threat) and IsValid (threat) and threat or nil)
	end

	-- The enemy it fights: its vision's contact, while the enemy lives.
	function Port:Enemy ()
		local enemy = self.vision and self.vision:Enemy ()
		return IsValid (enemy) and enemy or nil
	end

	function Port:HasEnemy ()
		local enemy = self:Enemy ()
		return enemy ~= nil and self.vision:Visible (enemy)
	end

	function Port:EnemyHealth ()
		local enemy = self:Enemy ()
		if not enemy or enemy:Health () <= 0 then return nil end
		return enemy:Health () / math.max (enemy:GetMaxHealth (), 1)
	end

	-- Where its enemy is: in sight, where it stands; out of it, where its vision last saw it.
	function Port:EnemyPosition ()
		local enemy = self:Enemy ()
		if not enemy then return nil end
		if self.vision:Visible (enemy) then return Point (enemy:GetPos ()) end
		return self.vision:GetEnemyLastKnownPos (enemy)
	end

	-- What an entity across its path is to it, by team: a teammate, an enemy (a player or NPC of
	-- another), or nil for anything else.
	function Port:BlockerKind (ent)
		if not (IsValid (ent) and ent.Team) then return nil end
		if ent:Team () == self.team then return "teammate" end
		if ent:IsPlayer () or ent:IsNPC () then return "enemy" end
		return nil
	end

	-- What its locomotion and body answer the engine of its legs and hull (its input controller's
	-- GetBodyMeasures, which its base gives the engine and its route's fit): its hulls, a stair step,
	-- its crouch jump, the fall it survives. One table a life: its input controller's Reset lets it
	-- go (ForgetBodyMeasures).
	function Port:GetBodyMeasures ()
		if self.bodyMeasures then return self.bodyMeasures end
		local ply = self.ent
		local mins, maxs = ply:GetHull ()
		local _, duckMaxs = ply:GetHullDuck ()
		self.bodyMeasures =
		{
			stepHeight = STEP_HEIGHT,
			maxJumpHeight = JumpReachOf (ply),
			deathDropHeight = SAFE_DROP,
			hullWidth = maxs.x - mins.x,
			standHeight = maxs.z,
			crouchHeight = duckMaxs.z,
			solidMask = MASK_PLAYERSOLID,
			climbs = true,
			jumpsGaps = true
		}
		return self.bodyMeasures
	end

	--- Lets its body's measures go, so the next `GetBodyMeasures` measures it anew: its input
	--- controller's `Reset`, since a life's hull is the gamemode's to set as it spawns.
	---@return nil
	function Port:ForgetBodyMeasures () self.bodyMeasures = nil end

	-- What a retreat planned in Lua holds a step to (retreat_search's limits): its crouch jump up,
	-- the fall it survives down.
	function Port:ClimbLimits ()
		return { climb = JumpReachOf (self.ent), drop = SAFE_DROP }
	end

	function Port:MoveTo (p, gait)
		if self.pin then return end
		self.moveTarget = p
		self.gait = gait or "run"
	end

	function Port:Release ()
		if self.pin then return end
		self.moveTarget = nil
		self.steer = nil
		self.walkSpeed = 0
	end

	-- A bench's pin: sent to p at a run whatever its orders say, until unpinned.
	function Port:Pin (p)
		self.pin = p
		self.moveTarget, self.gait = p, "run"
		self:Repath ()
	end

	function Port:Unpin ()
		self.pin = nil
	end

	-- Its orders ask for a route afresh: the move it keeps is let go, and laid again at its next
	-- look (a move asked again for the same goal would be the one under way).
	function Port:Repath ()
		if self.keptGoal then InputController (self.ent):StopMoving (self.ent) end
		self.keptGoal = nil
	end

	-- Every look: its kept move (base_nextbot_player's FollowPath) toward where its body is sent
	-- (Driving: a pin, its legs' goal, its orders'), laid when the goal is new or has moved on
	-- farther than REPLAN_MOVE; with nowhere to be, the move let go. Its tick searches for the
	-- path, drives the engine's follower along it and tells its trees how it ended.
	function Port:Steer (now)
		local me = self.ent
		local inputController = InputController (me)
		local goal = not self:Still (now) and self:Driving () or nil
		if not goal then
			if self.keptGoal then inputController:StopMoving (me) end
			self.keptGoal = nil
			return
		end
		if self.keptGoal and Geometry.Distance (self.keptGoal, goal) <= REPLAN_MOVE then return end
		self.keptGoal = Point (goal)
		inputController:FollowPath (me, ToVector (goal))
	end

	function Port:Watch (p)
		self.look = p and ToVector (p) or nil
	end

	-- The gun in its hand scoped (level 1 or more: at least that zoom) or not (0), as a player's
	-- scope key steps it (CS:S's base_cstrike: SecondaryAttack cycles 0, 1, .. ZoomLevels, 0); whether
	-- it is there. A gun with no scope is never there.
	function Port:Scope (level)
		local weapon = self.ent:GetActiveWeapon ()
		if not (IsValid (weapon) and weapon.ZoomLevels and weapon:ZoomLevels () > 0) then return false end
		local want = math.min (level, weapon:ZoomLevels ())
		local zoom = weapon:GetZoom ()
		local there = want == 0 and zoom == 0 or want > 0 and zoom >= want
		if not there and CurTime () >= weapon:GetNextSecondaryFire () then weapon:SecondaryAttack () end
		return want == 0 and weapon:GetZoom () == 0 or want > 0 and weapon:GetZoom () >= want
	end

	-- Its eyes go to p a while, over where Watch points them (Looking).
	function Port:LookAt (p, seconds, priority)
		self.glance, self.glanceUntil = ToVector (p), CurTime () + seconds
		self.glancePriority = priority == true
	end

	-- It stands still for seconds (a taunt played whole): no steering while it lasts (Still).
	function Port:HoldStill (seconds)
		self.stillUntil = math.max (self.stillUntil or 0, CurTime () + seconds)
	end

	function Port:Still (now)
		return now < (self.stillUntil or 0)
	end

	-- Where its eyes go with no enemy: a glance still held, else what it watches.
	function Port:Looking (now)
		if self.glance and now < self.glanceUntil then return self.glance end
		return self.look
	end

	return Port
end

return Part
