-- Which way its legs run: an HL2 model's run and walk blend by move_yaw, the
-- heading it moves along less the way it faces (CAI_BaseNPC's
-- m_poseMove_Yaw), so an NPC that faces its enemy while it moves runs sideways
-- or backwards, not forwards along a slide. GMod's BodyMoveXY sets only a
-- player model's move_x and move_y.
--
-- MoveYaw(vx, vy, facing) -> degrees in (-180, 180]: moving along (vx, vy),
--   facing the heading facing; 0 ahead, 90 to its left, -90 to its right.
local atan2, deg = math.atan2, math.deg
local _M = {}
setfenv (1, _M)

local function Normalize (degrees)
	degrees = degrees % 360
	if degrees > 180 then degrees = degrees - 360 end
	return degrees
end

function MoveYaw (vx, vy, facing)
	return Normalize (deg (atan2 (vy, vx)) - facing)
end

return _M
