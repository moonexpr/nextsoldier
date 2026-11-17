local Profile = include("shared.lua")
local Host = nextsoldier.host

function ENT:Initialize()
	Profile(self)
	self.state = {}
	self:SetupNWProps()
	self:SetupCache()
end

-- Where its attention's focus is (sv_vision), or nil: an entity's eyes as
-- they are now on this client, else the point the server last saw.
function ENT:LookPoint()
	local net = self.state.net
	if not net.looking then return nil end
	local look = net.look
	if IsValid(look) then return look:EyePos() end
	return net.lookAt
end

-- Its head turns to what interests it apart from its aim (its host's
-- GazeUpdate), here on the client and only while it is drawn: the server says only
-- whether it fights, and its attention's focus and whether the head snaps
-- there (shared.lua's networked facade). Teammate players are looked at.
-- Fighting, or told urgently, the head snaps; fighting, onto its enemy
-- where it really is, from its upper body as it aims (aim_yaw, which reads
-- 0 to 1 on a client), so its eyes lead while its aim pans after them.
function ENT:Draw()
	self:RefreshCache()
	local net = self.state.net
	local hint = self:LookPoint()
	local fighting = net.fighting
	local urgent = fighting or (hint ~= nil and net.urgent)
	local enemy = fighting and net.enemy or NULL
	local facing = self:GetAngles().y
	local aimYaw = self.state.cache.aimYaw
	if aimYaw then
		facing = facing + math.Remap(self:GetPoseParameter("aim_yaw"), 0, 1, aimYaw.low, aimYaw.high)
	end
	Host.current:GazeUpdate(self, facing, fighting, hint, self:GetNW2Int("ws_team", TEAM_UNASSIGNED), urgent,
		IsValid(enemy) and enemy:WorldSpaceCenter() or nil)
	self:DrawModel()
end
