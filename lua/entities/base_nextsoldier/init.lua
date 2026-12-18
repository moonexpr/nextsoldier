-- base_nextsoldier, server side: the soldier on base_nextbot2, which builds the NPC's
-- components (locomotion, body, senses, its root in the engine's Behavior) and owns its life;
-- this adds a soldier's own to the state, each component's state and update its own file's:
--   intention  sv_intention    whom it fights and how, its relations, AI on or off
--   body       sv_weapons      what it holds, its shot; sv_aim, where its gun points
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("shared.lua")
include ("shared.lua")
include ("sv_aim.lua")
include ("sv_weapons.lua")
local Intention = include ("sv_intention.lua")

local PlayerBody = nextbot2.body.player_body
local Director = nextsoldier.squad.interactions.director
local BaseClass = baseclass.Get ("base_nextbot2")

-------------------------------------------------------------------------------
-- The soldier: setup

--- Sets the NPC up as `base_nextbot2` does, its profile, components and root, then the soldier: its
--- weapons' and aim's state on its body, its intention and ranges, a weapon from its profile, and the
--- class's own `CustomInitialize`. An NPC its base refused is left as it is, and removed the next tick.
---@return nil
function ENT:Initialize ()
	BaseClass.Initialize (self)
	-- refused by its base (no binary, or no root): removed next tick
	if not (self.state and self.state.debug) then return end
	local state = self.state
	local body = state.body
	-- its weapons by class, the one it holds, and each gun's magazine (sv_weapons)
	body.weapons = {}
	body.active = nil
	body.magazines = setmetatable ({}, { __mode = "k" })
	-- where its gun points, panned by its hand (sv_aim): world angles, and the point it
	-- believes it aims at (nil, aiming at nothing)
	body.aim =
	{
		pitch = 0,
		yaw = self:GetAngles ().y,
		at = nil
	}
	body.hand = PlayerBody.Hand ()
	state.intention = Intention.New (self)
	self:ReadRanges ()
	local weapons = self.BodyDefaults.Weapons
	if #weapons > 0 then self:SelectWeapon (self:GiveWeapon (weapons [math.random (#weapons)])) end
	self:CustomInitialize ()
end

--- The components a soldier needs, all four. Its intention runs from its root, looks through its vision
--- and paths through its locomotion, and its aim and weapons are its body's. A class on it that turns
--- one off is refused at its spawn.
-- base_nextbot2's ENT.NextBotFeatures
---@return table names `nextbot2.components.NAMES`.
function ENT:NeededComponents () return nextbot2.components.NAMES end

--- What its looks' interval is of, `base_nextbot2`'s factors with its squad's adherence to its director.
--- A squad whose commander fails the director's commands looks the harder, every member of it.
---@param now number The time, in seconds.
---@return number hurry Its behaviour's `ShouldHurry`, from 0 to 1.
---@return number stress Its mode's stress and its own fighting, from 0 to 1.
---@return number adherence How well its squad keeps to its directive, from 0 to 1; 1 with none.
function ENT:ShouldWorry (now)
	local hurry, stress = BaseClass.ShouldWorry (self, now)
	local order = self.LegsOrder and self:LegsOrder ()
	return hurry, stress, Director.Adherence (order, now)
end

--- The team it fights for, the one the gamemode set as its NW2 integer `ws_team`, read as a player's
--- team is.
---@return number team Its team, or `TEAM_UNASSIGNED` where none was set.
function ENT:Team () return self:GetNW2Int ("ws_team", TEAM_UNASSIGNED) end

-------------------------------------------------------------------------------
-- The update: NextSoldier, its behaviour at its Behavior's root (action_registry; derives
-- from base_nextbot2's NextBot2). Each update, alive, the class's own (CustomThink); then,
-- not climbing or switched off, its pace and its intention (which looks, through its senses).
-- It contains the class's first engine action (base_nextbot2's GetInitialAction).

-- its base read as it runs: entity folders load in no promised order
local Soldier = action_registry.Register ("NextSoldier", {}, "NextBot2")

function Soldier:Update (me, interval)
	if not me:IsAlive () then return self:Continue () end
	me:CustomThink ()
	if me:IsClimbing () or me:IsAIDisabled () then return self:Continue () end
	action_registry.Get ("NextBot2").Update (self, me, interval)
	me:IntentionUpdate (interval)
	return self:Continue ()
end

--- `"NextSoldier"`, its root action, deriving from `base_nextbot2`'s `"NextBot2"`. Each update, while
--- the soldier is alive, it runs the class's `CustomThink`; then, unless the soldier is climbing or
--- switched off, it sets its pace and runs its intention.
ENT.Behavior = "NextSoldier"

--- Whether an engine action may steer its body. The engine updates an action whatever the body is doing,
--- where its intention waits.
---@return boolean may True while it is alive, not climbing and not switched off.
function ENT:MayAct ()
	return self:IsAlive () and not self:IsClimbing () and not self:IsAIDisabled ()
end

-------------------------------------------------------------------------------
-- The soldier's hooks' defaults (the soldier's own; the rest are base_nextbot2's), for
-- a class that does not define one or calls this one through. The ones with work of their own
-- are their component's: GetDesiredSpeed (sv_intention), and base_nextbot2's ShouldClimb
-- (sv_jumps), OnSoundHeard (sv_vision), GetPathGenerator (sv_locomotion).

--- Called at the end of `Initialize`, for the class's own setup. The default does nothing.
---@return nil
function ENT:CustomInitialize () end
--- Called every update while it is alive, before its intention runs. The default does nothing.
---@return nil
function ENT:CustomThink () end
--- Called each update it has no enemy. The default does nothing.
---@return nil
function ENT:OnIdle () end
--- Called when its enemy is beyond its reach. The base chases it, a step each update, unless the hook
--- handles it.
---@param enemy Entity The enemy.
---@return boolean handled True where the class handled it. The default returns false.
function ENT:OnChaseEnemy (enemy) return false end
--- Called when its enemy is nearer than its avoid range. The base backs away from it unless the hook
--- handles it.
---@param enemy Entity The enemy.
---@return boolean handled True where the class handled it. The default returns false.
function ENT:OnAvoidEnemy (enemy) return false end
--- Called when its enemy is between its avoid range and its reach. The base faces it unless the hook
--- handles it.
---@param enemy Entity The enemy.
---@return boolean handled True where the class handled it. The default returns false.
function ENT:OnIdleEnemy (enemy) return false end
--- Called when its enemy is in sight and within its gun's range. The base fires, by `RangeAttack`,
--- unless the hook handles it.
---@param enemy Entity The enemy.
---@return boolean handled True where the class handled it. The default returns false.
function ENT:OnRangeAttack (enemy) return false end
--- Called when its enemy is in sight and within melee reach and it holds a melee weapon. The base strikes,
--- by `MeleeAttack`, which does nothing, unless the hook handles it, so a melee strike is the class's.
---@param enemy Entity The enemy.
---@param weapon Weapon The melee weapon it holds.
---@return boolean handled True where the class handled it. The default returns false.
function ENT:OnMeleeAttack (enemy, weapon) return false end
--- Called when the weapon it holds changes, before its ranges are read again, so a class may change
--- `self.IntentionDefaults` here. The default does nothing.
---@param old Weapon? The weapon it held, or nil.
---@param new Weapon The weapon it holds now.
---@return nil
function ENT:OnWeaponChange (old, new) end
--- A default hook that does nothing. Nothing in this addon calls it.
---@param event any The event.
---@param ... any The event's values.
---@return nil
function ENT:OnAnimEvent (event, ...) end
--- GMod's hook for a scripted NextBot taking damage: the engine calls it with the damage alone.
--- A class overrides it to answer a hit (Wetsands' npc_nextsoldier tells its behaviours
--- and plays its pain from it). The default returns nil.
---@param dmg CTakeDamageInfo The damage.
---@param hitgroup number? The hit group. The engine never passes it, so it is nil but where a class
--- calls the hook itself.
---@return nil
function ENT:OnTakeDamage (dmg, hitgroup) return nil end
--- GMod's hook for a bullet hitting a scripted NextBot: the engine calls it on each hit, with the
--- trace that found it, before the damage is taken. A class overrides it to read where it was hit
--- (Wetsands' npc_nextsoldier reads its hit group for a headshot's crit). The default does nothing.
---@param dmg CTakeDamageInfo The damage.
---@param dir Vector The direction of the attack.
---@param trace table The trace that hit it.
---@return nil
function ENT:OnTraceAttack (dmg, dir, trace) end
--- Called as damage it deals is taken, through the hook `EntityTakeDamage`. A number it returns scales
--- the damage; anything else leaves the damage as dealt.
---@param victim Entity The one it damages.
---@param dmg CTakeDamageInfo The damage.
---@return number? scale The damage's scale, or nil to leave it. The default returns nil.
function ENT:OnDealtDamage (victim, dmg) end

-- What a soldier deals, scaled by its class's OnDealtDamage (a number, else
-- as dealt).
hook.Add ("EntityTakeDamage", "base_nextsoldier_dealt", function (victim, dmg)
	local attacker = dmg:GetAttacker ()
	if not (IsValid (attacker) and attacker.IsNextSoldier) then return end
	local scale = attacker:OnDealtDamage (victim, dmg)
	if isnumber (scale) then dmg:ScaleDamage (scale) end
end)
