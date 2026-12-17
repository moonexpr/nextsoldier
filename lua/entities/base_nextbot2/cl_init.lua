include("shared.lua")
local Smooth = include("body/cl_smooth.lua")

-- Off, a bot is drawn where the engine interpolates it (in steps: body/cl_smooth.lua).
local SMOOTH = CreateClientConVar("nextbot2_smooth", "1", true, false,
	"Draw NextBot2 bots moving every frame, a little behind, rather than in the engine's steps")

function ENT:Initialize()
	self:SetupProfile()
	self.state = {}
	self:SetupNWProps()
	self:SetupCache()
end

-- Where its attention's focus is (sv_vision), or nil: an entity's eyes as they are now on this
-- client, else the point the server last saw.
function ENT:GetLookPoint()
	local net = self.state.net
	if not net.looking then return nil end
	local look = net.look
	if IsValid(look) then return look:EyePos() end
	return net.lookAt
end

-- Drawn where its samples say (body/cl_smooth.lua): the engine moves it only on its
-- NextBot update, a step longer than this client interpolates over.
function ENT:SmoothRender()
	if not SMOOTH:GetBool() then
		self:SetRenderOrigin(nil)
		self:SetRenderAngles(nil)
		return
	end
	local state = self.state
	local smooth = state.smooth
	if not smooth then
		smooth = Smooth.New()
		state.smooth = smooth
	end
	local now, origin, angles = CurTime(), self:GetNetworkOrigin(), self:GetNetworkAngles()
	Smooth.Observe(smooth, now, origin.x, origin.y, origin.z, angles.y)
	local at = Smooth.At(smooth, now)
	self:SetRenderOrigin(Vector(at.x, at.y, at.z))
	self:SetRenderAngles(Angle(angles.p, at.yaw, angles.r))
end

-- Drawn as it is: a class turns its head first (base_nextsoldier's gaze).
function ENT:Draw()
	self:SmoothRender()
	self:RefreshCache()
	self:DrawModel()
end
