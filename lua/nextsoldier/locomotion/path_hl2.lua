-- The route cost of HL2's engine NPCs (the AI war's soldiers) on a TF2 nav
-- mesh: TF2's bot cost (nextsoldier.locomotion.path_tfbot), minus every move
-- their body cannot make. A path strategy (nextsoldier.locomotion.path_ground
-- says what one is). The mesh was generated for TF2 players, who crouch and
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
NAV_MESH_CROUCH = 0x00000001
NAV_MESH_JUMP = 0x00000002

local STEP_HEIGHT = 18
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
SOLDIER_DROP_HEIGHT = 1000
SOLDIER_JUMP_HEIGHT = 72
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

-- Whether a walker in an area of these attributes must crouch there.
function MustCrouch (attributes)
	return band (attributes, NAV_MESH_CROUCH) ~= 0
end

function StepCost (step, limits, bot)
	if step.hasFrom and IsUncrossable (step.attributes, limits) then return PathWalker.IMPASSABLE end
	return TFBot.StepCost (step, limits, bot)
end

function WalkerModel (limits, bot)
	local model = TFBot.WalkerModel (limits, bot)
	model.attributeRule = true
	return model
end
