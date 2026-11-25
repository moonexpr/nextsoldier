-- base_nextsoldier, server side: the soldier on base_nextbot2, which builds the bot's
-- components (locomotion, body, senses, its root in the engine's Behavior) and owns its life;
-- this adds a soldier's own to the state, each component's state and update its own file's:
--   intention  sv_intention    whom it fights and how, its relations, AI on or off
--   body       sv_weapons      what it holds, its shot; sv_aim, where its gun points
AddCSLuaFile("cl_init.lua")
AddCSLuaFile("shared.lua")
include("shared.lua")
include("sv_aim.lua")
include("sv_weapons.lua")
local Intention = include("sv_intention.lua")

local PlayerBody = nextsoldier.body.player_body
local Director = nextsoldier.squad.interactions.director
local BaseClass = baseclass.Get("base_nextbot2")

-------------------------------------------------------------------------------
-- The soldier: setup

-- The bot (base_nextbot2's: its profile, components and root), then the soldier: its weapons'
-- and aim's state on its body, its intention and ranges, a weapon from its profile, and the
-- class's own (CustomInitialize).
function ENT:Initialize()
	BaseClass.Initialize(self)
	-- refused by its base (no binary, or no root): removed next tick
	if not (self.state and self.state.debug) then return end
	local state = self.state
	local body = state.body
	-- its weapons by class, the one it holds, and each gun's magazine (sv_weapons)
	body.weapons = {}
	body.active = nil
	body.magazines = setmetatable({}, { __mode = "k" })
	-- where its gun points, panned by its hand (sv_aim): world angles, and the point it
	-- believes it aims at (nil, aiming at nothing)
	body.aim = {
		pitch = 0,
		yaw = self:GetAngles().y,
		at = nil,
	}
	body.hand = PlayerBody.Hand()
	state.intention = Intention.New(self)
	self:ReadRanges()
	local weapons = self.BodyDefaults.Weapons
	if #weapons > 0 then self:SelectWeapon(self:GiveWeapon(weapons[math.random(#weapons)])) end
	self:CustomInitialize()
end

-- A soldier cuts none of its components (base_nextbot2's ENT.Cut): its intention runs from its
-- root, looks through its vision and paths through its locomotion, and its aim and weapons are
-- its body's. A class on it that cuts one is refused at its spawn.
function ENT:NeededComponents() return nextsoldier.components.NAMES end

-- Its looks' factors (base_nextbot2's), with its squad's adherence to its director: a squad whose
-- commander fails the director's commands looks the harder, every member of it.
function ENT:ScanFactors(now)
	local hurry, violence = BaseClass.ScanFactors(self, now)
	local order = self.LegsOrder and self:LegsOrder()
	return hurry, violence, Director.Adherence(order, now)
end

-- The team it fights for: the one its host set (its ws_team), read through
-- Team as a player's is.
function ENT:Team() return self:GetNW2Int("ws_team", TEAM_UNASSIGNED) end

-------------------------------------------------------------------------------
-- The update: NextSoldier, its behaviour at its Behavior's root (action_registry; derives
-- from base_nextbot2's NextBot2). Each update, alive and not scrambling or switched off, the
-- class's own (CustomThink), its pace and its intention (which looks, through its senses).
-- It contains the class's first engine action (base_nextbot2's InitialAction).

-- its base read as it runs: entity folders load in no promised order
local Soldier = action_registry.Register("NextSoldier", {}, "NextBot2")

function Soldier:Update(me, interval)
	if not me:IsAlive() then return self:Continue() end
	me:CustomThink()
	if me:IsScrambling() or me:IsAIDisabled() then return self:Continue() end
	action_registry.Get("NextBot2").Update(self, me, interval)
	me:IntentionUpdate(interval)
	return self:Continue()
end

ENT.Behavior = "NextSoldier"

-- Whether an engine action may steer its body: the engine updates one whatever the body
-- is doing, where its intention waits.
function ENT:MayAct()
	return self:IsAlive() and not self:IsScrambling() and not self:IsAIDisabled()
end

-------------------------------------------------------------------------------
-- The soldier's hooks' defaults (the soldier's own; the rest are base_nextbot2's), for
-- a class that does not define one or calls this one through. The ones with work of their own
-- are their component's: CalcDesiredSpeed (sv_intention), and base_nextbot2's OnStartClimbing
-- and CustomClimbing (sv_jumps), OnSound (sv_vision), GetPathGenerator (sv_locomotion).

function ENT:CustomInitialize() end
function ENT:CustomThink() end
function ENT:OnIdle() end
function ENT:OnChaseEnemy(enemy) return false end
function ENT:OnAvoidEnemy(enemy) return false end
function ENT:OnIdleEnemy(enemy) return false end
function ENT:OnRangeAttack(enemy) return false end
function ENT:OnMeleeAttack(enemy, weapon) return false end
function ENT:OnWeaponChange(old, new) end
function ENT:OnAnimEvent(event, ...) end
function ENT:OnTakeDamage(dmg, hitgroup) return nil end
function ENT:OnTraceAttack(dmg, dir, trace) end
function ENT:OnDealtDamage(victim, dmg) end

-- What a soldier deals, scaled by its class's OnDealtDamage (a number, else
-- as dealt).
hook.Add("EntityTakeDamage", "base_nextsoldier_dealt", function(victim, dmg)
	local attacker = dmg:GetAttacker()
	if not (IsValid(attacker) and attacker.IsNextSoldier) then return end
	local scale = attacker:OnDealtDamage(victim, dmg)
	if isnumber(scale) then dmg:ScaleDamage(scale) end
end)
