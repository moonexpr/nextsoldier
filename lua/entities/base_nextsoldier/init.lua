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
local Locomotion = nextsoldier.locomotion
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

-- The team it fights for: the one its host set (its ws_team), read through
-- Team as a player's is.
function ENT:Team() return self:GetNW2Int("ws_team", TEAM_UNASSIGNED) end

-------------------------------------------------------------------------------
-- The update: its root (base_nextbot2's sv_main) calls these as CLuaBehaviour did.
-- BehaveStart, once as the root starts, resets the bot and puts the class's first engine
-- action under the root; BehaveUpdate, each update, its intention (which looks, through its
-- senses).

function ENT:BehaveStart()
	-- refused by its base: CLuaBehaviour kept, removed next tick
	if not self.state then return end
	self:Reset()
	local action = self:NSInitialAction()
	if action then nextsoldier.engine.Insert(self, action) end
end

-- The first of this class's behaviours as the engine's own Actions (a table of
-- hooks, addons/nextsoldier/native), put under its root; none by default.
function ENT:NSInitialAction() end

-- Whether an engine action may steer its body: the engine updates one whatever the body
-- is doing, where BehaveUpdate waits.
function ENT:NSMayAct()
	return self:IsAlive() and not self:IsScrambling() and not self:IsAIDisabled()
end

function ENT:BehaveUpdate(interval)
	if not self.state or not self:IsAlive() then return end
	self:CustomThink()
	if self:IsScrambling() or self:IsAIDisabled() then return end
	-- the class's pace, slowed while it recovers from a hard landing
	local speed = self:CalcDesiredSpeed()
	self.loco:SetDesiredSpeed(Locomotion.Recovering(speed, CurTime(), self.state.loco.impactUntil))
	self:IntentionUpdate(interval)
end

-------------------------------------------------------------------------------
-- The soldier's hooks' defaults (nextsoldier.base's HOOKS; the rest are base_nextbot2's), for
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
