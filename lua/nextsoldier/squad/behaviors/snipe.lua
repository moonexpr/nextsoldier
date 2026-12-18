-- A sniper's mission, on its legs (TF2's CTFBotSniperLurk's moves, carried as L4D2's legs carry a
-- survivor): a squad order of one, whose leggings' action, LegsSnipe, draws (LegsDraw) the mission
-- it is on by the order's odds, as a mission is a draw and not a rule:
--   dominate   holds over an open zone, from spots overlooking it, bored PATIENCE without an enemy
--   roam       the same zone's spots, walked from one to another, ROAM_PATIENCE at each: a mobile
--              sniper, slow over the open ground where its shots are
--   objective  holds over the scenario's objective from spots overlooking it
-- Each mission is offered as { spots ({ vantage, theater }s), point? (where it walks with no spot
-- found yet; none: it stays where it is) }. It walks, never runs (no rush to the objective), but away
-- from an enemy within FLEE_RANGE: to where the mesh lets it get FLEE_CLEAR from it (LegsWayFrom), and
-- once clear on to a new spot, its last known. An enemy farther off it stands to fight, not bored.
-- Its main tree reads the order (Holding: standing to snipe, Home, Mission) and scopes and fires.
local Action = nextbot2.behavior.action
local Orders = nextsoldier.squad.orders
local GIB = nextsoldier.behavior.gib_behaviors
local Geometry = math.geometry
local floor, ipairs = math.floor, ipairs
module ("nextsoldier.squad.behaviors.snipe")

--- How long, in seconds, a sniper holds a spot without an enemy before it is bored (`PATIENCE`, TF2's
--- `tf_bot_sniper_patience_duration`) and a roamer's shorter wait (`ROAM_PATIENCE`); how near its spot
--- counts as home (`HOME_REACH`, in units, since a bot player's route ends short of TF2's 25); and
--- how near its prior spot another counts as near it (`NEAR_SPOT`).
PATIENCE, ROAM_PATIENCE, HOME_REACH, NEAR_SPOT = 10, 4, 48, 500
--- An enemy within `FLEE_RANGE` makes a sniper run away (TF2's `tf_bot_sniper_flee_range`), until it is
--- `FLEE_CLEAR` from it, in units. A spot is claimed `CLAIM_TERM` seconds at a time, again while the
--- sniper holds it.
FLEE_RANGE, FLEE_CLEAR, CLAIM_TERM = 400, 800, 3

--- The missions, in the order the odds are read in: `dominate`, `roam` and `objective`.
---@type string[]
MISSIONS = { "dominate", "roam", "objective" }

--- Draws a mission by the odds.
---@param odds table Each mission's odds by its name; a mission left out has none.
---@param r number A random number from 0 to 1.
---@return string mission The mission's name; the last of `MISSIONS` where no odds are given.
function Draw (odds, r)
	local total = 0
	for _, name in ipairs (MISSIONS) do total = total + (odds [name] or 0) end
	local target = r * total
	for _, name in ipairs (MISSIONS) do
		target = target - (odds [name] or 0)
		if target < 0 then return name end
	end
	return MISSIONS [#MISSIONS]
end

--- Picks a spot to snipe from. A sniper bored fewer than twice since its last enemy keeps near its
--- prior spot, within `NEAR_SPOT`, where the enemy was about. Otherwise it takes any free spot but its
--- prior one, and with all taken any spot, as TF2's snipers double up.
---@param spots table The mission's spots, `{ vantage, theater }`s.
---@param prior table|nil Its prior spot, or nil for none.
---@param failed number How many times it was bored since its last enemy.
---@param taken function `taken (spot)`, whether another sniper holds the spot.
---@param r number A random number from 0 to 1, which draws among the spots left.
---@return table|nil spot The spot, or nil where none is free near its prior one, or there are no spots.
function Pick (spots, prior, failed, taken, r)
	local candidates = {}
	if prior and failed < 2 then
		for _, spot in ipairs (spots) do
			if spot ~= prior and not taken (spot) and Geometry.Distance (spot.vantage, prior.vantage) <= NEAR_SPOT then
				candidates [#candidates + 1] = spot
			end
		end
		if #candidates == 0 then return nil end
	else
		for _, spot in ipairs (spots) do
			if spot ~= prior and not taken (spot) then candidates [#candidates + 1] = spot end
		end
		if #candidates == 0 then
			for _, spot in ipairs (spots) do
				if spot ~= prior then candidates [#candidates + 1] = spot end
			end
		end
		if #candidates == 0 then candidates = spots end
		if #candidates == 0 then return nil end
	end
	return candidates [floor (r * #candidates) + 1]
end

--- A sniper's order, a squad order of one: the missions offered to it, the one it drew, and its spot.
--- `Snipe` makes one.
---@class nextsoldier.squad.behaviors.snipe.Snipe : nextsoldier.behavior.group_identity.Order
local Mission = Orders.Kind ()

--- Offers the sniper its missions and their odds, which `LegsSnipe` draws from as it starts.
---@param missions table Each mission by its name, `{ spots, point? }`: its spots found so far
--- (`{ vantage, theater }`s), and where the sniper walks while it has found none.
---@param odds table Each mission's odds by its name.
---@return nil
function Mission:Offer (missions, odds) self.missions, self.odds = missions, odds end
--- The mission the sniper drew.
---@return string|nil mission Its name, or nil before its legs action starts.
function Mission:Mission () return self.drawn end
--- The spot the sniper holds or walks to.
---@return table|nil spot `{ vantage, theater }`, or nil while it has none.
function Mission:Home () return self.home end
--- Whether the sniper stands to snipe: at its spot, or fighting an enemy beyond `FLEE_RANGE`.
---@return boolean holding True while it does.
function Mission:Holding () return self.holding == true end

--- What its drawn mission offers now.
---@return table offered `{ spots, point? }`, as `Offer` was given it; no spots where its mission
--- offers none.
function Mission:Offered ()
	return self.missions [self.drawn] or { spots = {} }
end

local function ClaimKey (spot)
	local v = spot.vantage
	return "snipe:" .. floor (v.x) .. ":" .. floor (v.y) .. ":" .. floor (v.z or 0)
end

--- Makes a sniper's order.
---@param fields table `{ point, claims }`: its first point, and a `world.lease` the side's snipers
--- share, so that no two hold one spot.
---@return nextsoldier.squad.behaviors.snipe.Snipe order The order.
function Snipe (fields)
	return Orders.New (Mission, { kind = "Snipe", point = fields.point, claims = fields.claims, missions = {}, odds = {} })
end

--- A sniper's legs action. It draws its mission as it starts, walks to a spot of it and holds there,
--- and is bored after its patience without an enemy and moves on. An enemy farther off than
--- `FLEE_RANGE` it stands to fight; from one nearer it runs to where the mesh lets it get `FLEE_CLEAR`
--- away, then on to a new spot. Its claim on a spot is released as it ends.
---@class nextsoldier.squad.behaviors.snipe.LegsSnipe
---@type nextsoldier.squad.behaviors.snipe.LegsSnipe
LegsSnipe = Action.Extend ("LegsSnipe", "Legs")

function LegsSnipe:InitialContainedAction () return nil end

function LegsSnipe:OnStart (me)
	local order = self.order
	order.drawn = Draw (order.odds, me:LegsDraw ())
	order.home, order.holding = nil, false
	self.failed, self.findAt = 0, 0
	return self:Continue ()
end

-- Its new home among its mission's spots, held by a claim; nil with none.
function LegsSnipe:FindHome (me)
	local order, now = self.order, me:Now ()
	local claims = order.claims
	local prior = order.home
	local spot = Pick (order:Offered ().spots, prior, self.failed, function (s)
		return not claims:FreeFor (ClaimKey (s), order, now)
	end, me:LegsDraw ())
	if not spot then
		if prior then self.failed = self.failed + 1 end
		return nil
	end
	if prior then claims:Release (ClaimKey (prior), order) end
	order.home = spot
	claims:Take (ClaimKey (spot), order, now, CLAIM_TERM)
	return spot
end

function LegsSnipe:Patience (me)
	local base = self.order:Mission () == "roam" and ROAM_PATIENCE or PATIENCE
	return base * (1 - GIB.TIMER_SPREAD + 2 * GIB.TIMER_SPREAD * me:LegsDraw ())
end

function LegsSnipe:Update (me)
	me:LegsSense ()
	local order = me:LegsOrder ()
	if order ~= self.order then
		return self:ChangeTo (GIB.LegsAtEase:New (), order and ("Told to " .. order.kind) or "Dissolved")
	end
	local retreat = GIB.DangerRetreat (self, me)
	if retreat then return retreat end
	local now, at = me:Now (), me:LegsAt ()
	local enemy = me:LegsContact () and me:LegsEnemyAt () or nil
	-- running from an enemy near, until it is FLEE_CLEAR off or gone; then a new spot
	if enemy and Geometry.Distance2D (at, enemy) < FLEE_RANGE then
		self.fleeing = true
		order.holding = false
		me:LegsHeadFor (me:LegsWayFrom (enemy, FLEE_CLEAR) or at, GIB.GAIT.RUN)
		return self:Continue ()
	end
	if self.fleeing and not (enemy and Geometry.Distance2D (at, enemy) < FLEE_CLEAR) then
		self.fleeing, self.failed = false, 2
		self:FindHome (me)
	end
	if enemy then
		-- an enemy farther off: it stands to fight, and is not bored
		self.failed, self.boredAt = 0, nil
		order.holding = true
		me:LegsHeadFor (at, GIB.GAIT.REST)
		return self:Continue ()
	end
	local home = order.home or self:FindHome (me)
	if not home then
		order.holding = false
		local point = order:Offered ().point
		if point then me:LegsHeadFor (point, GIB.GAIT.WALK) else me:LegsHeadFor (at, GIB.GAIT.REST) end
		return self:Continue ()
	end
	if Geometry.Distance2D (at, home.vantage) > HOME_REACH then
		order.holding, self.boredAt = false, nil
		me:LegsHeadFor (home.vantage, GIB.GAIT.WALK)
		return self:Continue ()
	end
	order.holding = true
	order.claims:Take (ClaimKey (home), order, now, CLAIM_TERM)
	self.boredAt = self.boredAt or now + self:Patience (me)
	if now >= self.boredAt then
		self.boredAt = nil
		self.failed = order:Mission () == "roam" and 2 or self.failed + 1
		local next = self:FindHome (me)
		if next and next ~= home then
			order.holding = false
			me:LegsHeadFor (next.vantage, GIB.GAIT.WALK)
			return self:Continue ()
		end
	end
	me:LegsHeadFor (home.vantage, GIB.GAIT.REST)
	return self:Continue ()
end

function LegsSnipe:OnEnd (me)
	local order = self.order
	if order.home then order.claims:Release (ClaimKey (order.home), order) end
	order.holding = false
	GIB.Legs.OnEnd (self, me)
end

Orders.Register ({ kind = "Snipe", action = LegsSnipe })
