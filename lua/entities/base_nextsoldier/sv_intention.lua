-- Intention (IIntention): whom it fights and how, by its relations and its
-- class's ranges, and the AI on or off. Its state is self.state.intention; the
-- enemy it settled on is its senses'. Its relations are its vision's (base_nextbot2's
-- JoinFaction, SetFactionRelationship...): it joins its class's factions as it is made,
-- and hates each one's enemy.

local Ranges = nextbot2.behavior.intention
local Host = nextsoldier.host

-- How far it backs off from its enemy while its battery is exhausted.
local RETREAT = 300

local Intention = {}
Intention.__index = Intention

function Intention.New (bot)
	for _, faction in ipairs (bot.NextBotDefaults.Factions) do
		bot:JoinFaction (faction)
		local enemy = Host.Soldier ():FactionEnemy (faction)
		if enemy then bot:SetFactionRelationship (enemy, D_HT) end
	end
	return setmetatable (
		{
			bot = bot,
			-- the class's ranges, read again as its weapon changes (ReadRanges)
			ranges = nil,
			-- the stage of fighting its enemy this update (Ranges.Stage), or nil with none
			stage = nil,
			disabled = false,
			-- the engine's action stack shown to a debugger (BehaveStart), or nil
			engineDebug = nil
		}, Intention)
end

-- Each tick with the AI on: a look (its senses); with no enemy, the idle
-- hook; with one, the stage of fighting it by its distance (the class's
-- hook, else the base's own: chase it, back away, or face it), then an
-- attack if it is in sight and in range (the class's hook, else the body's).
function Intention:Update (now)
	local bot = self.bot
	bot:PerformLook ()
	local enemy = bot:GetEnemy ()
	if not enemy then
		self.stage = nil
		bot:OnIdle ()
		return
	end
	local ranges = self.ranges
	local distance = bot:DistanceTo (enemy)
	local stage = Ranges.Stage (distance, ranges)
	self.stage = stage
	-- its locomotion's per-update calls: a step each update, ending any move its locomotion kept
	local loco = bot.state.loco
	if bot:IsExhausted () then
		-- spent, it backs off a while whatever the range, still fighting, as its battery recharges
		local away = bot:GetPos () + (bot:GetPos () - enemy:GetPos ()):GetNormalized () * RETREAT
		loco:Follow (away, nil, now)
	elseif stage == Ranges.CHASE then
		if not bot:OnChaseEnemy (enemy) then loco:Chase (enemy, now) end
	elseif stage == Ranges.AVOID then
		if not bot:OnAvoidEnemy (enemy) then
			local away = bot:GetPos () + (bot:GetPos () - enemy:GetPos ()):GetNormalized () * ranges.avoid
			loco:Follow (away, nil, now)
		end
	elseif not bot:OnIdleEnemy (enemy) then
		bot:FaceTowards (enemy)
	end
	local weapon = bot:GetActiveWeapon ()
	local visible = bot:CanSeeEntity (enemy) and bot:CanRecallEntity (enemy, now)
	local attack = Ranges.Attack (distance, ranges, visible, bot:IsMeleeWeapon (weapon))
	if attack == Ranges.MELEE then
		if not bot:OnMeleeAttack (enemy, weapon) then bot:MeleeAttack (enemy, weapon) end
	elseif attack == Ranges.RANGED then
		if not bot:OnRangeAttack (enemy) then bot:RangeAttack (enemy, weapon) end
	end
end

-------------------------------------------------------------------------------
-- The ENT's intention and relations (TF2's IIntention and INextBot's
-- methods)

--- Runs one update of its intention: it looks, and with no enemy calls `OnIdle`. With one it chases,
--- backs away or faces it by distance, each step offered to the class's hook first, then attacks where
--- the enemy is in sight and in range. Spent, it backs off 300 units whatever the range. Its root
--- calls it.
---@param interval number The seconds since the last update, which it leaves unread.
---@return nil
function ENT:IntentionUpdate (interval) self.state.intention:Update (CurTime ()) end

--- Switches its intention off or on. Off, its root runs the class's `CustomThink` alone.
---@param disabled boolean True to switch it off.
---@return nil
function ENT:SetAIDisabled (disabled) self.state.intention.disabled = disabled == true end
--- Whether its intention is switched off.
---@return boolean disabled True while it is off.
function ENT:IsAIDisabled () return self.state.intention.disabled end

--- How fast it wants to go now. It runs while closing in on its enemy, and walks otherwise. A class
--- weighs its own state here: panic, falling behind, straying off its path.
-- the class's hook, which replaces DrGBase's ShouldRun
---@return number speed Its profile's `RunSpeed` or `WalkSpeed`.
function ENT:GetDesiredSpeed ()
	local locomotion = self.LocomotionDefaults
	if self.state.intention.stage == Ranges.CHASE then return locomotion.RunSpeed end
	return locomotion.WalkSpeed
end

--- Reads its profile's ranges again, from `self.IntentionDefaults`. It is called as its weapon changes,
--- after `OnWeaponChange`, and a class that changes the ranges at another time calls it.
---@return nil
function ENT:ReadRanges ()
	local intention = self.IntentionDefaults
	self.state.intention.ranges = Ranges.Ranges (
		{
			reach = intention.ReachEnemyRange,
			avoid = intention.AvoidEnemyRange,
			range = intention.RangeAttackRange,
			melee = intention.MeleeAttackRange
		}
	)
end

return Intention
