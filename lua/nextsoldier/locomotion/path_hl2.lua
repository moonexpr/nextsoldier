-- The route cost of HL2's engine NPCs (the AI war's soldiers) on a TF2 nav
-- mesh: the `CTFBot` cost (nextsoldier.locomotion.path_tfbot), minus every move
-- their body cannot make. A path strategy, as nextsoldier.locomotion.path_ground
-- is. The mesh was generated for TF2 players, who crouch and
-- jump; an engine NPC moving without an AI node graph does neither:
-- - it steps up at most StepHeight (CAI_BaseNPC::StepHeight, 18), and down
--   no further (CAI_MoveProbe::CheckStep finds no ground below a step and
--   calls the move blocked), with no jump links to take it further;
-- - it stands 72 tall (HULL_HUMAN), where a crouching TF2 player is 62, so
--   an area TF2 flags as crouch-only (NAV_MESH_CROUCH) is too low, and one
--   flagged jump-only (NAV_MESH_JUMP) cannot be crossed.
-- Its hull is narrower than a TF2 player's, so no area is too narrow.
-- Besides a step's usual fields it reads step.attributes (the area's
-- NAV_MESH_* flags).
local band = bit.band
local PathWalker = nextsoldier.locomotion.path_walker
local TFBot = nextsoldier.locomotion.path_tfbot
module ("nextsoldier.locomotion.path_hl2")

-- nav.h's NavAttributeType
--- The nav attribute of an area a walker crosses only crouched.
NAV_MESH_CROUCH = 0x00000001
--- The nav attribute of an area a walker crosses only by a jump.
NAV_MESH_JUMP = 0x00000002

local STEP_HEIGHT = 18
--- An engine NPC's limits: it steps up and down 18 units at the most, and neither crouches nor
--- jumps.
---@type table
LIMITS = { stepHeight = STEP_HEIGHT, jumpHeight = STEP_HEIGHT, deathDropHeight = STEP_HEIGHT }

-- The AI war's soldiers, NextSoldier's NextBots: the same body, but they go
-- down drops as deep as SOLDIER_DROP_HEIGHT, rappelling one that would kill a
-- player (cp_steel's BLU spawn is a ledge 192 above the yard, mvm_decoy's
-- deeper), their DeathDropHeight; the soldier crouches and jumps
-- (ws/sh_war_soldier.lua). Its hull does not catch on a low ceiling, so a
-- crouch area only needs it to crouch; it jumps a ledge lower than
-- SOLDIER_JUMP_HEIGHT, a TF2 player's crouch jump (the gamemode's movement,
-- games.gameplay.movement; CTFBotLocomotion's GetMaxJumpHeight); it climbs
-- nav ladders.
--- How deep a drop a soldier goes down, in units, rappelling one that would kill a player.
SOLDIER_DROP_HEIGHT = 1000
--- How high a ledge a soldier jumps, in units: a TF2 player's crouch jump.
SOLDIER_JUMP_HEIGHT = 72
--- A soldier's limits, on `base_nextsoldier`: it steps as an engine NPC does, goes down drops as deep
--- as `SOLDIER_DROP_HEIGHT`, jumps ledges lower than `SOLDIER_JUMP_HEIGHT`, crouches and climbs nav
--- ladders.
---@type table
SOLDIER_LIMITS =
{
	stepHeight = STEP_HEIGHT,
	jumpHeight = SOLDIER_JUMP_HEIGHT,
	deathDropHeight = SOLDIER_DROP_HEIGHT,
	crouches = true,
	ladders = true
}

-- Whether a walker within limits cannot cross an area of these NAV_MESH_*
-- attributes: a crouch area unless it crouches, a jump area unless it jumps.
local function IsUncrossable (attributes, limits)
	if band (attributes, NAV_MESH_CROUCH) ~= 0 and not limits.crouches then return true end
	return band (attributes, NAV_MESH_JUMP) ~= 0 and limits.jumpHeight <= limits.stepHeight
end

--- Whether a walker in an area of these attributes must crouch there.
---@param attributes number The area's `NAV_MESH_*` flags.
---@return boolean crouches True where the area is crouch-only.
function MustCrouch (attributes)
	return band (attributes, NAV_MESH_CROUCH) ~= 0
end

--- The cost of a step, or impassable: the `CTFBot` cost, and impassable into a crouch-only area for a
--- walker that does not crouch, or into a jump-only area for one that does not jump.
---@param step table The move into an area: `{ hasFrom, traversable, ladderLength, length,
--- centerDistance, heightChange, fromCostSoFar, areaId }`, and `attributes`, the area's `NAV_MESH_*`
--- flags.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param bot table `{ entIndex, now, team, route, miniBoss, roundWon, winningTeam }`: the actor, its
--- team, its route (a `*_ROUTE`), whether it is a mini-boss, and whether the round is won and by
--- which team.
---@return number cost The cost, the cost so far included, or `path_walker.IMPASSABLE`.
function StepCost (step, limits, bot)
	if step.hasFrom and IsUncrossable (step.attributes, limits) then return PathWalker.IMPASSABLE end
	return TFBot.StepCost (step, limits, bot)
end

--- The same cost as a walker model, which applies the crouch and jump areas' rule.
---@param limits table The walker's body: `stepHeight`, `jumpHeight`, `deathDropHeight`, and whether
--- it `crouches` and climbs `ladders`.
---@param bot table `{ entIndex, now, team, route, miniBoss, roundWon, winningTeam }`: the actor, its
--- team, its route (a `*_ROUTE`), whether it is a mini-boss, and whether the round is won and by
--- which team.
---@return table model The walker model, for `path_walker.New`.
function WalkerModel (limits, bot)
	local model = TFBot.WalkerModel (limits, bot)
	model.attributeRule = true
	return model
end
