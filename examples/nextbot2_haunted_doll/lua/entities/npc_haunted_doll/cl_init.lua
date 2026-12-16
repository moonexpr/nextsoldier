-- npc_haunted_doll on a client: whether this player sees the doll, decided here every frame
-- with the real view, and the doll drawn frozen for as long as it does. The server is told
-- only "I see it" and "I no longer see it".
include ("shared.lua")

local Rules = ENT.Rules
local Base = baseclass.Get ("base_nextbot2")

local CLASS = "npc_haunted_doll"
local MESSAGE = ENT.SeenMessage

-- Whether the local player's view has the doll in it, were the doll standing at `at`: inside
-- the cone round the whole screen and a margin, with a clear line to it.
local function ViewHas (doll, at)
	local view = render.GetViewSetup ()
	local aspect = view.aspect or ScrW () / ScrH ()
	local centre = at + doll:OBBCenter ()
	local half = Rules.ViewHalfAngle (view.fov, aspect, Rules.VIEW_MARGIN)
	if not Rules.InView (view.origin, view.angles:Forward (), centre, half) then return false end
	local trace = util.TraceLine (
		{
			start = view.origin,
			endpos = centre,
			filter = { LocalPlayer (), doll },
			mask = MASK_VISIBLE
		}
	)
	return not trace.Hit
end

-- Tells the server when what this player sees of the doll changes, and again now and then
-- while it sees it.
function ENT:ReportSeen (seen)
	local changed = seen ~= (self.DollReported or false)
	if not (changed or seen) then return end
	local now = RealTime ()
	local spacing = changed and Rules.REPORT_SPACING or Rules.REPORT_REPEAT
	if now - (self.DollReportedAt or 0) < spacing then return end
	self.DollReported, self.DollReportedAt = seen, now
	net.Start (MESSAGE)
	net.WriteEntity (self)
	net.WriteBool (seen)
	net.SendToServer ()
end

-- Where this client shows it, and facing which way: as drawn the frame before, else (it was
-- off screen) where the server has it.
function ENT:ShownAt ()
	local drawn = self.DollDrawn
	if drawn and FrameNumber () - drawn.frame <= 1 then return drawn.origin, drawn.angles end
	return self:GetNetworkOrigin (), self:GetNetworkAngles ()
end

-- Drawn from now on where the server has it, the base's smoothing starting afresh.
function ENT:Unfreeze ()
	self.DollFrozen, self.DollDrawn = nil, nil
	self.state.smooth = nil
	self:SetRenderOrigin (nil)
	self:SetRenderAngles (nil)
end

-- Each frame, before anything is drawn: seen, it freezes where it was last drawn; it stays
-- frozen while either that place or where the server has it is in view, so nothing changes on
-- screen; out of view of both, or once it has vanished, the freeze is dropped.
function ENT:UpdateSeen ()
	local vanished, current = self:GetNW2Int (self.VanishedKey, 0), self:GetNetworkOrigin ()
	local frozen = self.DollFrozen
	if frozen and Rules.HasVanished (frozen.vanished, vanished, frozen.origin, current) then
		self:Unfreeze ()
		frozen = nil
	end
	local origin, angles = self:ShownAt ()
	local seen
	if self:IsDormant () then
		seen = false
	elseif frozen then
		seen = ViewHas (self, frozen.origin) or ViewHas (self, current)
	else
		seen = ViewHas (self, origin)
	end
	if seen and not frozen then
		self.DollFrozen =
		{
			origin = origin,
			angles = angles,
			cycle = self:GetCycle (),
			vanished = vanished
		}
	elseif frozen and not seen then
		self:Unfreeze ()
	end
	self:ReportSeen (seen)
end

hook.Add ("PreRender", CLASS, function ()
	for _, doll in ipairs (ents.FindByClass (CLASS)) do
		if doll.UpdateSeen and doll.state then doll:UpdateSeen () end
	end
end)

-- Unseen, it is drawn as any bot on the base, and where it was drawn is remembered. Seen, it
-- is drawn where it froze, whatever the server has done with it since.
function ENT:Draw ()
	local frozen = self.DollFrozen
	if not frozen then
		Base.Draw (self)
		self.DollDrawn =
		{
			frame = FrameNumber (),
			origin = self:GetRenderOrigin () or self:GetPos (),
			angles = self:GetRenderAngles () or self:GetAngles ()
		}
		return
	end
	self:SetRenderOrigin (frozen.origin)
	self:SetRenderAngles (frozen.angles)
	self:SetCycle (frozen.cycle)
	self:SetupBones ()
	self:DrawModel ()
end
