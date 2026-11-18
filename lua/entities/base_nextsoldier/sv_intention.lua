-- Intention (IIntention): whom it fights and how, by its relations and its
-- class's ranges, and the AI on or off. Its state is self.state.intention; the
-- enemy it settled on is its senses'.

local Behavior = nextsoldier.behavior
local Ranges = nextsoldier.behavior.intention
local Host = nextsoldier.host

-- The factions another entity is in, for a disposition toward it.
local function FactionsOf(other)
	if other.IsNextSoldier then return other:GetFactions() end
	if other:IsPlayer() then return Host.current:PlayerFactions(other) end
	if other.GetFactions then return other:GetFactions() end
	return {}
end

-- How far it backs off from its enemy while its battery is exhausted.
local RETREAT = 300

local Intention = {}
Intention.__index = Intention

function Intention.New(bot)
	local nextbot = bot.NextBotDefaults
	local relations = Behavior.Relations({
		default = nextbot.DefaultRelationship,
		ally = D_LI,
	})
	for _, faction in ipairs(nextbot.Factions) do
		relations:Join(faction)
		local enemy = Host.current:FactionEnemy(faction)
		if enemy then relations:SetFaction(enemy, D_HT) end
	end
	return setmetatable({
		bot = bot,
		relations = relations,
		-- the class's ranges, read again as its weapon changes (ReadRanges)
		ranges = nil,
		-- the stage of fighting its enemy this update (Ranges.Stage), or nil with none
		stage = nil,
		disabled = false,
		-- the engine's action stack shown to a debugger (BehaveStart), or nil
		engineDebug = nil,
	}, Intention)
end

-- Each tick with the AI on: a look (its senses); with no enemy, the idle
-- hook; with one, the stage of fighting it by its distance (the class's
-- hook, else the base's own: chase it, back away, or face it), then an
-- attack if it is in sight and in range (the class's hook, else the body's).
function Intention:Update(now)
	local bot = self.bot
	local senses = bot.state.senses
	senses:Scan(now)
	local enemy = bot:GetEnemy()
	if not enemy then
		self.stage = nil
		bot:OnIdle()
		return
	end
	local ranges = self.ranges
	local distance = bot:GetRangeTo(enemy)
	local stage = Ranges.Stage(distance, ranges)
	self.stage = stage
	if bot:IsExhausted() then
		-- spent, it backs off a while whatever the range, still fighting, as its battery recharges
		local away = bot:GetPos() + (bot:GetPos() - enemy:GetPos()):GetNormalized() * RETREAT
		bot:FollowPath(away)
	elseif stage == Ranges.CHASE then
		if not bot:OnChaseEnemy(enemy) then bot:ChasePath(enemy) end
	elseif stage == Ranges.AVOID then
		if not bot:OnAvoidEnemy(enemy) then
			local away = bot:GetPos() + (bot:GetPos() - enemy:GetPos()):GetNormalized() * ranges.avoid
			bot:FollowPath(away)
		end
	elseif not bot:OnIdleEnemy(enemy) then
		bot:FaceTowards(enemy)
	end
	local weapon = bot:GetActiveWeapon()
	local visible = senses.sight:Visible(enemy) and senses.sight:Recognized(enemy, now)
	local attack = Ranges.Attack(distance, ranges, visible, bot:IsMeleeWeapon(weapon))
	if attack == Ranges.MELEE then
		if not bot:OnMeleeAttack(enemy, weapon) then bot:MeleeAttack(enemy, weapon) end
	elseif attack == Ranges.RANGED then
		if not bot:OnRangeAttack(enemy) then bot:RangeAttack(enemy, weapon) end
	end
end

-------------------------------------------------------------------------------
-- The ENT's intention and relations (nextsoldier.base's INTENTION and NEXTBOT
-- methods)

function ENT:IntentionUpdate(interval) self.state.intention:Update(CurTime()) end

function ENT:SetAIDisabled(disabled) self.state.intention.disabled = disabled == true end
function ENT:IsAIDisabled() return self.state.intention.disabled end

-- How fast it wants to go now (the class's hook, which replaces DrGBase's
-- ShouldRun): it runs while closing in on its enemy, else walks. A class
-- weighs its own state: panic, falling behind, straying off its path.
function ENT:CalcDesiredSpeed()
	local locomotion = self.LocomotionDefaults
	if self.state.intention.stage == Ranges.CHASE then return locomotion.RunSpeed end
	return locomotion.WalkSpeed
end

-- Its profile's ranges (which OnWeaponChange may change, in
-- self.IntentionDefaults), read again as its weapon changes.
function ENT:ReadRanges()
	local intention = self.IntentionDefaults
	self.state.intention.ranges = Ranges.Ranges({
		reach = intention.ReachEnemyRange,
		avoid = intention.AvoidEnemyRange,
		range = intention.RangeAttackRange,
		melee = intention.MeleeAttackRange,
	})
end

function ENT:AddEntityRelationship(other, disposition, priority) self.state.intention.relations:SetEntity(other, disposition, priority) end
function ENT:SetFactionRelationship(faction, disposition, priority) self.state.intention.relations:SetFaction(faction, disposition, priority) end
function ENT:Disposition(other) return self.state.intention.relations:Disposition(other, FactionsOf) end
function ENT:JoinFaction(faction) self.state.intention.relations:Join(faction) end
function ENT:LeaveFaction(faction) self.state.intention.relations:Leave(faction) end
function ENT:GetFactions() return self.state.intention.relations:Factions() end

return Intention
