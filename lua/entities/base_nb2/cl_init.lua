include("shared.lua")

function ENT:Initialize()
	self:SetupProfile()
	self.state = {}
	self:SetupNWProps()
	self:SetupCache()
end

-- Where its attention's focus is (sv_vision), or nil: an entity's eyes as they are now on this
-- client, else the point the server last saw.
function ENT:LookPoint()
	local net = self.state.net
	if not net.looking then return nil end
	local look = net.look
	if IsValid(look) then return look:EyePos() end
	return net.lookAt
end

-- Drawn as it is: a class turns its head first (base_nextsoldier's gaze).
function ENT:Draw()
	self:RefreshCache()
	self:DrawModel()
end
