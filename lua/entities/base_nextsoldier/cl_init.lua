include ("shared.lua")
local Host = nextsoldier.host

--- Turns its head to what interests it apart from its aim, through the host's `GazeUpdate`, then draws
--- it. The head turns on the client, only while the soldier is drawn, from what the server networks:
--- whether it fights, its attention's focus and whether the head snaps there. Fighting, or told
--- urgently, the head snaps, and fighting, it snaps onto its enemy where the enemy really is, from its
--- upper body as it aims, so its eyes lead while its aim pans after them.
-- aim_yaw reads 0 to 1 on a client
---@return nil
function ENT:Draw ()
	self:SmoothRender ()
	self:RefreshCache ()
	local net = self.state.net
	local hint = self:GetLookPoint ()
	local fighting = net.fighting
	local urgent = fighting or (hint ~= nil and net.urgent)
	local enemy = fighting and net.enemy or NULL
	local facing = self:GetAngles ().y
	local aimYaw = self.state.cache.aimYaw
	if aimYaw then
		facing = facing + math.Remap (self:GetPoseParameter ("aim_yaw"), 0, 1, aimYaw.low, aimYaw.high)
	end
	Host.Soldier ():GazeUpdate (self, facing, fighting, hint, self:GetNW2Int ("ws_team", TEAM_UNASSIGNED), urgent,
		IsValid (enemy) and enemy:WorldSpaceCenter () or nil)
	self:DrawModel ()
end
